mod common;

use bevy::prelude::*;
use common::{Battle, BattleSetup};
use rimefront::missions::levels::{BaseSite, Difficulty, LevelDefinition, SkirmishOptions};
use rimefront::missions::random_battle::{RandomBattleOptions, generate};
use rimefront::sim::catalog::{BuildingKind, Team, UnitKind};
use rimefront::sim::combat::Targets;
use rimefront::sim::components::{Health, Stance};
use rimefront::sim::match_stats::MatchStats;
use rimefront::sim::player_commands::PlayerCommand;
use rimefront::world::map::{GameMap, MapSize, base_sites, crystal_fields, map_bounds};
use rimefront::world::relief::{HeightEdit, Relief, active_relief};
use rimefront::world::terrain::Landscape;

const RIDGE_COLUMN: i32 = 30;
const ROW: i32 = 42;
const WEST: IVec2 = IVec2::new(RIDGE_COLUMN - 3, ROW);
const EAST: IVec2 = IVec2::new(RIDGE_COLUMN + 4, ROW);

fn empty_land(height_edits: Vec<HeightEdit>, fog_of_war: bool) -> Battle {
    let mut battle = Battle::new(BattleSetup {
        enemy_ai: false,
        starting_forces: false,
        level: Some(LevelDefinition {
            landscape: Landscape::Plains,
            height_edits,
            fog_of_war,
            ..default()
        }),
    });
    let bounds = map_bounds();
    let mut map = battle.world().resource_mut::<GameMap>();
    for cell in bounds.cells() {
        map.set_obstacle(cell, false);
    }
    battle
}

/// A hill two cells thick between `WEST` and `EAST`, cliffs on both sides, open at its ends.
fn ridge(half_length: i32) -> Vec<HeightEdit> {
    (ROW - half_length..=ROW + half_length)
        .flat_map(|y| {
            [RIDGE_COLUMN, RIDGE_COLUMN + 1].map(|x| HeightEdit {
                cell: IVec2::new(x, y),
                metres: 5.0,
            })
        })
        .collect()
}

fn hold_position(battle: &mut Battle, unit: Entity) {
    let units = vec![battle.sim_id(unit)];
    battle.issue(
        Team::Azure,
        PlayerCommand::SetStance {
            units,
            stance: Stance::HoldPosition,
        },
    );
}

fn seen_by_azure(battle: &mut Battle, entity: Entity) -> bool {
    battle
        .world()
        .resource::<Targets>()
        .get(entity)
        .is_some_and(|target| target.seen_by(Team::Azure))
}

fn is_hurt(battle: &mut Battle, entity: Entity) -> bool {
    battle
        .world()
        .get::<Health>(entity)
        .is_none_or(|health| health.fraction() < 1.0)
}

#[test]
fn a_ridge_hides_an_enemy_until_someone_looks_from_above() {
    for (land, seen) in [(Vec::new(), true), (ridge(8), false)] {
        let mut battle = empty_land(land, true);
        battle.spawn_unit(UnitKind::Scout, Team::Azure, WEST);
        let enemy = battle.spawn_unit(UnitKind::Harvester, Team::Crimson, EAST);
        battle.run_for(0.5);
        assert_eq!(seen_by_azure(&mut battle, enemy), seen);
    }
    let mut battle = empty_land(ridge(8), true);
    battle.spawn_unit(UnitKind::Scout, Team::Azure, WEST);
    let enemy = battle.spawn_unit(UnitKind::Harvester, Team::Crimson, EAST);
    battle.spawn_unit(UnitKind::Gunship, Team::Azure, WEST);
    battle.run_for(0.5);
    assert!(seen_by_azure(&mut battle, enemy));
}

#[test]
fn a_tank_holding_its_ground_cannot_shoot_through_a_ridge() {
    for (land, hurt) in [(Vec::new(), true), (ridge(8), false)] {
        let mut battle = empty_land(land, false);
        let tank = battle.spawn_unit(UnitKind::Tank, Team::Azure, WEST);
        let enemy = battle.spawn_unit(UnitKind::Harvester, Team::Crimson, EAST - IVec2::X);
        hold_position(&mut battle, tank);
        battle.run_for(6.0);
        assert_eq!(is_hurt(&mut battle, enemy), hurt);
    }
}

#[test]
fn artillery_shells_a_target_behind_a_ridge() {
    let mut battle = empty_land(ridge(8), false);
    battle.construct(BuildingKind::PowerPlant, Team::Crimson, EAST);
    battle.spawn_unit(UnitKind::Artillery, Team::Azure, WEST - IVec2::X * 3);
    battle.run_for(12.0);
    assert!(battle.damage_taken(Team::Crimson) > 0.0);
}

#[test]
fn an_attacker_drives_round_the_ridge_to_a_clear_shot() {
    let mut battle = empty_land(ridge(4), false);
    let tank = battle.spawn_unit(UnitKind::Tank, Team::Azure, WEST);
    let enemy = battle.spawn_unit(UnitKind::Harvester, Team::Crimson, EAST - IVec2::X);
    let hit = battle.run_until(25.0, |battle| is_hurt(battle, enemy));
    assert!(
        hit.is_some(),
        "the tank stayed at {}",
        battle.position(tank)
    );
}

#[test]
fn a_unit_on_a_hill_outranges_one_on_the_level() {
    let range = UnitKind::Tank.spec().weapon.unwrap().range;
    let radius = UnitKind::Engineer.spec().radius;
    let hilltop: Vec<HeightEdit> = (-1..=1)
        .flat_map(|y| (-1..=1).map(move |x| WEST + IVec2::new(x, y)))
        .map(|cell| HeightEdit { cell, metres: 5.0 })
        .collect();
    for (land, hurt) in [(Vec::new(), false), (hilltop, true)] {
        let mut battle = empty_land(land, false);
        let tank = battle.spawn_unit(UnitKind::Tank, Team::Azure, WEST);
        hold_position(&mut battle, tank);
        battle.run_for(0.5);
        let enemy = battle.spawn_unit(UnitKind::Engineer, Team::Crimson, EAST);
        let just_out_of_range = battle.position(tank).x + range + radius + 1.0;
        battle
            .world()
            .get_mut::<Transform>(enemy)
            .unwrap()
            .translation
            .x = just_out_of_range;
        battle.run_for(6.0);
        assert_eq!(is_hurt(&mut battle, enemy), hurt);
    }
}

#[test]
fn units_go_round_cliffs_and_over_ramps() {
    let mut walled = empty_land(ridge(6), false);
    let map = walled.world().resource::<GameMap>();
    let way_round = map.find_path(WEST, EAST).unwrap();
    assert!(way_round.len() > 10, "{way_round:?}");

    let ramp = [1.0, 2.0, 3.0, 3.0, 2.0, 1.0]
        .into_iter()
        .zip(RIDGE_COLUMN - 2..)
        .flat_map(|(metres, x)| {
            (ROW - 6..=ROW + 6).map(move |y| HeightEdit {
                cell: IVec2::new(x, y),
                metres,
            })
        })
        .collect();
    let mut ramped = empty_land(ramp, false);
    let map = ramped.world().resource::<GameMap>();
    assert_eq!(map.find_path(WEST, EAST).unwrap().len(), 8);
    assert!(!map.is_buildable(IVec2::new(RIDGE_COLUMN - 1, ROW)));
}

#[test]
fn every_base_and_crystal_field_of_a_hilly_map_can_be_reached() {
    let mut hill_shares = Vec::new();
    let mut climbable_shares = Vec::new();
    for seed in 0..36 {
        let options = RandomBattleOptions {
            relief: Relief::Hilly,
            map_size: [MapSize::Standard, MapSize::Large, MapSize::Huge][seed as usize % 3],
            ..default()
        };
        let mut battle = Battle::new(BattleSetup {
            enemy_ai: false,
            starting_forces: false,
            level: Some(generate(&options, seed)),
        });
        let map = battle.world().resource::<GameMap>();
        let start = base_sites()[0];
        for base in base_sites() {
            assert!(map.find_path(start, base).is_some(), "seed {seed}: {base}");
        }
        for field in crystal_fields() {
            let crystal = map.nearest_crystal(field.center, 6).unwrap();
            assert!(
                map.find_path(start, crystal).is_some(),
                "seed {seed}: crystal at {crystal}"
            );
        }
        let land = active_relief().unwrap();
        let high: Vec<IVec2> = map_bounds().cells().filter(|&c| land.at(c) > 3.0).collect();
        let climbable = high
            .iter()
            .step_by(23)
            .filter(|&&c| map.is_passable(c) && map.find_path(start, c).is_some())
            .count();
        hill_shares.push(high.len() as f32 / map_bounds().area() as f32);
        climbable_shares.push(climbable as f32 / high.len().div_ceil(23).max(1) as f32);
    }
    let mean = |shares: &[f32]| shares.iter().sum::<f32>() / shares.len() as f32;
    let least = hill_shares.iter().copied().fold(1.0, f32::min);
    println!(
        "hills {:.2} (least {least:.2}), climbable {:.2}",
        mean(&hill_shares),
        mean(&climbable_shares)
    );
    assert!(mean(&hill_shares) > 0.12);
    assert!(mean(&climbable_shares) > 0.4);
}

#[test]
fn computers_build_and_fight_on_a_hilly_map() {
    let level = SkirmishOptions {
        relief: Relief::Hilly,
        difficulty: Difficulty::Hard,
        ..default()
    }
    .to_level();
    let mut battle = Battle::on_level(level);
    battle.add_ai(Team::Azure, BaseSite::SouthWest.origin(), Difficulty::Hard);
    battle.run_for(300.0);
    for team in [Team::Azure, Team::Crimson] {
        assert!(
            battle.damage_taken(team) > 0.0,
            "{team:?} was never attacked"
        );
        let tally = *battle.world().resource::<MatchStats>().of(team);
        assert!(tally.units_trained >= 8, "{team:?}: {tally:?}");
        assert!(tally.structures_built >= 4, "{team:?}: {tally:?}");
    }
}

#[test]
fn heights_survive_a_round_trip_through_json_and_old_levels_stay_flat() {
    let level = LevelDefinition {
        relief: Relief::Hilly,
        height_edits: ridge(2),
        ..default()
    };
    let json = serde_json::to_string(&level).unwrap();
    assert_eq!(
        serde_json::from_str::<LevelDefinition>(&json).unwrap(),
        level
    );
    let old: LevelDefinition = serde_json::from_str(r#"{"name":"Old"}"#).unwrap();
    old.shape_the_world();
    assert!(active_relief().is_none());
}
