mod common;

use bevy::prelude::*;
use common::{Battle, BattleSetup};
use rimefront::missions::levels::{ActiveLevel, Difficulty, SkirmishOptions};
use rimefront::sim::catalog::{ArmorClass, BuildingKind, Team, UnitKind};
use rimefront::sim::components::{Building, Health, Mobile, Unit};
use rimefront::sim::engineers::{EngineerJob, EngineerTask};
use rimefront::sim::eras::{Era, UnitLine};
use rimefront::sim::player_commands::PlayerCommand;
use rimefront::sim::production::Production;
use rimefront::sim::transport::Passengers;

const PRODUCER_SITE: IVec2 = IVec2::new(14, 50);
const REQUIREMENT_SITE: IVec2 = IVec2::new(14, 40);
const BESIDE_THE_PRODUCER: IVec2 = IVec2::new(20, 50);
const PLANT_SITE: IVec2 = IVec2::new(30, 46);
const REFINERY_SITE: IVec2 = IVec2::new(10, 52);
const FIELD: IVec2 = IVec2::new(24, 45);

fn members_of(line: UnitLine) -> Vec<UnitKind> {
    Era::ALL
        .into_iter()
        .filter_map(|era| UnitKind::of_line_in(line, era))
        .collect()
}

fn battle_in(era: Era) -> Battle {
    let mut battle = Battle::sandbox();
    battle.world().resource_mut::<ActiveLevel>().0.era = era;
    battle.run_for(0.5);
    battle
}

fn health(battle: &mut Battle, entity: Entity) -> f32 {
    battle
        .world()
        .get::<Health>(entity)
        .map_or(0.0, |health| health.current)
}

fn wound(battle: &mut Battle, entity: Entity, share: f32) {
    let mut health = battle.world().get_mut::<Health>(entity).unwrap();
    health.current = health.max * share;
}

fn stand_still(battle: &mut Battle, unit: Entity) {
    if let Some(mut mobile) = battle.world().get_mut::<Mobile>(unit) {
        mobile.stop();
    }
}

#[test]
fn every_healer_of_every_age_treats_wounded_infantry_of_its_age() {
    let healers = members_of(UnitLine::Healer);
    assert_eq!(healers.len(), Era::ALL.len(), "{healers:?}");
    for healer_kind in healers {
        let era = healer_kind.era();
        let soldier_kind = UnitKind::of_line_in(UnitLine::Infantry, era).unwrap();
        let mut battle = battle_in(era);
        let healer = battle.spawn_unit(healer_kind, Team::Azure, FIELD);
        let soldier = battle.spawn_unit(soldier_kind, Team::Azure, FIELD + IVec2::new(2, 0));
        stand_still(&mut battle, healer);
        stand_still(&mut battle, soldier);
        wound(&mut battle, soldier, 0.3);
        let before = health(&mut battle, soldier);
        battle.run_for(5.0);
        assert!(
            health(&mut battle, soldier) > before,
            "{healer_kind:?} did not treat a wounded {soldier_kind:?}"
        );
    }
}

fn owner_of_plant(battle: &mut Battle) -> Option<Team> {
    let world = battle.world();
    world
        .query::<(&Building, &Team)>()
        .iter(world)
        .find(|(building, _)| building.origin == PLANT_SITE)
        .map(|(_, &team)| team)
}

fn send(battle: &mut Battle, builder: Entity, building: Entity, job: EngineerJob) {
    battle
        .world()
        .entity_mut(builder)
        .insert(EngineerTask::new(building, job));
}

#[test]
fn every_builder_of_every_age_captures_an_enemy_structure() {
    let builders = members_of(UnitLine::Builder);
    assert_eq!(builders.len(), Era::ALL.len(), "{builders:?}");
    for kind in builders {
        let mut battle = battle_in(kind.era());
        battle.construct(BuildingKind::PowerPlant, Team::Crimson, PLANT_SITE);
        let plant = battle
            .building(Team::Crimson, BuildingKind::PowerPlant)
            .unwrap();
        wound(&mut battle, plant, 0.4);
        let builder = battle.spawn_unit(kind, Team::Azure, PLANT_SITE + IVec2::new(-8, 0));
        send(&mut battle, builder, plant, EngineerJob::Capture);
        let took = battle.run_until(30.0, |battle| owner_of_plant(battle) == Some(Team::Azure));
        assert!(took.is_some(), "{kind:?} never captured the structure");
    }
}

#[test]
fn every_builder_of_every_age_repairs_an_own_structure() {
    for kind in members_of(UnitLine::Builder) {
        let mut battle = battle_in(kind.era());
        battle.construct(BuildingKind::PowerPlant, Team::Azure, PLANT_SITE);
        let plant = battle
            .building(Team::Azure, BuildingKind::PowerPlant)
            .unwrap();
        wound(&mut battle, plant, 0.2);
        let builder = battle.spawn_unit(kind, Team::Azure, PLANT_SITE + IVec2::new(-8, 0));
        send(&mut battle, builder, plant, EngineerJob::Repair);
        battle.run_until(30.0, |battle| !battle.alive(builder));
        let full = BuildingKind::PowerPlant.spec().max_health;
        assert_eq!(
            health(&mut battle, plant),
            full,
            "{kind:?} did not repair the structure"
        );
    }
}

#[test]
fn every_transport_of_every_age_carries_infantry_of_its_age() {
    let transports = members_of(UnitLine::Transport);
    assert!(transports.len() >= 4, "{transports:?}");
    for kind in transports {
        let era = kind.era();
        let soldier_kind = UnitKind::of_line_in(UnitLine::Infantry, era).unwrap();
        let mut battle = battle_in(era);
        let carrier = battle.spawn_unit(kind, Team::Azure, FIELD);
        let soldiers: Vec<_> = (0..2)
            .map(|k| battle.spawn_unit(soldier_kind, Team::Azure, FIELD + IVec2::new(k, 3)))
            .collect();
        let units = soldiers.iter().map(|&s| battle.sim_id(s)).collect();
        let carrier_id = battle.sim_id(carrier);
        battle.issue(
            Team::Azure,
            PlayerCommand::Board {
                units,
                carrier: carrier_id,
            },
        );
        battle.run_for(10.0);
        let riding = battle
            .world()
            .get::<Passengers>(carrier)
            .map_or(0, |riding| riding.0.len());
        assert_eq!(riding, 2, "{kind:?} took {riding} of 2 {soldier_kind:?}");
    }
}

#[test]
fn every_harvester_of_every_age_earns_credits() {
    let harvesters = members_of(UnitLine::Harvester);
    assert_eq!(harvesters.len(), Era::ALL.len(), "{harvesters:?}");
    for kind in harvesters {
        let mut battle = battle_in(kind.era());
        battle.construct(BuildingKind::Refinery, Team::Azure, REFINERY_SITE);
        for delivered in battle.units(Team::Azure, None) {
            battle.world().entity_mut(delivered).despawn();
        }
        battle.spawn_unit(kind, Team::Azure, REFINERY_SITE + IVec2::new(5, 0));
        let before = battle.credits(Team::Azure);
        let earned = battle.run_until(240.0, |battle| battle.credits(Team::Azure) > before);
        assert!(earned.is_some(), "{kind:?} delivered nothing in 4 minutes");
    }
}

#[test]
fn the_anti_air_defence_of_every_age_brings_down_its_aircraft() {
    let aircraft: Vec<_> = UnitKind::ALL
        .into_iter()
        .filter(|kind| kind.spec().armor == ArmorClass::Aircraft)
        .collect();
    assert!(!aircraft.is_empty());
    for kind in aircraft {
        let era = kind.era();
        let defence = BuildingKind::FlakCannon
            .in_era(era)
            .unwrap_or_else(|| panic!("{era:?} flies {kind:?} but has no anti-air defence"));
        let mut battle = battle_in(era);
        battle.construct(defence, Team::Azure, FIELD);
        let plane = battle.spawn_unit(kind, Team::Crimson, FIELD + IVec2::new(4, 2));
        battle.run_until(30.0, |battle| !battle.alive(plane));
        assert!(
            !battle.alive(plane),
            "{defence:?} never brought down {kind:?}"
        );
    }
}

fn kind_of(battle: &mut Battle, unit: Entity) -> UnitKind {
    battle.world().get::<Unit>(unit).expect("unit exists").0
}

fn team_that_fields(battle: &mut Battle, kind: UnitKind) -> Team {
    let Some(faction) = kind.spec().faction else {
        return Team::Azure;
    };
    let production = battle.world().resource::<Production>();
    [Team::Azure, Team::Crimson]
        .into_iter()
        .find(|&team| production.faction_of(team) == faction)
        .expect("one side fields every faction")
}

#[test]
fn every_line_is_promoted_into_every_next_age_it_reaches() {
    let mut promoted_lines = std::collections::HashSet::new();
    for kind in UnitKind::ALL {
        let Some((next, into)) = Era::playable()
            .filter(|&era| era > kind.era())
            .find_map(|era| kind.promoted_into(era).map(|into| (era, into)))
        else {
            continue;
        };
        let mut battle = battle_in(kind.era());
        let team = team_that_fields(&mut battle, into);
        let spec = into.spec();
        battle.construct(BuildingKind::PowerPlant, team, IVec2::new(6, 44));
        battle.construct(spec.producer, team, PRODUCER_SITE);
        if let Some(requirement) = spec.requires {
            battle.construct(requirement, team, REQUIREMENT_SITE);
        }
        let unit = battle.spawn_unit(kind, team, BESIDE_THE_PRODUCER);
        stand_still(&mut battle, unit);
        battle.world().resource_mut::<ActiveLevel>().0.era = next;
        battle.run_for(0.5);
        battle.set_credits(team, 20_000);
        let id = battle.sim_id(unit);
        battle.issue(team, PlayerCommand::Promote { ids: vec![id] });
        let promoted = battle.run_until(spec.build_secs + 30.0, |battle| {
            battle.alive(unit) && kind_of(battle, unit) == into
        });
        assert!(
            promoted.is_some(),
            "{kind:?} was never promoted into {into:?}"
        );
        promoted_lines.insert(kind.line());
    }
    let lines_of_several_ages: std::collections::HashSet<_> = UnitKind::ALL
        .into_iter()
        .map(UnitKind::line)
        .filter(|&line| members_of(line).len() > 1)
        .collect();
    assert_eq!(promoted_lines, lines_of_several_ages);
}

const COMPUTER_PATIENCE_SECS: f32 = 25.0 * 60.0;
const WAVE_DAMAGE: f32 = 1000.0;

fn structure_damage(battle: &mut Battle, team: Team) -> f32 {
    let world = battle.world();
    world
        .query::<(&Building, &Team, &Health)>()
        .iter(world)
        .filter(|(_, owner, _)| **owner == team)
        .map(|(_, _, health)| health.max - health.current)
        .sum()
}

#[test]
fn the_computer_of_every_difficulty_builds_up_and_attacks_in_every_age() {
    for era in Era::ALL {
        for difficulty in Difficulty::ALL {
            let level = SkirmishOptions {
                era,
                difficulty,
                ..default()
            }
            .to_level();
            let mut battle = Battle::new(BattleSetup {
                enemy_ai: true,
                starting_forces: true,
                level: Some(level),
            });
            battle.despawn_units(Team::Azure);
            let structures_at_start = battle.buildings(Team::Crimson).len();
            let player_structures = battle.buildings(Team::Azure).len();
            let attacked = battle.run_until(COMPUTER_PATIENCE_SECS, |battle| {
                structure_damage(battle, Team::Azure) > WAVE_DAMAGE
                    || battle.buildings(Team::Azure).len() < player_structures
            });
            assert!(
                attacked.is_some(),
                "{era:?} {difficulty:?}: no wave reached the base in {COMPUTER_PATIENCE_SECS} s"
            );
            assert!(
                battle.buildings(Team::Crimson).len() > structures_at_start,
                "{era:?} {difficulty:?}: the computer built nothing"
            );
        }
    }
}

/// A scout that found the player's base, or soldiers rallied outside their own, used to march on it anyway.
#[test]
fn easy_and_normal_leave_the_player_alone_in_their_quiet_opening() {
    for era in Era::ALL {
        for difficulty in [Difficulty::Easy, Difficulty::Normal] {
            let level = SkirmishOptions {
                era,
                difficulty,
                ..default()
            }
            .to_level();
            let mut battle = Battle::new(BattleSetup {
                enemy_ai: true,
                starting_forces: true,
                level: Some(level),
            });
            battle.despawn_units(Team::Azure);
            let quiet_secs = difficulty.first_attack_after_secs() - 5.0;
            let player_structures = battle.buildings(Team::Azure).len();
            let attacked = battle.run_until(quiet_secs, |battle| {
                structure_damage(battle, Team::Azure) > 0.0
                    || battle.buildings(Team::Azure).len() < player_structures
            });
            assert_eq!(
                attacked, None,
                "{era:?} {difficulty:?}: attacked within the quiet {quiet_secs} s"
            );
        }
    }
}
