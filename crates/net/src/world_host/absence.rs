use std::collections::hash_map::Entry;
use std::time::Duration;

use bevy::prelude::*;

use super::{WorldHost, ticks_in};
use rimefront_sim::SIMULATION_TICK;
use rimefront_sim::sim::catalog::{BuildingKind, Team};
use rimefront_sim::sim::components::{Building, Harvester, Health, Unit};
use rimefront_sim::sim::determinism::SimId;
use rimefront_sim::sim::match_stats::MatchStats;
use rimefront_sim::sim::notifications::{AwayLosses, AwayReport, News, SideNews};
use rimefront_sim::sim::player_commands::{
    CommandQueue, GroundOrder, PlayerCommand, SimulationTick,
};
use rimefront_sim::sim::sides::{Shelter, side_stands};

/// How a world treats the sides of players who are away.
#[derive(Clone, Copy, Debug)]
pub struct AbsenceRules {
    /// Away this long, a side is sheltered; long enough that leaving does not get anyone out of a fight.
    pub shelter_after: Duration,
    /// Away this long, a side's units and structures start to decay.
    pub decay_after: Duration,
    /// How long decay takes to wear down something unhurt.
    pub decay_over: Duration,
}

impl Default for AbsenceRules {
    fn default() -> Self {
        let day = Duration::from_secs(24 * 60 * 60);
        Self {
            shelter_after: Duration::from_secs(120),
            decay_after: 3 * day,
            decay_over: 2 * day,
        }
    }
}

impl WorldHost {
    pub(super) fn shelter_sides_of_absent_players(&mut self) {
        let now = self.tick();
        let present: Vec<Team> = self
            .players
            .iter()
            .filter_map(|player| player.team)
            .collect();
        let shelter_after = ticks_in(self.absence.shelter_after);
        let mut shelter = *self.app.world().resource::<Shelter>();
        let mut newly_sheltered = Vec::new();
        let sides: Vec<Team> = self.sides_of_players.values().copied().collect();
        for team in sides {
            if present.contains(&team) {
                if let Some(since) = self.away_since.remove(&team) {
                    self.welcome_back(team, now - since);
                }
                shelter.0.remove(team);
                continue;
            }
            let losses = self.losses_of(team);
            if let Entry::Vacant(left) = self.away_since.entry(team) {
                left.insert(now);
                self.losses_when_left.insert(team, losses);
            }
            let since = self.away_since[&team];
            if now - since >= shelter_after && !shelter.covers(team) {
                shelter.0.insert(team);
                newly_sheltered.push(team);
            }
        }
        self.app.insert_resource(shelter);
        for team in newly_sheltered {
            self.send_units_home(team);
        }
    }

    /// A player back after long enough away to have been sheltered is told how long it was and what their
    /// side lost meanwhile, if the world kept count, and what the world promoted for them.
    fn welcome_back(&mut self, team: Team, ticks_away: u64) {
        let before = self.losses_when_left.remove(&team);
        if let Some((promoted, unpromoted)) = self.promoted_while_away.remove(&team) {
            self.app.world_mut().write_message(News::to(
                team,
                SideNews::PromotedWithTheAge {
                    promoted,
                    unpromoted,
                },
            ));
        }
        if ticks_away < ticks_in(self.absence.shelter_after) {
            return;
        }
        let now = self.losses_of(team);
        let losses = before.map(|before| AwayLosses {
            structures: now.structures.saturating_sub(before.structures),
            units: now.units.saturating_sub(before.units),
        });
        let minutes = (ticks_away as f64 * SIMULATION_TICK.as_secs_f64() / 60.0) as u32;
        self.app.world_mut().write_message(News::to(
            team,
            SideNews::WelcomeBack(AwayReport { minutes, losses }),
        ));
    }

    fn losses_of(&self, team: Team) -> AwayLosses {
        let tally = self.app.world().resource::<MatchStats>().of(team);
        AwayLosses {
            structures: tally.structures_lost,
            units: tally.units_lost,
        }
    }

    /// While its player is away a side rests at home: its units, harvesters aside, gather by its Command
    /// Center, and its harvesters and production stop on their own.
    fn send_units_home(&mut self, team: Team) {
        let world = self.app.world_mut();
        let home = world
            .query::<(&Building, &Team)>()
            .iter(world)
            .filter(|(_, owner)| **owner == team)
            .min_by_key(|(building, _)| building.kind != BuildingKind::CommandCenter)
            .map(|(building, _)| {
                building.origin + IVec2::new(1, building.kind.spec().footprint.y + 2)
            });
        let Some(home) = home else { return };
        let mut units: Vec<SimId> = world
            .query_filtered::<(&SimId, &Team, &Unit), Without<Harvester>>()
            .iter(world)
            .filter(|(_, owner, _)| **owner == team)
            .map(|(id, ..)| *id)
            .collect();
        if units.is_empty() {
            return;
        }
        units.sort();
        let now = *world.resource::<SimulationTick>();
        world.resource_mut::<CommandQueue>().issue(
            now,
            team,
            PlayerCommand::Ground {
                units,
                goal: home,
                order: GroundOrder::Move,
                queued: false,
                refinery: None,
                together: false,
            },
        );
    }

    /// The units and structures of a side away past `decay_after` lose health by the tick; once nothing of
    /// it stands, its player is forgotten and its site freed for the next newcomer.
    pub(super) fn wear_down_long_absent_sides(&mut self, ticks: u64) {
        let now = self.tick();
        let decay_after = ticks_in(self.absence.decay_after);
        let decaying: Vec<Team> = self
            .away_since
            .iter()
            .filter(|&(_, &since)| now - since >= decay_after)
            .map(|(&team, _)| team)
            .collect();
        if decaying.is_empty() || ticks == 0 {
            return;
        }
        let share = ticks as f32 / ticks_in(self.absence.decay_over).max(1) as f32;
        let world = self.app.world_mut();
        let mut things = world.query::<(&Team, &mut Health)>();
        for (team, mut health) in things.iter_mut(world) {
            if decaying.contains(team) {
                health.current -= health.max * share;
            }
        }
        for team in decaying {
            if !side_stands(self.app.world_mut(), team) {
                self.retire(team);
            }
        }
    }
}
