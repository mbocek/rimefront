use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::app::i18n::{tr, tr_fmt};
use crate::missions::levels::{
    BaseSite, Difficulty, EnemySetup, ForceSetup, LevelDefinition, Objective, Personality, Weather,
};
use crate::sim::catalog::{Alliance, Faction};
use crate::sim::eras::Era;
use crate::world::map::{
    MapSize, map_bounds, near_base, near_crystal_field, opposite_cell, set_map_size,
};
use crate::world::map_edits::{Brush, MapEdit};
use crate::world::relief::Relief;
use crate::world::season::Season;
use crate::world::terrain::{Landscape, set_terrain_seed};

pub const CREDIT_CHOICES: [i32; 5] = [3000, 5000, 8000, 12_000, 20_000];
const FOREST_CLUMPS: usize = 6;
const ROCK_CLUMPS: usize = 5;
const EXTRA_CRYSTAL_FIELDS: usize = 2;
const RAIN_CHANCE: f64 = 0.25;
/// Clumps stay this far inside the map edge, where the mountains begin.
const EDGE_MARGIN_CELLS: i32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DifficultyChoice {
    Fixed(Difficulty),
    /// Every opponent gets its own difficulty at random.
    Mixed,
}

impl DifficultyChoice {
    pub const ALL: [DifficultyChoice; 5] = [
        DifficultyChoice::Fixed(Difficulty::Easy),
        DifficultyChoice::Fixed(Difficulty::Normal),
        DifficultyChoice::Fixed(Difficulty::Hard),
        DifficultyChoice::Fixed(Difficulty::Brutal),
        DifficultyChoice::Mixed,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EraChoice {
    Fixed(Era),
    Random,
}

impl EraChoice {
    pub fn all() -> Vec<EraChoice> {
        Era::playable()
            .map(EraChoice::Fixed)
            .chain([EraChoice::Random])
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FactionChoice {
    Fixed(Faction),
    Random,
}

/// What the player decides about a random battle; the dice decide the rest.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RandomBattleOptions {
    pub opponents: usize,
    pub difficulty: DifficultyChoice,
    pub map_size: MapSize,
    pub relief: Relief,
    pub credits: i32,
    pub faction: FactionChoice,
    pub era: EraChoice,
}

impl Default for RandomBattleOptions {
    fn default() -> Self {
        Self {
            opponents: 1,
            difficulty: DifficultyChoice::Fixed(Difficulty::Normal),
            map_size: MapSize::Standard,
            relief: Relief::Gentle,
            credits: 5000,
            faction: FactionChoice::Fixed(Faction::Coalition),
            era: EraChoice::Fixed(Era::Modern),
        }
    }
}

/// Separates the dice for the sides from those for the ground, so changing a side never moves a forest.
const SIDES_DICE: u64 = 0x5eed_51de;
/// The commanders' personalities have their own dice too, so adding them changed no map or side.
const PERSONALITY_DICE: u64 = 0x5717_e5ed;
/// A random age has its own dice too, so choosing one changes no map, side or commander.
const ERA_DICE: u64 = 0xe7a_d1ce;

/// The same options and seed always give the same battle, so a map can be kept while the credits change.
pub fn generate(options: &RandomBattleOptions, seed: u64) -> LevelDefinition {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut sides = StdRng::seed_from_u64(seed ^ SIDES_DICE);
    let mut personalities = StdRng::seed_from_u64(seed ^ PERSONALITY_DICE);
    let landscape = Landscape::MIRRORED[rng.random_range(0..Landscape::MIRRORED.len())];
    let season = Season::ALL[rng.random_range(0..Season::ALL.len())];
    let weather = if rng.random_bool(RAIN_CHANCE) {
        Weather::Rain
    } else {
        Weather::Clear
    };
    let map_edits = scatter_clumps(&mut rng, options.map_size, seed);
    let mut corners = BaseSite::ALL.to_vec();
    shuffle(&mut corners, &mut sides);
    let opponents = options.opponents.clamp(1, 3);
    let player_faction = match options.faction {
        FactionChoice::Fixed(faction) => faction,
        FactionChoice::Random if sides.random_bool(0.5) => Faction::Syndicate,
        FactionChoice::Random => Faction::Coalition,
    };
    let alliance = match opponents {
        1 => Alliance::CoalitionAgainstSyndicate,
        2 => pick(
            &mut sides,
            &[Alliance::CoalitionAgainstSyndicate, Alliance::FreeForAll],
        ),
        _ => pick(&mut sides, &Alliance::ALL),
    };
    let enemies = corners[1..=opponents]
        .iter()
        .map(|&site| {
            let difficulty = match options.difficulty {
                DifficultyChoice::Fixed(difficulty) => difficulty,
                DifficultyChoice::Mixed => pick(
                    &mut sides,
                    &[Difficulty::Easy, Difficulty::Normal, Difficulty::Hard],
                ),
            };
            let rolled = pick(&mut personalities, &Personality::ALL);
            EnemySetup {
                force: ForceSetup {
                    site,
                    credits: options.credits,
                    ..default()
                },
                difficulty,
                personality: difficulty.rolled_personality(rolled),
            }
        })
        .collect();
    LevelDefinition {
        name: tr_fmt("Random battle {}", &[&format!("{:04}", seed % 10_000)]),
        briefing: tr("A battlefield rolled by the dice. Destroy every enemy.").to_string(),
        map_seed: seed,
        player: ForceSetup {
            site: corners[0],
            credits: options.credits,
            ..default()
        },
        enemies,
        objective: Objective::DestroyAllEnemies,
        alliance,
        landscape,
        weather,
        season,
        map_size: options.map_size,
        map_edits,
        player_faction,
        terrain_seed: Some(seed),
        relief: options.relief,
        events: Vec::new(),
        neutral_sites: true,
        era: rolled_era(options.era, seed),
        ..default()
    }
}

fn rolled_era(choice: EraChoice, seed: u64) -> Era {
    match choice {
        EraChoice::Fixed(era) => era,
        EraChoice::Random => {
            let playable: Vec<Era> = Era::playable().collect();
            pick(&mut StdRng::seed_from_u64(seed ^ ERA_DICE), &playable)
        }
    }
}

fn pick<T: Copy>(rng: &mut StdRng, choices: &[T]) -> T {
    choices[rng.random_range(0..choices.len())]
}

fn shuffle<T>(items: &mut [T], rng: &mut StdRng) {
    for index in (1..items.len()).rev() {
        items.swap(index, rng.random_range(0..=index));
    }
}

/// Forests, rock outcrops and extra crystal fields, each with a twin in the opposite half so neither corner
/// is favoured; the map editor's painter later skips water and base sites.
fn scatter_clumps(rng: &mut StdRng, map_size: MapSize, terrain_seed: u64) -> Vec<MapEdit> {
    set_map_size(map_size);
    set_terrain_seed(Some(terrain_seed));
    let bounds = map_bounds();
    let spread = bounds.spread();
    let by_area = |count: usize| (count as f32 * spread.x * spread.y).round() as usize;
    let mut edits = Vec::new();
    for (brush, clumps, radius) in [
        (Brush::Forest, by_area(FOREST_CLUMPS), 1..4),
        (Brush::Rock, by_area(ROCK_CLUMPS), 1..3),
        (Brush::Crystal, EXTRA_CRYSTAL_FIELDS, 2..4),
    ] {
        for _ in 0..clumps {
            let center = IVec2::new(
                rng.random_range(
                    bounds.min.x + EDGE_MARGIN_CELLS
                        ..bounds.min.x + bounds.size.x - EDGE_MARGIN_CELLS,
                ),
                rng.random_range(
                    bounds.min.y + EDGE_MARGIN_CELLS
                        ..bounds.min.y + bounds.size.y - EDGE_MARGIN_CELLS,
                ),
            );
            let radius = rng.random_range(radius.clone());
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let cell = center + IVec2::new(dx, dy);
                    let ragged_edge = (dx * dx + dy * dy) as f32
                        > (radius * radius) as f32 * rng.random_range(0.6..1.2);
                    if ragged_edge || near_base(cell) || near_crystal_field(cell) {
                        continue;
                    }
                    edits.push(MapEdit { cell, brush });
                    edits.push(MapEdit {
                        cell: opposite_cell(cell),
                        brush,
                    });
                }
            }
        }
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_age_is_chosen_or_rolled_without_moving_the_map() {
        let in_the_age = |era| RandomBattleOptions {
            era,
            ..RandomBattleOptions::default()
        };
        let industrial = generate(&in_the_age(EraChoice::Fixed(Era::Industrial)), 11);
        assert_eq!(industrial.era, Era::Industrial);
        let modern = generate(&RandomBattleOptions::default(), 11);
        assert_eq!(modern.era, Era::Modern);
        assert_eq!(
            LevelDefinition {
                era: Era::Modern,
                ..industrial
            },
            modern
        );
        let rolled: Vec<Era> = (0..40)
            .map(|seed| generate(&in_the_age(EraChoice::Random), seed).era)
            .collect();
        assert!(
            Era::playable().all(|era| rolled.contains(&era)),
            "{rolled:?}"
        );
    }

    #[test]
    fn the_same_seed_rolls_the_same_battle_and_another_one_differs() {
        let options = RandomBattleOptions::default();
        assert_eq!(generate(&options, 7), generate(&options, 7));
        assert_ne!(
            generate(&options, 7).map_edits,
            generate(&options, 8).map_edits
        );
    }

    #[test]
    fn a_rolled_battle_is_playable_with_the_chosen_sides_and_credits() {
        for seed in 0..40 {
            let options = RandomBattleOptions {
                opponents: 1 + seed as usize % 3,
                credits: 12_000,
                map_size: MapSize::ALL[seed as usize % MapSize::ALL.len()],
                ..default()
            };
            let level = generate(&options, seed);
            assert!(
                level.problems().is_empty(),
                "seed {seed}: {:?}",
                level.problems()
            );
            assert_eq!(level.enemies.len(), options.opponents);
            assert!(
                level
                    .enemies
                    .iter()
                    .all(|enemy| enemy.force.credits == 12_000)
            );
            assert_eq!(level.player.credits, 12_000);
        }
    }

    #[test]
    fn changing_the_credits_keeps_the_map() {
        let poor = generate(&RandomBattleOptions::default(), 3);
        let rich = generate(
            &RandomBattleOptions {
                credits: 20_000,
                ..default()
            },
            3,
        );
        assert_eq!(poor.map_edits, rich.map_edits);
        let mixed = generate(
            &RandomBattleOptions {
                difficulty: DifficultyChoice::Mixed,
                opponents: 3,
                ..default()
            },
            3,
        );
        assert_eq!(poor.map_edits, mixed.map_edits);
        assert_eq!(poor.landscape, rich.landscape);
    }
}
