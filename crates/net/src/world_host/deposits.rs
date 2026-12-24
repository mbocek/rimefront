use bevy::prelude::*;

use super::WorldHost;
use rimefront_sim::sim::catalog::{BuildingKind, Team};
use rimefront_sim::sim::components::Building;
use rimefront_sim::sim::notifications::{News, SideNews};
use rimefront_sim::sim::sides::Shelter;
use rimefront_sim::world::deposits::lay_new_deposit;
use rimefront_sim::world::map::GameMap;

/// A deposit counts as fresh while crystal lies this close to its middle.
const DEPOSIT_REACH: i32 = 6;

/// Mining sides for each deposit a world grows at a time: in a soak with twenty players, one deposit a
/// round let the crystal fall to a sixth in three hours (`rimefront-world-soak`).
const SIDES_PER_DEPOSIT: usize = 4;

impl WorldHost {
    /// A deposit for every few sides that mine (those with a refinery, their players present), and at least
    /// one; every player present is told crystal surfaced, not where.
    pub(super) fn grow_deposits(&mut self, round: u64) {
        let mut present: Vec<Team> = self
            .players
            .iter()
            .filter_map(|player| player.team)
            .collect();
        present.sort_by_key(|team| team.index());
        present.dedup();
        let mining = self.mining_sides();
        let deposits = mining.div_ceil(SIDES_PER_DEPOSIT).max(1) as u64;
        let laid = (0..deposits)
            .filter(|index| self.grow_a_deposit(round * 256 + index, mining))
            .count();
        if laid == 0 {
            return;
        }
        for team in present {
            self.app
                .world_mut()
                .write_message(News::to(team, SideNews::CrystalSurfaced));
        }
    }

    pub(super) fn mining_sides(&mut self) -> usize {
        let world = self.app.world_mut();
        let shelter = *world.resource::<Shelter>();
        let mut mining: Vec<Team> = world
            .query::<(&Building, &Team)>()
            .iter(world)
            .filter(|(building, owner)| {
                building.kind == BuildingKind::Refinery && !shelter.covers(**owner)
            })
            .map(|(_, owner)| *owner)
            .collect();
        mining.sort_by_key(|team| team.index());
        mining.dedup();
        mining.len()
    }

    /// A new crystal deposit somewhere in the world, while fewer are fresh than one more than the sides
    /// that mine; whether one was laid.
    fn grow_a_deposit(&mut self, turn: u64, mining: usize) -> bool {
        let world = self.app.world();
        let map = world.resource::<GameMap>();
        let fresh = self
            .deposits
            .iter()
            .filter(|&&middle| {
                (-DEPOSIT_REACH..=DEPOSIT_REACH)
                    .flat_map(|dy| {
                        (-DEPOSIT_REACH..=DEPOSIT_REACH).map(move |dx| IVec2::new(dx, dy))
                    })
                    .any(|offset| map.crystal_at(middle + offset) > 0)
            })
            .count();
        if fresh > mining {
            return false;
        }
        let Some((middle, laid)) = lay_new_deposit(self.app.world_mut(), turn) else {
            return false;
        };
        self.deposits.push(middle);
        for (cell, amount) in laid {
            self.mined.record(cell, amount);
        }
        true
    }
}
