use bevy::prelude::*;

use super::WorldHost;
use rimefront_sim::levels::{ActiveLevel, LevelDefinition};
use rimefront_sim::match_flow::forbidden_items;
use rimefront_sim::sim::catalog::{Team, UnitKind};
use rimefront_sim::sim::components::{Building, Unit};
use rimefront_sim::sim::determinism::SimId;
use rimefront_sim::sim::economy::Economies;
use rimefront_sim::sim::notifications::{News, SideNews};
use rimefront_sim::sim::player_commands::SimulationTick;
use rimefront_sim::sim::production::Production;
use rimefront_sim::sim::promotion::{AgeTurned, make_successor, promotions_wanted};

/// A side that arrives this far into an age has its first promotion for free when the age turns.
const LATE_IN_AN_AGE: f64 = 0.75;

/// A resumed world starts in the age its saved tick falls in, without turning it again: nothing is
/// refunded and nobody is told, and structures are spared only for what was left of the calm.
pub(super) fn settle_the_age(world: &mut World, age_turned: Option<u64>) {
    let level = world.resource::<ActiveLevel>().0.clone();
    let Some(schedule) = level.ages else {
        return;
    };
    let now = schedule.advanced_to(world.resource::<SimulationTick>().0);
    let level = LevelDefinition {
        era: now.age,
        ages: Some(now),
        ..level
    };
    let mut production = world.resource_mut::<Production>();
    production.set_era(level.era);
    production.forbid_to_every_side(forbidden_items(&level));
    world.resource_mut::<ActiveLevel>().0 = level;
    world.resource_mut::<AgeTurned>().0 = age_turned;
}

impl WorldHost {
    /// Whether the age has run `LATE_IN_AN_AGE` of its course, with another age to come.
    pub(super) fn late_in_the_age(&self) -> bool {
        let Some(schedule) = self.app.world().resource::<ActiveLevel>().0.ages else {
            return false;
        };
        let now = self.tick();
        let Some(turn) = schedule.next_turn_after(now) else {
            return false;
        };
        let started = schedule.age_started_at(now);
        (now - started) as f64 >= LATE_IN_AN_AGE * (turn - started) as f64
    }

    /// When the age turns, a side that arrived late in the old one is promoted whole for free, and the side
    /// of a player who is away as far as its credits go, defences first, then its dearest units.
    pub(super) fn promote_sides_the_age_left_behind(&mut self) {
        let mut late = std::mem::take(&mut self.late_in_the_age);
        if !self.level_side_taken {
            late.insert(Team::Azure);
        }
        let mut away: Vec<Team> = self.away_since.keys().copied().collect();
        away.sort();
        for &team in &late {
            let tally = self.promote_side(team, false);
            self.tell_of_promotions(team, tally, away.contains(&team));
        }
        for team in away.into_iter().filter(|team| !late.contains(team)) {
            let tally = self.promote_side(team, true);
            self.tell_of_promotions(team, tally, true);
        }
    }

    /// A player present is told at once, one away when they return; nobody is told of nothing.
    fn tell_of_promotions(&mut self, team: Team, (promoted, unpromoted): (u32, u32), away: bool) {
        if promoted == 0 && unpromoted == 0 {
            return;
        }
        if away {
            let tally = self.promoted_while_away.entry(team).or_default();
            tally.0 += promoted;
            tally.1 += unpromoted;
            return;
        }
        self.app.world_mut().write_message(News::to(
            team,
            SideNews::PromotedWithTheAge {
                promoted,
                unpromoted,
            },
        ));
    }

    /// Promotes what `team` has of an older age where it stands, paying from its credits as far as they go
    /// when `paying`; how many were promoted and how many were too dear.
    fn promote_side(&mut self, team: Team, paying: bool) -> (u32, u32) {
        let world = self.app.world_mut();
        let era = world.resource::<ActiveLevel>().0.era;
        let units: Vec<(SimId, UnitKind, Team, Vec3)> = world
            .query::<(&SimId, &Unit, &Team, &Transform)>()
            .iter(world)
            .map(|(&id, unit, &owner, transform)| (id, unit.0, owner, transform.translation))
            .collect();
        let structures: Vec<(SimId, Building, Team)> = world
            .query::<(&SimId, &Building, &Team)>()
            .iter(world)
            .map(|(&id, building, &owner)| {
                let building = Building {
                    kind: building.kind,
                    origin: building.origin,
                };
                (id, building, owner)
            })
            .collect();
        let wanted = promotions_wanted(
            team,
            era,
            units,
            structures
                .iter()
                .map(|(id, building, owner)| (*id, building, owner)),
            false,
        );
        let (mut promoted, mut unpromoted) = (0, 0);
        for item in wanted {
            let price = if paying { item.cost() } else { 0 };
            let mut economies = world.resource_mut::<Economies>();
            let credits = &mut economies.of_mut(team).credits;
            if *credits < price {
                unpromoted += 1;
                continue;
            }
            *credits -= price;
            if make_successor(world, team, item) {
                promoted += 1;
            } else {
                world.resource_mut::<Economies>().of_mut(team).credits += price;
            }
        }
        (promoted, unpromoted)
    }
}
