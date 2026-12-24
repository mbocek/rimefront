use std::collections::BTreeSet;
use std::time::Duration;

use bevy::prelude::*;

use super::{WorldHost, ticks_in};
use crate::hall_of_fame::{self, FamedSide, HallOfFameEntry};
use crate::network::Message;
use rimefront_sim::levels::ActiveLevel;
use rimefront_sim::sim::catalog::{BuildingKind, Diplomacy, Team};
use rimefront_sim::sim::components::Building;
use rimefront_sim::sim::eras::AgeSchedule;
use rimefront_sim::sim::production::{BuildItem, Production};
use rimefront_sim::sim::sides::Shelter;

/// A side whose Project stands this long wins the world, with its allies.
pub(super) const PROJECT_HELD_TO_WIN: Duration = Duration::from_secs(12 * 3600);
const PLACES_IN_THE_HALL: usize = 3;

impl WorldHost {
    /// Notes which sides' Projects stand; the world's outcome once a Project stood long enough or the
    /// finale ran out.
    pub(super) fn finale_decided(&mut self) -> Option<HallOfFameEntry> {
        let now = self.tick();
        let world = self.app.world_mut();
        let standing: BTreeSet<Team> = world
            .query::<(&Building, &Team)>()
            .iter(world)
            .filter(|(building, _)| building.kind == BuildingKind::Project)
            .map(|(_, &team)| team)
            .collect();
        // A sheltered side cannot be attacked, so its Project is not held against anyone while it rests.
        let shelter = *world.resource::<Shelter>();
        let standing: BTreeSet<Team> = standing
            .into_iter()
            .filter(|&team| !shelter.covers(team))
            .collect();
        for &team in &standing {
            self.projects_standing_since.entry(team).or_insert(now);
        }
        let fallen: Vec<(Team, u64)> = self
            .projects_standing_since
            .iter()
            .filter(|(team, _)| !standing.contains(team))
            .map(|(&team, &since)| (team, now - since))
            .collect();
        for (team, held) in fallen {
            self.projects_standing_since.remove(&team);
            let longest = self.projects_held_longest.entry(team).or_default();
            *longest = (*longest).max(held);
        }
        let held_long_enough = self
            .projects_standing_since
            .values()
            .any(|&since| now - since >= ticks_in(PROJECT_HELD_TO_WIN));
        let schedule = self.app.world().resource::<ActiveLevel>().0.ages?;
        let finale_over = schedule.finale_ends_at(now).is_some_and(|end| now >= end);
        (held_long_enough || finale_over).then(|| self.standings())
    }

    /// The camps that came furthest with a Project, best first: the longest it stood, then how far the one
    /// being built has come. A camp counts its best member.
    fn standings(&mut self) -> HallOfFameEntry {
        let now = self.tick();
        let world = self.app.world();
        let production = world.resource::<Production>();
        let score = |team: Team| {
            let standing = self
                .projects_standing_since
                .get(&team)
                .map_or(0, |&since| now - since);
            let held = standing.max(self.projects_held_longest.get(&team).copied().unwrap_or(0));
            let lane = production.lane(team, BuildItem::Structure(BuildingKind::Project).lane());
            let building = match (lane.ready, lane.queue.front()) {
                (Some(BuildingKind::Project), _) => 1.0,
                (_, Some(BuildItem::Structure(BuildingKind::Project))) => {
                    lane.progress_secs / BuildingKind::Project.spec().build_secs
                }
                _ => 0.0,
            };
            (held, (building * 1000.0) as u64)
        };
        let alliances = world.resource::<Diplomacy>().alliances();
        let camp_of = |team: Team| {
            let mut camp = alliances
                .iter()
                .find(|camp| camp.contains(&team))
                .cloned()
                .unwrap_or_else(|| vec![team]);
            camp.sort();
            camp
        };
        let player_camps: BTreeSet<Vec<Team>> = self
            .sides_of_players
            .values()
            .map(|&team| camp_of(team))
            .collect();
        let mut camps: Vec<((u64, u64), Vec<Team>)> = player_camps
            .into_iter()
            .map(|camp| {
                (
                    camp.iter()
                        .map(|&team| score(team))
                        .max()
                        .unwrap_or_default(),
                    camp,
                )
            })
            .filter(|&(best, _)| best != (0, 0))
            .collect();
        camps.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let places = camps
            .into_iter()
            .take(PLACES_IN_THE_HALL)
            .map(|(_, camp)| {
                camp.into_iter()
                    .map(|team| FamedSide {
                        color: self.colors.get(&team).copied(),
                        name: self
                            .nicknames
                            .get(&team)
                            .cloned()
                            .unwrap_or_else(|| format!("Player {}", team.index())),
                    })
                    .collect()
            })
            .collect();
        let map_seed = world.resource::<ActiveLevel>().0.map_seed;
        HallOfFameEntry::now(map_seed, places)
    }

    /// The world is over: it goes into the hall of fame beside its save, its players are told who won and
    /// let go, and a new world grows from the next seed in the first age, kept where this one was.
    pub(super) fn end_the_world(&mut self, entry: HallOfFameEntry) {
        let reason = format!(
            "The world was won by {}. Enter again for the next one.",
            entry.winners()
        );
        for player in &self.players {
            player.connection.send(&Message::Refused {
                reason: reason.clone(),
            });
        }
        let level = &self.app.world().resource::<ActiveLevel>().0;
        let next_seed = level.map_seed + 1;
        let ages = level.ages.map(AgeSchedule::restarted);
        let store = self.store.take();
        let absence = self.absence;
        *self = Self::with_ages(next_seed, ages);
        self.absence = absence;
        let Some(kept) = store else {
            return;
        };
        let directory = kept.store.directory().to_path_buf();
        // The entry goes in once the next world is saved: a crash before then resumes the ended world,
        // which ends again and writes it then, never twice.
        match self.keep_in(kept.store, kept.every) {
            Ok(_) => {
                if let Err(error) = hall_of_fame::add(&directory, entry) {
                    warn!("could not write the hall of fame: {error}");
                }
            }
            Err(error) => warn!("could not save the new world: {error}"),
        }
    }
}
