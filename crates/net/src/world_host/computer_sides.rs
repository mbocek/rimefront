use bevy::prelude::*;

use super::WorldHost;
use rimefront_sim::levels::Difficulty;
use rimefront_sim::sim::ai::{AiCommander, AiCommanders};
use rimefront_sim::sim::catalog::Team;
use rimefront_sim::sim::components::Building;
use rimefront_sim::sim::economy::Economies;
use rimefront_sim::sim::production::Production;
use rimefront_sim::sim::sides::{retire_side, side_stands};
use rimefront_sim::world::map::base_sites;
use rimefront_sim::world::sites::free_starting_site;

/// A newcomer whose site has no computer side this many cells away gets one beside them: a little more than
/// the spacing of sites, so a computer side is one site away at most.
pub(super) const COMPUTER_NEIGHBOUR_REACH: f32 = 80.0;

/// A computer side gets harder beside a player with this many structures that keep a side alive, and harder
/// again past the second.
pub(super) const STRUCTURES_FOR_A_HARD_NEIGHBOUR: usize = 8;
const STRUCTURES_FOR_A_BRUTAL_NEIGHBOUR: usize = 20;

impl WorldHost {
    /// A newcomer with no computer side near finds one on the free site nearest them.
    pub(super) fn give_a_computer_neighbour(&mut self, site: IVec2, difficulty: Difficulty) {
        let has_one = self
            .computer_sides
            .values()
            .any(|&computer| (computer - site).as_vec2().length() <= COMPUTER_NEIGHBOUR_REACH);
        if has_one {
            return;
        }
        let Some((team, computer_site)) = self.deploy_side_near(site) else {
            return;
        };
        let world = self.app.world_mut();
        let era = world.resource::<Production>().era();
        world
            .resource_mut::<AiCommanders>()
            .0
            .push(AiCommander::new(team, computer_site, difficulty, era));
        world.resource_mut::<Economies>().of_mut(team).income_rate = difficulty.income_rate();
        self.computer_sides.insert(team, computer_site);
        self.paint(team, None);
    }

    /// Every player present whose computer neighbour fell, or who never had one, gets one, as hard as the
    /// player's base is big.
    pub(super) fn bring_computer_sides_to_players(&mut self) {
        let mut present: Vec<Team> = self
            .players
            .iter()
            .filter_map(|player| player.team)
            .collect();
        present.sort();
        present.dedup();
        for team in present {
            let Some(site) = self.site_of(team) else {
                continue;
            };
            let difficulty = self.neighbour_difficulty_for(team);
            self.give_a_computer_neighbour(site, difficulty);
        }
    }

    /// Where a player's side started: a generated site, or the level's first base for the first player.
    pub(super) fn site_of(&self, team: Team) -> Option<IVec2> {
        match self.sites.get(&team) {
            Some(&site) => Some(site),
            None => (team == Team::Azure).then(|| base_sites()[0]),
        }
    }

    pub(super) fn neighbour_difficulty_for(&mut self, team: Team) -> Difficulty {
        let world = self.app.world_mut();
        let structures = world
            .query::<(&Building, &Team)>()
            .iter(world)
            .filter(|(building, owner)| **owner == team && building.kind.keeps_a_side_alive())
            .count();
        if structures >= STRUCTURES_FOR_A_BRUTAL_NEIGHBOUR {
            Difficulty::Brutal
        } else if structures >= STRUCTURES_FOR_A_HARD_NEIGHBOUR {
            Difficulty::Hard
        } else {
            Difficulty::Normal
        }
    }

    /// A computer side with nothing left gives up its commander and its site.
    pub(super) fn retire_fallen_computer_sides(&mut self) {
        let fallen: Vec<(Team, IVec2)> = self
            .computer_sides
            .iter()
            .map(|(&team, &site)| (team, site))
            .filter(|&(team, _)| !side_stands(self.app.world_mut(), team))
            .collect();
        for (team, site) in fallen {
            self.computer_sides.remove(&team);
            self.colors.remove(&team);
            let world = self.app.world_mut();
            free_starting_site(world, site);
            retire_side(world, team);
        }
    }
}
