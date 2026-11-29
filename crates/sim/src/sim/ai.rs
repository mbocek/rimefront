use std::collections::BTreeMap;

use bevy::prelude::*;
use rand::RngExt;
use serde::{Deserialize, Serialize};

use crate::levels::{Difficulty, Personality};
use crate::sim::abilities::{MINE_COST, Mine, lay_mine};
use crate::sim::army_mix::{Sightings, counter_weight};
use crate::sim::catalog::{ArmorClass, BuildingKind, ProjectileStyle, Team, UnitKind};
use crate::sim::combat::{DamageDealt, TargetInfo, Targets};
use crate::sim::components::*;
use crate::sim::determinism::{SimId, SimulationRng, in_simulation_order};
use crate::sim::economy::Economies;
use crate::sim::engineers::{EngineerJob, EngineerTask};
use crate::sim::eras::{DefenceLine, Era, UnitLine};
use crate::sim::fog::FogOfWar;
use crate::sim::intel::Intel;
use crate::sim::movement::order_move;
use crate::sim::neutral_sites::UnclaimedSite;
use crate::sim::production::{
    BuildItem, Lane, PlacementContext, Production, construct_building, owned_building_kinds,
    placement_context,
};
use crate::sim::research::Upgrade;
use crate::sim::servicing::{service_radius, waiting_spot};
use crate::sim::structures::{BeingSold, Repairing, StructureOrder, StructureOrderKind};
use crate::sim::support_powers::{SupportPower, SupportPowers};
use crate::sim::transport::{BoardingTask, CARRIER_CAPACITY, Embarked, Passengers, Unloading};
use crate::world::map::{
    CELL_SIZE, GameMap, cells_by_distance, footprint_cells, footprint_center, in_far_half,
    mirror_centre, opposite_cell, opposite_origin, world_to_cell,
};
use crate::world::sites::StartingSites;

const MAX_WAVE_SIZE: usize = 16;
const SPLIT_WAVES_FROM: usize = 6;
const FLANK_OFFSET: f32 = 24.0;
const RAID_SIZE: usize = 3;
const RAIDERS: [UnitLine; 3] = [UnitLine::Fast, UnitLine::Raider, UnitLine::Gunship];
/// With no enemy soldier in sight for this long, whatever waits at home goes hunting.
const QUIET_FRONT_SECS: f32 = 90.0;
const BASE_DEFENSE_RADIUS: f32 = 16.0 * CELL_SIZE;
const SITE_SEARCH_RADIUS: i32 = 14;
const CRYSTAL_SEARCH_RADIUS: i32 = 20;
const HARVESTERS_PER_REFINERY: usize = 2;
const COMBAT_UNIT_RESERVE: i32 = 400;
const RESEARCH_RESERVE: i32 = 1500;
const REPAIR_BELOW_HEALTH: f32 = 0.6;
const RETREAT_BELOW_HEALTH: f32 = 0.35;
const BACK_TO_THE_FRONT_HEALTH: f32 = 0.9;
const FORTIFY_INTERVAL_SECS: f32 = 3.0;
const ENGINEER_INTERVAL_SECS: f32 = 2.0;

const BUILD_PLAN: [BuildingKind; 19] = [
    BuildingKind::PowerPlant,
    BuildingKind::Barracks,
    BuildingKind::Refinery,
    BuildingKind::PowerPlant,
    BuildingKind::Factory,
    BuildingKind::GunTurret,
    BuildingKind::PowerPlant,
    BuildingKind::GunTurret,
    BuildingKind::Refinery,
    BuildingKind::PowerPlant,
    BuildingKind::TechCenter,
    BuildingKind::Helipad,
    BuildingKind::FlakCannon,
    BuildingKind::RocketBunker,
    BuildingKind::RepairBay,
    BuildingKind::Refinery,
    BuildingKind::GunTurret,
    BuildingKind::PowerPlant,
    BuildingKind::GunTurret,
];

/// One computer opponent: its team, home base and attack rhythm.
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct AiCommander {
    pub team: Team,
    pub base: IVec2,
    pub difficulty: Difficulty,
    #[serde(default)]
    pub personality: Personality,
    think_timer: f32,
    wave_size: usize,
    #[serde(default)]
    secs_since_enemy_army_seen: f32,
    #[serde(default = "long_ago")]
    secs_in_command: f32,
    #[serde(default = "long_ago")]
    secs_since_last_wave: f32,
    #[serde(skip)]
    scout: Option<Entity>,
    #[serde(default)]
    sightings: Sightings,
    /// The vehicle chosen but not yet affordable; the commander saves for it instead of choosing again,
    /// or only the cheap vehicles would ever be bought.
    #[serde(default)]
    planned_vehicle: Option<UnitKind>,
}

impl AiCommander {
    pub fn new(team: Team, base: IVec2, difficulty: Difficulty, era: Era) -> Self {
        Self {
            team,
            base,
            difficulty,
            personality: Personality::Balanced,
            think_timer: difficulty.think_interval_secs(),
            wave_size: difficulty.first_wave_size(era),
            secs_since_enemy_army_seen: 0.0,
            secs_in_command: 0.0,
            secs_since_last_wave: 0.0,
            scout: None,
            sightings: Sightings::default(),
            planned_vehicle: None,
        }
    }

    pub fn with_personality(mut self, personality: Personality) -> Self {
        self.personality = personality;
        self.wave_size = self
            .wave_size
            .saturating_add_signed(first_wave_change(personality))
            .max(MIN_FIRST_WAVE);
        self
    }
}

const MIN_FIRST_WAVE: usize = 3;

/// A game saved before commanders kept these clocks is well past any quiet opening or pause.
fn long_ago() -> f32 {
    f32::MAX
}

/// The fastest way to an army and its first strike, with defences left for later.
const RUSHER_PLAN: [BuildingKind; 16] = [
    BuildingKind::PowerPlant,
    BuildingKind::Barracks,
    BuildingKind::Refinery,
    BuildingKind::Factory,
    BuildingKind::PowerPlant,
    BuildingKind::Refinery,
    BuildingKind::PowerPlant,
    BuildingKind::TechCenter,
    BuildingKind::RepairBay,
    BuildingKind::PowerPlant,
    BuildingKind::GunTurret,
    BuildingKind::Helipad,
    BuildingKind::Refinery,
    BuildingKind::FlakCannon,
    BuildingKind::PowerPlant,
    BuildingKind::GunTurret,
];

/// Guns around the base before anything else, then artillery behind them.
const FORTRESS_PLAN: [BuildingKind; 20] = [
    BuildingKind::PowerPlant,
    BuildingKind::Barracks,
    BuildingKind::Refinery,
    BuildingKind::GunTurret,
    BuildingKind::PowerPlant,
    BuildingKind::Factory,
    BuildingKind::GunTurret,
    BuildingKind::RocketBunker,
    BuildingKind::PowerPlant,
    BuildingKind::GunTurret,
    BuildingKind::Refinery,
    BuildingKind::FlakCannon,
    BuildingKind::PowerPlant,
    BuildingKind::TechCenter,
    BuildingKind::GunTurret,
    BuildingKind::RepairBay,
    BuildingKind::FlakCannon,
    BuildingKind::PowerPlant,
    BuildingKind::GunTurret,
    BuildingKind::Refinery,
];

/// Straight to the Tech Center and a Repair Bay for the heavy tanks.
const ARMOURED_PLAN: [BuildingKind; 17] = [
    BuildingKind::PowerPlant,
    BuildingKind::Barracks,
    BuildingKind::Refinery,
    BuildingKind::PowerPlant,
    BuildingKind::Factory,
    BuildingKind::GunTurret,
    BuildingKind::PowerPlant,
    BuildingKind::Refinery,
    BuildingKind::TechCenter,
    BuildingKind::RepairBay,
    BuildingKind::GunTurret,
    BuildingKind::PowerPlant,
    BuildingKind::Refinery,
    BuildingKind::Helipad,
    BuildingKind::FlakCannon,
    BuildingKind::PowerPlant,
    BuildingKind::GunTurret,
];

/// Two Helipads as soon as the economy can pay for the Tech Center.
const AIR_POWER_PLAN: [BuildingKind; 17] = [
    BuildingKind::PowerPlant,
    BuildingKind::Barracks,
    BuildingKind::Refinery,
    BuildingKind::PowerPlant,
    BuildingKind::Factory,
    BuildingKind::GunTurret,
    BuildingKind::PowerPlant,
    BuildingKind::Refinery,
    BuildingKind::TechCenter,
    BuildingKind::Helipad,
    BuildingKind::PowerPlant,
    BuildingKind::Helipad,
    BuildingKind::FlakCannon,
    BuildingKind::GunTurret,
    BuildingKind::PowerPlant,
    BuildingKind::Refinery,
    BuildingKind::RepairBay,
];

fn build_plan(personality: Personality) -> &'static [BuildingKind] {
    match personality {
        Personality::Balanced => &BUILD_PLAN,
        Personality::Rusher => &RUSHER_PLAN,
        Personality::Fortress => &FORTRESS_PLAN,
        Personality::Armoured => &ARMOURED_PLAN,
        Personality::AirPower => &AIR_POWER_PLAN,
    }
}

fn first_wave_change(personality: Personality) -> isize {
    match personality {
        Personality::Rusher => -2,
        Personality::Fortress => 2,
        Personality::Balanced | Personality::Armoured | Personality::AirPower => 0,
    }
}

fn wave_growth_bonus(personality: Personality) -> usize {
    match personality {
        Personality::Rusher => 1,
        _ => 0,
    }
}

/// How much longer than usual a commander waits, with no enemy army in sight, before sending what it has.
fn patience(personality: Personality) -> f32 {
    match personality {
        Personality::Rusher => 0.6,
        Personality::Fortress => 1.5,
        Personality::Balanced | Personality::Armoured | Personality::AirPower => 1.0,
    }
}

/// How much more or less than usual a commander likes a unit; 1 for the balanced one.
fn preference(personality: Personality, kind: UnitKind) -> f32 {
    use UnitKind::*;
    match (personality, kind) {
        (Personality::Rusher, Scout | RaiderBike | Rifleman | FlameTrooper) => 2.0,
        (Personality::Rusher, Tank) => 1.3,
        (Personality::Rusher, Artillery | Bulwark | Bomber | Sniper) => 0.5,
        (Personality::Fortress, Artillery | Sniper | RepairTruck) => 2.0,
        (Personality::Fortress, MissileTruck | Bulwark | Rocketeer) => 1.5,
        (Personality::Fortress, Scout | RaiderBike) => 0.5,
        (Personality::Armoured, Bulwark) => 2.5,
        (Personality::Armoured, Tank) => 2.0,
        (Personality::Armoured, StealthTank | Rocketeer) => 1.5,
        (Personality::Armoured, Scout | RaiderBike) => 0.4,
        (Personality::AirPower, Gunship | Bomber) => 2.0,
        (Personality::AirPower, Fighter) => 1.5,
        (Personality::AirPower, Tank | Bulwark) => 0.8,
        _ => 1.0,
    }
}

/// The wish list in the units of the current era; a commander likes a line as much in every age.
fn mix_for(
    personality: Personality,
    mix: &[(UnitKind, f32)],
    production: &Production,
) -> Vec<(UnitKind, f32)> {
    mix.iter()
        .filter_map(|&(kind, weight)| {
            let of_the_age = production.unit_of_the_age(kind)?;
            Some((of_the_age, weight * preference(personality, kind)))
        })
        .collect()
}

#[derive(Resource, Clone, Default, Serialize, Deserialize, Debug)]
pub struct AiCommanders(pub Vec<AiCommander>);

type ArmyUnit<'a> = (
    Entity,
    &'a Unit,
    &'a Team,
    &'a Transform,
    &'a Health,
    &'a mut Mobile,
    Option<&'a AttackTarget>,
    Option<&'a mut Orders>,
    &'a SimId,
    Option<&'a Passengers>,
    Option<&'a BoardingTask>,
    Has<Embarked>,
);

pub fn command_enemies(
    mut commands: Commands,
    mut rng: ResMut<SimulationRng>,
    time: Res<Time>,
    targets: Res<Targets>,
    intel: Res<Intel>,
    mut commanders: ResMut<AiCommanders>,
    mut map: ResMut<GameMap>,
    mut production: ResMut<Production>,
    mut economies: ResMut<Economies>,
    buildings: Query<(&Building, &Team)>,
    unit_positions: Query<&Transform, With<Unit>>,
    mut army: Query<ArmyUnit>,
    starting_sites: Option<Res<StartingSites>>,
) {
    for ai in commanders.0.iter_mut() {
        ai.think_timer -= time.delta_secs();
        if ai.think_timer > 0.0 {
            continue;
        }
        ai.think_timer = ai.difficulty.think_interval_secs();

        let mut owned = owned_building_kinds(&buildings, ai.team);
        if owned.is_empty() {
            continue;
        }
        let placed = place_finished_structure(
            ai,
            &mut commands,
            &mut map,
            &mut production,
            intel.vision(ai.team),
            &buildings,
            &unit_positions,
        );
        owned.extend(placed);
        let team = ai.team;
        ai.sightings.observe(
            targets
                .iter()
                .filter(|t| !t.is_building && targets.hostile(t.team, team) && t.seen_by(team))
                .map(|t| t.armor),
        );
        let saving_for = plan_next_structure(
            ai.team,
            ai.personality,
            &ai.sightings,
            &mut production,
            &mut economies,
            &owned,
        );
        let harvesters = army
            .iter()
            .filter(|(_, unit, team, ..)| **team == ai.team && unit.0.is_harvester())
            .count();
        let base_positions: Vec<Vec3> = buildings
            .iter()
            .filter(|(_, owner)| **owner == ai.team)
            .map(|(building, _)| footprint_center(building.origin, building.kind.spec().footprint))
            .collect();
        let fighters_at_home = army
            .iter()
            .filter(|(_, unit, team, transform, ..)| {
                **team == ai.team
                    && fights(unit.0)
                    && base_positions
                        .iter()
                        .any(|base| base.distance(transform.translation) < BASE_DEFENSE_RADIUS)
            })
            .count();
        let army_full = ai
            .difficulty
            .army_at_home_limit(ai.wave_size)
            .is_some_and(|limit| fighters_at_home >= limit);
        train_units(
            &mut rng,
            ai,
            &mut production,
            &mut economies,
            &owned,
            harvesters,
            saving_for,
            army_full,
        );
        if saving_for.is_none() {
            pursue_research(ai.team, &mut production, &mut economies, &owned);
        }
        let knowledge = Knowledge {
            targets: &targets,
            intel: &intel,
            claimed_sites: claimed_sites(&starting_sites),
        };
        direct_army(
            ai,
            &knowledge,
            &map,
            production.era(),
            &buildings,
            &mut army,
            &mut commands,
        );
    }
}

/// Harvesters and engineers stay out of attack waves.
fn fights(kind: UnitKind) -> bool {
    !kind.is_harvester() && !kind.is_engineer()
}

/// The three cells beside a turret on the side facing the middle of the map, where a short wall shields it.
fn turret_shield(turret: IVec2) -> [IVec2; 3] {
    let toward_middle = (opposite_cell(turret) - turret).signum();
    let step_x = IVec2::new(toward_middle.x, 0);
    let step_y = IVec2::new(0, toward_middle.y);
    [turret + step_x, turret + step_x + step_y, turret + step_y]
}

/// Once its economy stands, a commander shields each gun turret with a short L of wall facing the enemy.
pub fn fortify_turrets(
    mut commands: Commands,
    time: Res<Time>,
    mut cadences: ResMut<crate::sim::cadence::SimulationCadences>,
    commanders: Res<AiCommanders>,
    mut map: ResMut<GameMap>,
    mut economies: ResMut<Economies>,
    production: Res<Production>,
    buildings: Query<(&Building, &Team)>,
    units: Query<&Transform, With<Unit>>,
) {
    if !cadences
        .turret_fortification
        .is_due(time.delta_secs(), FORTIFY_INTERVAL_SECS)
    {
        return;
    }
    let Some(wall) = production.structure_of_the_age(BuildingKind::Wall) else {
        return;
    };
    let occupied: Vec<IVec2> = units.iter().map(|t| world_to_cell(t.translation)).collect();
    for ai in &commanders.0 {
        let owned = owned_building_kinds(&buildings, ai.team);
        let economy_stands = owned.contains(&BuildingKind::Factory);
        if !economy_stands || !production.allows(ai.team, BuildItem::Structure(wall)) {
            continue;
        }
        let mut turrets: Vec<IVec2> = buildings
            .iter()
            .filter(|(building, team)| {
                **team == ai.team && building.kind.defence_line() == Some(DefenceLine::Tower)
            })
            .map(|(building, _)| building.origin)
            .collect();
        turrets.sort_by_key(|origin| (origin.y, origin.x));
        let shield_cells = turrets.into_iter().flat_map(turret_shield);
        for cell in shield_cells {
            let affordable =
                economies.of(ai.team).credits >= COMBAT_UNIT_RESERVE + wall.spec().cost;
            if !affordable {
                break;
            }
            if map.is_buildable(cell) && !occupied.contains(&cell) {
                construct_building(
                    &mut commands,
                    &mut map,
                    wall,
                    ai.team,
                    cell,
                    production.era(),
                );
                economies.of_mut(ai.team).credits -= wall.spec().cost;
            }
        }
    }
}

/// A commander keeps one engineer once it knows a structure worth taking. It sends it at once to the nearest
/// unclaimed neutral site its side has explored, and otherwise along with its attack wave, once that is out
/// in the field, to capture the nearest enemy structure it knows.
pub fn employ_engineers(
    mut commands: Commands,
    time: Res<Time>,
    mut cadences: ResMut<crate::sim::cadence::SimulationCadences>,
    commanders: Res<AiCommanders>,
    intel: Res<Intel>,
    targets: Res<Targets>,
    mut production: ResMut<Production>,
    mut economies: ResMut<Economies>,
    buildings: Query<(&Building, &Team)>,
    unclaimed_sites: Query<(Entity, &Building, &SimId), With<UnclaimedSite>>,
    units: Query<(
        Entity,
        &Unit,
        &Team,
        &Transform,
        &Mobile,
        Has<EngineerTask>,
        &SimId,
    )>,
) {
    if !cadences
        .engineer_dispatch
        .is_due(time.delta_secs(), ENGINEER_INTERVAL_SECS)
    {
        return;
    }
    for ai in &commanders.0 {
        let home = footprint_center(ai.base, BuildingKind::CommandCenter.spec().footprint);
        let nearest = |candidates: Vec<(Entity, Vec3)>| {
            candidates
                .into_iter()
                .min_by(|(_, a), (_, b)| a.distance(home).total_cmp(&b.distance(home)))
                .map(|(entity, _)| entity)
        };
        let explored_site = nearest(
            in_simulation_order(unclaimed_sites, |site| *site.2)
                .into_iter()
                .map(|(entity, building, _)| {
                    let footprint = building.kind.spec().footprint;
                    (entity, footprint_center(building.origin, footprint))
                })
                .filter(|(_, centre)| intel.vision(ai.team).is_explored(*centre))
                .collect(),
        );
        let enemy_structure = nearest(assailable_structures(&intel, &targets, ai.team).collect());
        let Some(target) = explored_site.or(enemy_structure) else {
            continue;
        };
        let own = |team: &Team| *team == ai.team;
        let engineers: Vec<(Entity, bool)> = in_simulation_order(units, |unit| *unit.6)
            .into_iter()
            .filter(|(_, unit, team, ..)| own(team) && unit.0.is_engineer())
            .map(|(entity, _, _, _, mobile, tasked, _)| (entity, tasked || mobile.is_moving()))
            .collect();
        let Some(engineer) = production.unit_of_the_age(UnitKind::Engineer) else {
            continue;
        };
        let queued = production
            .lane(ai.team, Lane::Infantry)
            .queue
            .contains(&BuildItem::Unit(engineer));
        if engineers.is_empty() && !queued {
            let owned = owned_building_kinds(&buildings, ai.team);
            let price = engineer.spec().cost;
            if economies.of(ai.team).credits >= price + COMBAT_UNIT_RESERVE {
                let _ =
                    production.enqueue(&mut economies, ai.team, BuildItem::Unit(engineer), &owned);
            }
            continue;
        }
        if explored_site.is_some() {
            if let Some((engineer, _)) = engineers.into_iter().find(|(_, busy)| !busy) {
                commands
                    .entity(engineer)
                    .insert(EngineerTask::new(target, EngineerJob::Capture));
            }
            continue;
        }
        let soldiers_in_the_field = units
            .iter()
            .filter(|(_, unit, team, transform, ..)| {
                own(team)
                    && fights(unit.0)
                    && transform.translation.distance(home) > BASE_DEFENSE_RADIUS
            })
            .count();
        if soldiers_in_the_field < ai.wave_size / 2 {
            continue;
        }
        for (engineer, _) in engineers.into_iter().filter(|(_, busy)| !busy) {
            commands
                .entity(engineer)
                .insert(EngineerTask::new(target, EngineerJob::Capture));
        }
    }
}

/// Computer opponents patch up badly damaged structures whenever they can spare the credits.
pub fn repair_damaged_structures(
    commanders: Res<AiCommanders>,
    economies: Res<Economies>,
    structures: Query<
        (Entity, &Team, &Health),
        (With<Building>, Without<Repairing>, Without<BeingSold>),
    >,
    mut orders: MessageWriter<StructureOrder>,
) {
    for (building, &team, health) in &structures {
        let commanded = commanders.0.iter().any(|ai| ai.team == team);
        let badly_damaged = health.current > 0.0 && health.fraction() < REPAIR_BELOW_HEALTH;
        let can_spare = economies.of(team).credits >= COMBAT_UNIT_RESERVE;
        if commanded && badly_damaged && can_spare {
            orders.write(StructureOrder {
                team,
                building,
                kind: StructureOrderKind::ToggleRepair,
            });
        }
    }
}

fn place_finished_structure(
    ai: &AiCommander,
    commands: &mut Commands,
    map: &mut GameMap,
    production: &mut Production,
    known_ground: &FogOfWar,
    buildings: &Query<(&Building, &Team)>,
    unit_positions: &Query<&Transform, With<Unit>>,
) -> Option<BuildingKind> {
    let kind = production.lane(ai.team, Lane::Structures).ready?;
    let site = {
        let context = placement_context(map, ai.team, known_ground, buildings, unit_positions);
        find_building_site(&context, ai.base, kind)
    };
    let origin = site?;
    construct_building(commands, map, kind, ai.team, origin, production.era());
    production.lane_mut(ai.team, Lane::Structures).ready = None;
    Some(kind)
}

/// A free spot near `base` that leaves a one-cell lane around the structure so units never get boxed in.
pub fn find_building_site(
    context: &PlacementContext,
    base: IVec2,
    kind: BuildingKind,
) -> Option<IVec2> {
    let footprint = kind.spec().footprint;
    let frame = BaseFrame::of(base);
    let home = frame.origin(base, BuildingKind::CommandCenter.spec().footprint);
    let search_center = if kind == BuildingKind::Refinery {
        towards_nearest_crystal(context.map, home, frame)
    } else {
        home
    };
    let mut candidates = cells_by_distance(search_center, SITE_SEARCH_RADIUS)
        .map(|origin| frame.origin(origin, footprint));
    candidates.find(|&origin| {
        let margin_origin = origin - IVec2::ONE;
        let keeps_lanes_open = footprint_cells(margin_origin, footprint + IVec2::splat(2))
            .all(|cell| !GameMap::in_bounds(cell) || context.map.is_passable(cell));
        keeps_lanes_open && context.can_place(kind, origin)
    })
}

/// Bases in the far half of the map lay themselves out as the mirror image of their opposite number,
/// so search-order tie-breaks favour neither corner.
#[derive(Clone, Copy)]
struct BaseFrame {
    mirrored: bool,
}

impl BaseFrame {
    fn of(base: IVec2) -> Self {
        Self {
            mirrored: in_far_half(base, BuildingKind::CommandCenter.spec().footprint),
        }
    }

    fn cell(self, cell: IVec2) -> IVec2 {
        if self.mirrored {
            opposite_cell(cell)
        } else {
            cell
        }
    }

    fn origin(self, origin: IVec2, footprint: IVec2) -> IVec2 {
        if self.mirrored {
            opposite_origin(origin, footprint)
        } else {
            origin
        }
    }
}

/// Halfway to the closest crystals, so harvesters have a short haul; `home` is in the frame's coordinates.
fn towards_nearest_crystal(map: &GameMap, home: IVec2, frame: BaseFrame) -> IVec2 {
    cells_by_distance(home, CRYSTAL_SEARCH_RADIUS)
        .find(|&cell| map.crystal_at(frame.cell(cell)) > 0)
        .map_or(home, |crystal| (home + crystal) / 2)
}

/// Queues the next structure of the build plan; returns the price it is saving up for when it cannot pay yet.
fn plan_next_structure(
    team: Team,
    personality: Personality,
    sightings: &Sightings,
    production: &mut Production,
    economies: &mut Economies,
    owned: &[BuildingKind],
) -> Option<i32> {
    if !production.lane(team, Lane::Structures).is_idle() {
        return None;
    }
    let flak_cannon = production.structure_of_the_age(BuildingKind::FlakCannon);
    let flak_cannons = owned.iter().filter(|&&k| Some(k) == flak_cannon).count();
    let under_air_threat = sightings.share(ArmorClass::Aircraft) >= AIR_THREAT_SHARE;
    let flak_wanted = if owned.contains(&BuildingKind::Refinery) {
        FLAK_CANNONS_UNDER_AIR_THREAT
    } else {
        1
    };
    let wanted_flak = flak_cannon.filter(|&flak_cannon| {
        let flak = BuildItem::Structure(flak_cannon);
        under_air_threat
            && flak_cannons < flak_wanted
            && production.allows(team, flak)
            && flak.missing_requirement(owned).is_none()
    });
    let mut planned_so_far = Vec::new();
    let next_in_plan = build_plan(personality)
        .iter()
        .filter_map(|&kind| production.structure_of_the_age(kind))
        .filter(|&kind| production.allows(team, BuildItem::Structure(kind)))
        .find(|&kind| {
            planned_so_far.push(kind);
            let wanted = planned_so_far.iter().filter(|&&k| k == kind).count();
            owned.iter().filter(|&&k| k == kind).count() < wanted
        });
    let mut next = match wanted_flak {
        Some(flak_cannon) => flak_cannon,
        None => next_in_plan?,
    };

    let economy = economies.of(team);
    let spare_power = economy.power_supply - economy.power_demand;
    if next.spec().power < 0 && spare_power + next.spec().power < 0 {
        next = BuildingKind::PowerPlant;
    }
    let item = BuildItem::Structure(next);
    production
        .enqueue(economies, team, item, owned)
        .err()
        .map(|_| item.cost())
}

/// Weighted wish lists, reweighted by what counters the enemies seen lately; anything the mission
/// forbids is skipped.
const VEHICLE_MIX: [(UnitKind, f32); 13] = [
    (UnitKind::Tank, 5.0),
    (UnitKind::Bulwark, 4.0),
    (UnitKind::Artillery, 3.0),
    (UnitKind::Scout, 3.0),
    (UnitKind::Gunship, 3.0),
    (UnitKind::FlakTrack, 1.0),
    (UnitKind::MissileTruck, 4.0),
    (UnitKind::RepairTruck, 1.0),
    (UnitKind::StealthTank, 3.0),
    (UnitKind::RaiderBike, 3.0),
    (UnitKind::Bomber, 2.0),
    (UnitKind::Fighter, 1.5),
    (UnitKind::TroopCarrier, 2.0),
];
const INFANTRY_MIX: [(UnitKind, f32); 6] = [
    (UnitKind::Rifleman, 6.0),
    (UnitKind::Rocketeer, 3.0),
    (UnitKind::Grenadier, 2.0),
    (UnitKind::Medic, 1.0),
    (UnitKind::Sniper, 1.0),
    (UnitKind::FlameTrooper, 2.0),
];
const AIR_THREAT_SHARE: f32 = 0.25;
const FLAK_CANNONS_UNDER_AIR_THREAT: usize = 2;

/// A unit that can only shoot aircraft is wasted until the enemy has shown some.
fn hunts_only_aircraft(kind: UnitKind) -> bool {
    kind.spec().weapon.is_some_and(|weapon| {
        weapon.can_hit(ArmorClass::Aircraft)
            && [
                ArmorClass::Infantry,
                ArmorClass::Vehicle,
                ArmorClass::Structure,
            ]
            .iter()
            .all(|&armor| !weapon.can_hit(armor))
    })
}

fn pick_weighted(
    rng: &mut SimulationRng,
    mix: &[(UnitKind, f32)],
    sightings: &Sightings,
    allowed: impl Fn(UnitKind) -> bool,
) -> Option<UnitKind> {
    let candidates: Vec<(UnitKind, f32)> = mix
        .iter()
        .filter(|&&(kind, _)| allowed(kind))
        .map(|&(kind, weight)| (kind, weight * counter_weight(kind, sightings)))
        .collect();
    let total: f32 = candidates.iter().map(|(_, weight)| weight).sum();
    if total <= 0.0 {
        return None;
    }
    let mut roll = rng.random_range(0.0..total);
    candidates
        .iter()
        .find_map(|&(kind, weight)| {
            if roll < weight {
                Some(kind)
            } else {
                roll -= weight;
                None
            }
        })
        .or(candidates.last().map(|&(kind, _)| kind))
}

fn train_units(
    rng: &mut SimulationRng,
    ai: &mut AiCommander,
    production: &mut Production,
    economies: &mut Economies,
    owned: &[BuildingKind],
    harvesters: usize,
    saving_for: Option<i32>,
    army_full: bool,
) {
    let (team, sightings, personality) = (ai.team, &ai.sightings, ai.personality);
    let refineries = owned
        .iter()
        .filter(|&&k| k == BuildingKind::Refinery)
        .count();
    let vehicles_idle = production.lane(team, Lane::Vehicles).queue.is_empty();
    let credits = economies.of(team).credits;
    let harvester = production.unit_of_the_age(UnitKind::Harvester);
    let stranded =
        harvester.is_some_and(|harvester| harvesters == 0 && credits < harvester.spec().cost);
    let reserve = if stranded {
        0
    } else {
        saving_for.unwrap_or(COMBAT_UNIT_RESERVE)
    };
    let affordable = |economies: &Economies, kind: UnitKind| {
        economies.of(team).credits >= kind.spec().cost + reserve
    };
    let permitted: Vec<UnitKind> = UnitKind::ALL
        .into_iter()
        .filter(|&kind| production.allows(team, BuildItem::Unit(kind)))
        .filter(|&kind| BuildItem::Unit(kind).missing_requirement(owned).is_none())
        .filter(|&kind| !hunts_only_aircraft(kind) || sightings.share(ArmorClass::Aircraft) > 0.0)
        .collect();
    let allowed = |kind: UnitKind| permitted.contains(&kind);

    if vehicles_idle {
        let wants_harvester = refineries > 0 && harvesters < refineries * HARVESTERS_PER_REFINERY;
        if let Some(harvester) = harvester.filter(|_| wants_harvester) {
            let _ = production.enqueue(economies, team, BuildItem::Unit(harvester), owned);
        } else if !army_full {
            let planned = ai.planned_vehicle.take().filter(|&kind| allowed(kind));
            if let Some(kind) = planned.or_else(|| {
                let mix = mix_for(personality, &VEHICLE_MIX, production);
                pick_weighted(rng, &mix, sightings, allowed)
            }) {
                if affordable(economies, kind) {
                    let _ = production.enqueue(economies, team, BuildItem::Unit(kind), owned);
                } else {
                    ai.planned_vehicle = Some(kind);
                }
            }
        }
    }
    let saved_for_vehicle = ai.planned_vehicle.map_or(0, |kind| kind.spec().cost);
    let infantry_queue = production.lane(team, Lane::Infantry).queue.len();
    if infantry_queue < 2
        && !army_full
        && let Some(kind) = pick_weighted(
            rng,
            &mix_for(personality, &INFANTRY_MIX, production),
            sightings,
            allowed,
        )
        .filter(|&kind| affordable(economies, kind))
        .filter(|&kind| {
            economies.of(team).credits >= kind.spec().cost + reserve + saved_for_vehicle
        })
    {
        let _ = production.enqueue(economies, team, BuildItem::Unit(kind), owned);
    }
}

/// Researches the next upgrade only with credits to spare beyond what the army needs.
fn pursue_research(
    team: Team,
    production: &mut Production,
    economies: &mut Economies,
    owned: &[BuildingKind],
) {
    if !production.lane(team, Lane::Research).queue.is_empty() {
        return;
    }
    let Some(upgrade) = Upgrade::ALL
        .into_iter()
        .filter(|&upgrade| !production.has_researched(team, upgrade))
        .map(BuildItem::Research)
        .find(|&item| production.allows(team, item) && item.missing_requirement(owned).is_none())
    else {
        return;
    };
    let spare = economies.of(team).credits - RESEARCH_RESERVE;
    if spare >= upgrade.cost() {
        let _ = production.enqueue(economies, team, upgrade, owned);
    }
}

/// What one commander knows when it plans: only enemies its side can see, and structures it has spotted.
struct Knowledge<'a> {
    targets: &'a Targets,
    intel: &'a Intel,
    /// The starting sites a world gave out, where enemies may stand beside the level's own bases.
    claimed_sites: &'a [IVec2],
}

fn claimed_sites<'a>(sites: &'a Option<Res<StartingSites>>) -> &'a [IVec2] {
    sites.as_deref().map_or(&[], |sites| &sites.claimed)
}

fn direct_army(
    ai: &mut AiCommander,
    knowledge: &Knowledge,
    map: &GameMap,
    era: Era,
    buildings: &Query<(&Building, &Team)>,
    army: &mut Query<ArmyUnit>,
    commands: &mut Commands,
) {
    let team = ai.team;
    let home = footprint_center(ai.base, BuildingKind::CommandCenter.spec().footprint);
    let base_positions: Vec<Vec3> = buildings
        .iter()
        .filter(|(_, owner)| **owner == team)
        .map(|(building, _)| footprint_center(building.origin, building.kind.spec().footprint))
        .collect();
    let near_base = |position: Vec3| {
        base_positions
            .iter()
            .any(|base| base.distance(position) < BASE_DEFENSE_RADIUS)
    };
    let visible_enemies: Vec<&TargetInfo> = knowledge
        .targets
        .iter()
        .filter(|t| knowledge.targets.hostile(t.team, team) && t.seen_by(team))
        .collect();
    let intruder = visible_enemies
        .iter()
        .find(|t| near_base(t.position))
        .map(|t| t.position);
    let harvesters: Vec<Entity> = army
        .iter()
        .filter(|(_, unit, ..)| unit.0.is_harvester())
        .map(|(entity, ..)| entity)
        .collect();
    let prey = visible_enemies
        .iter()
        .filter(|t| harvesters.contains(&t.entity))
        .min_by(|a, b| {
            a.position
                .distance(home)
                .total_cmp(&b.position.distance(home))
        })
        .map(|t| t.position);
    let known_objective = known_assault_objective(team, home, &visible_enemies, knowledge);
    let search_site = || {
        knowledge
            .intel
            .base_site_to_search(team, home, knowledge.claimed_sites)
    };
    let assault_objective = known_objective.or_else(search_site);

    if visible_enemies.iter().any(|t| !t.is_building) {
        ai.secs_since_enemy_army_seen = 0.0;
    } else {
        ai.secs_since_enemy_army_seen += ai.difficulty.think_interval_secs();
    }
    ai.secs_in_command += ai.difficulty.think_interval_secs();
    ai.secs_since_last_wave += ai.difficulty.think_interval_secs();
    let past_the_quiet_opening = ai.secs_in_command >= ai.difficulty.first_attack_after_secs();
    let may_attack =
        past_the_quiet_opening && ai.secs_since_last_wave >= ai.difficulty.secs_between_waves();
    let scout_alive = ai.scout.is_some_and(|scout| army.contains(scout));
    let needs_scout = known_objective.is_none() && !scout_alive;

    let mut stations: Vec<&Building> = buildings
        .iter()
        .filter(|(_, owner)| **owner == team)
        .map(|(building, _)| building)
        .collect();
    stations.sort_by_key(|building| (building.origin.y, building.origin.x));
    let mut waiting_at_home = Vec::new();
    let mut seats = CarrierSeats::default();
    for (
        entity,
        unit,
        &owner,
        transform,
        health,
        mobile,
        attack,
        orders,
        _,
        passengers,
        boarding,
        embarked,
    ) in in_simulation_order(army.iter_mut(), |member| *member.8)
    {
        if owner != team {
            continue;
        }
        if let Some(passengers) = passengers {
            seats.note_carrier(entity, passengers);
        }
        if let Some(boarding) = boarding {
            seats.note_boarding(boarding.carrier());
        }
        if embarked || boarding.is_some() {
            continue;
        }
        let is_soldier = fights(unit.0);
        let Some(mut orders) = orders.filter(|_| is_soldier) else {
            continue;
        };
        let position = transform.translation;
        let station = nearest_station(&stations, unit.0, position);
        if busy_with_repairs(&mut orders, station, health.current / health.max) {
            continue;
        }
        let idle = !mobile.is_moving()
            && attack.is_none_or(|a| a.target.is_none())
            && orders.current.is_none();
        if !idle {
            continue;
        }
        let at_home = near_base(position);
        let objective = if at_home {
            intruder
        } else {
            intruder.or(assault_objective.filter(|_| past_the_quiet_opening))
        };
        match objective {
            Some(objective) => send(orders, objective),
            None if at_home => waiting_at_home.push((entity, unit.0, orders)),
            None => send(orders, home),
        }
    }

    if needs_scout && let Some(site) = search_site() {
        send_out_a_scout(ai, &mut waiting_at_home, site);
    }
    if let Some(prey) = prey.filter(|_| may_attack) {
        raid(&mut waiting_at_home, prey);
    }
    seats.fill_from(commands, &mut waiting_at_home);
    if let Some(objective) = assault_objective.filter(|_| may_attack) {
        launch_a_wave_when_ready(ai, waiting_at_home, map, era, home, objective);
    }
}

/// The seats of a commander's carriers, and the soldiers on their way to them.
#[derive(Default)]
struct CarrierSeats {
    free: BTreeMap<Entity, usize>,
    boarding: BTreeMap<Entity, usize>,
}

impl CarrierSeats {
    fn note_carrier(&mut self, carrier: Entity, passengers: &Passengers) {
        self.free
            .insert(carrier, CARRIER_CAPACITY - passengers.0.len());
    }

    fn note_boarding(&mut self, carrier: Entity) {
        *self.boarding.entry(carrier).or_default() += 1;
    }

    /// Infantry waiting at home climbs into the carriers waiting there, and a carrier stays home while anyone
    /// is still on the way to it, so it sets off full or with all the infantry there was.
    fn fill_from(&self, commands: &mut Commands, waiting_at_home: &mut Vec<WaitingUnit>) {
        let carriers: Vec<Entity> = waiting_at_home
            .iter()
            .filter(|(_, kind, _)| kind.carries_troops())
            .map(|(entity, ..)| *entity)
            .collect();
        for carrier in carriers {
            let on_the_way = self.boarding.get(&carrier).copied().unwrap_or(0);
            let mut free = self
                .free
                .get(&carrier)
                .copied()
                .unwrap_or(0)
                .saturating_sub(on_the_way);
            let mut called = 0;
            while free > 0 {
                let Some(index) = waiting_at_home
                    .iter()
                    .position(|(_, kind, _)| kind.spec().armor == ArmorClass::Infantry)
                else {
                    break;
                };
                let (soldier, ..) = waiting_at_home.swap_remove(index);
                commands.entity(soldier).insert(BoardingTask::new(carrier));
                free -= 1;
                called += 1;
            }
            if on_the_way + called > 0 {
                waiting_at_home.retain(|(entity, ..)| *entity != carrier);
            }
        }
    }
}

/// How close an enemy brings a computer's carrier to let its soldiers out.
const UNLOAD_NEAR_ENEMY: f32 = 14.0;

/// A computer's carrier lets its soldiers out when it meets the enemy, or when it stops away from home.
pub fn unload_carriers_at_the_front(
    mut commands: Commands,
    commanders: Res<AiCommanders>,
    targets: Res<Targets>,
    carriers: Query<
        (
            Entity,
            &Team,
            &Transform,
            &Passengers,
            &Mobile,
            Option<&Orders>,
            &SimId,
        ),
        Without<Unloading>,
    >,
) {
    for (carrier, &team, transform, passengers, mobile, orders, _) in
        in_simulation_order(carriers.iter(), |carrier| *carrier.6)
    {
        let Some(ai) = commanders.0.iter().find(|ai| ai.team == team) else {
            continue;
        };
        if passengers.0.is_empty() {
            continue;
        }
        let position = transform.translation;
        let home = footprint_center(ai.base, BuildingKind::CommandCenter.spec().footprint);
        if position.distance(home) < BASE_DEFENSE_RADIUS {
            continue;
        }
        let enemy_near = targets.iter().any(|target| {
            targets.hostile(target.team, team)
                && target.seen_by(team)
                && target.position.distance(position) < UNLOAD_NEAR_ENEMY
        });
        let arrived = !mobile.is_moving() && orders.is_none_or(|orders| orders.current.is_none());
        if enemy_near || arrived {
            commands.entity(carrier).insert(Unloading);
        }
    }
}

type WaitingUnit<'a> = (Entity, UnitKind, Mut<'a, Orders>);

/// A badly hurt soldier falls back to the nearest station that services it and stays until mended; true
/// while it is busy doing so.
fn busy_with_repairs(
    orders: &mut Mut<Orders>,
    station: Option<(IVec2, bool)>,
    health_share: f32,
) -> bool {
    let Some((spot, in_reach)) = station else {
        return false;
    };
    let retreating = orders.current == Some(Order::Move(spot));
    if health_share < RETREAT_BELOW_HEALTH && !in_reach && !retreating {
        orders.replace_with(Order::Move(spot));
        return true;
    }
    in_reach && health_share < BACK_TO_THE_FRONT_HEALTH
}

/// A scout if one waits at home, otherwise anyone, goes to look at `site`.
fn send_out_a_scout(ai: &mut AiCommander, waiting_at_home: &mut Vec<WaitingUnit>, site: Vec3) {
    let pick = waiting_at_home
        .iter()
        .position(|(_, kind, _)| kind.line() == UnitLine::Fast)
        .or((!waiting_at_home.is_empty()).then_some(0));
    if let Some(index) = pick {
        let (scout, _, mut orders) = waiting_at_home.swap_remove(index);
        orders.replace_with(Order::Move(world_to_cell(site)));
        ai.scout = Some(scout);
    }
}

/// Once enough soldiers wait at home, or the enemy army has gone quiet, they attack together; a big wave
/// sends every other unit round the flank.
fn launch_a_wave_when_ready(
    ai: &mut AiCommander,
    waiting_at_home: Vec<WaitingUnit>,
    map: &GameMap,
    era: Era,
    home: Vec3,
    objective: Vec3,
) {
    let wave_ready = waiting_at_home.len() >= ai.wave_size;
    let enemy_army_gone_quiet =
        ai.secs_since_enemy_army_seen > QUIET_FRONT_SECS * patience(ai.personality);
    let finish_them_off = enemy_army_gone_quiet && !waiting_at_home.is_empty();
    if !wave_ready && !finish_them_off {
        return;
    }
    let mut waiting_at_home = waiting_at_home;
    if ai.difficulty.army_at_home_limit(ai.wave_size).is_some() {
        waiting_at_home.truncate(ai.wave_size);
    }
    ai.secs_since_last_wave = 0.0;
    let melee = waiting_at_home
        .iter()
        .filter(|(_, kind, _)| fights_hand_to_hand(*kind))
        .count();
    // Measured: split ancient waves lost Hard against Normal 7:14; whole ones won 14:6 (docs/eras.md).
    let splits = waiting_at_home.len() >= SPLIT_WAVES_FROM && melee * 2 < waiting_at_home.len();
    let flank = splits
        .then(|| flank_waypoint(map, home, objective))
        .flatten();
    for (index, (_, _, mut orders)) in waiting_at_home.into_iter().enumerate() {
        match flank.filter(|_| index % 2 == 1) {
            Some(waypoint) => {
                orders.replace_with(Order::Move(waypoint));
                orders.queue(Order::AttackMove(world_to_cell(objective)));
            }
            None => send(orders, objective),
        }
    }
    let growth = ai.difficulty.wave_growth(era) + wave_growth_bonus(ai.personality);
    ai.wave_size = (ai.wave_size + growth).min(MAX_WAVE_SIZE);
}

fn fights_hand_to_hand(kind: UnitKind) -> bool {
    kind.spec()
        .weapon
        .is_some_and(|weapon| weapon.style == ProjectileStyle::Strike)
}

/// Fast units waiting at home dash off to hunt an enemy harvester instead of waiting for the wave.
fn raid(waiting_at_home: &mut Vec<WaitingUnit>, prey: Vec3) {
    for _ in 0..RAID_SIZE {
        let Some(index) = waiting_at_home
            .iter()
            .position(|(_, kind, _)| RAIDERS.contains(&kind.line()))
        else {
            return;
        };
        let (_, _, orders) = waiting_at_home.swap_remove(index);
        send(orders, prey);
    }
}

/// A point beside the straight road to the objective, so half of a big wave arrives from the side.
fn flank_waypoint(map: &GameMap, home: Vec3, objective: Vec3) -> Option<IVec2> {
    let road = (objective - home).xz();
    if road.length() < FLANK_OFFSET {
        return None;
    }
    let side = road.perp().normalize() * FLANK_OFFSET;
    let midpoint = home.xz() + road * 0.6;
    let flank = midpoint + side;
    map.nearest_passable(world_to_cell(Vec3::new(flank.x, 0.0, flank.y)))
}

/// The closest own structure that services this kind of unit: where to wait there, and whether the unit is
/// already within its reach.
fn nearest_station(
    stations: &[&Building],
    kind: UnitKind,
    position: Vec3,
) -> Option<(IVec2, bool)> {
    stations
        .iter()
        .filter_map(|building| {
            let radius = service_radius(building.kind, kind)?;
            let centre = footprint_center(building.origin, building.kind.spec().footprint);
            let distance = centre.xz().distance(position.xz());
            Some((waiting_spot(building), distance <= radius, distance))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(spot, in_reach, _)| (spot, in_reach))
}

/// The enemy structures `team` knows of that can be fought: a sheltered side's are only in the way.
fn assailable_structures<'a>(
    intel: &'a Intel,
    targets: &'a Targets,
    team: Team,
) -> impl Iterator<Item = (Entity, Vec3)> + 'a {
    intel
        .known_enemy_structure_entities(team)
        .filter(|(entity, _)| {
            targets
                .get(*entity)
                .is_none_or(|target| !targets.is_sheltered(target.team))
        })
}

/// The nearest enemy the commander knows of, preferring structures, which do not run away.
fn known_assault_objective(
    team: Team,
    home: Vec3,
    visible_enemies: &[&TargetInfo],
    knowledge: &Knowledge,
) -> Option<Vec3> {
    const UNIT_DETOUR: f32 = 30.0;
    let units = visible_enemies
        .iter()
        .filter(|t| !t.is_building)
        .map(|t| (t.position, UNIT_DETOUR));
    let structures = assailable_structures(knowledge.intel, knowledge.targets, team)
        .map(|(_, position)| (position, 0.0));
    units
        .chain(structures)
        .min_by(|(a, a_detour), (b, b_detour)| {
            (a.distance(home) + a_detour).total_cmp(&(b.distance(home) + b_detour))
        })
        .map(|(position, _)| position)
}

fn send(mut orders: Mut<Orders>, objective: Vec3) {
    orders.replace_with(Order::AttackMove(world_to_cell(objective)));
}

const MINES_PER_COMMANDER: usize = 4;
const MINING_INTERVAL_SECS: f32 = 6.0;
/// How far out along the road to the map centre a commander mines the approach to its base, in cells.
const MINEFIELD_DISTANCE: std::ops::Range<f32> = 10.0..14.0;
const MINEFIELD_SPREAD: i32 = 4;

/// An engineer on its way to bury a mine.
#[derive(Component)]
pub struct MineTrip(IVec2);

type MinerUnit<'a> = (
    Entity,
    &'a Unit,
    &'a Team,
    &'a Transform,
    &'a mut Mobile,
    Option<&'a MineTrip>,
    Has<EngineerTask>,
    &'a SimId,
);

/// With money to spare, a commander sends an idle engineer to mine the approach to its base.
pub fn mine_the_approaches(
    mut commands: Commands,
    time: Res<Time>,
    mut cadences: ResMut<crate::sim::cadence::SimulationCadences>,
    mut rng: ResMut<SimulationRng>,
    commanders: Res<AiCommanders>,
    map: Res<GameMap>,
    mut economies: ResMut<Economies>,
    mut production: ResMut<Production>,
    buildings: Query<(&Building, &Team)>,
    mines: Query<&Mine>,
    mut engineers: Query<MinerUnit>,
) {
    lay_mines_where_trips_end(&mut commands, &mut economies, &mines, &engineers);
    if !cadences
        .minefield_planning
        .is_due(time.delta_secs(), MINING_INTERVAL_SECS)
    {
        return;
    }
    let mut engineers = in_simulation_order(
        engineers
            .iter_mut()
            .filter(|engineer| engineer.1.0.is_engineer()),
        |engineer| *engineer.7,
    );
    for ai in &commanders.0 {
        let laid = mines.iter().filter(|mine| mine.team == ai.team).count();
        let rich = economies.of(ai.team).credits >= MINE_COST + RESEARCH_RESERVE;
        if laid >= MINES_PER_COMMANDER || !rich {
            continue;
        }
        let home = footprint_center(ai.base, BuildingKind::CommandCenter.spec().footprint);
        let has_engineer = engineers.iter().any(|(_, _, team, ..)| **team == ai.team);
        let idle_engineer =
            engineers
                .iter_mut()
                .find(|(_, _, team, transform, mobile, trip, tasked, _)| {
                    **team == ai.team
                        && trip.is_none()
                        && !tasked
                        && !mobile.is_moving()
                        && transform.translation.distance(home) < BASE_DEFENSE_RADIUS
                });
        let Some((entity, _, _, transform, mobile, ..)) = idle_engineer else {
            if !has_engineer {
                train_an_engineer(ai.team, &mut production, &mut economies, &buildings);
            }
            continue;
        };
        let Some(goal) = minefield_spot(&mut rng, &map, home) else {
            continue;
        };
        order_move(mobile, &map, transform.translation, goal, true);
        commands.entity(*entity).insert(MineTrip(goal));
    }
}

fn lay_mines_where_trips_end(
    commands: &mut Commands,
    economies: &mut Economies,
    mines: &Query<&Mine>,
    engineers: &Query<MinerUnit>,
) {
    let mut mined: Vec<IVec2> = mines.iter().map(|mine| mine.cell).collect();
    let on_trips = in_simulation_order(
        engineers.iter().filter(|engineer| engineer.5.is_some()),
        |engineer| *engineer.7,
    );
    for (entity, _, &team, transform, mobile, trip, ..) in on_trips {
        let Some(&MineTrip(goal)) = trip else {
            continue;
        };
        let here = world_to_cell(transform.translation);
        if here != goal && mobile.is_moving() {
            continue;
        }
        let credits = &mut economies.of_mut(team).credits;
        if lay_mine(commands, credits, team, here, |cell| mined.contains(&cell)) {
            mined.push(here);
        }
        commands.entity(entity).remove::<MineTrip>();
    }
}

fn train_an_engineer(
    team: Team,
    production: &mut Production,
    economies: &mut Economies,
    buildings: &Query<(&Building, &Team)>,
) {
    let Some(engineer) = production.unit_of_the_age(UnitKind::Engineer) else {
        return;
    };
    let engineer = BuildItem::Unit(engineer);
    let queued = production
        .lane(team, Lane::Infantry)
        .queue
        .contains(&engineer);
    if !queued {
        let owned = owned_building_kinds(buildings, team);
        let _ = production.enqueue(economies, team, engineer, &owned);
    }
}

/// A random cell along the road from `home` toward the map centre, where a minefield slows an attack.
fn minefield_spot(rng: &mut SimulationRng, map: &GameMap, home: Vec3) -> Option<IVec2> {
    let toward_middle = (mirror_centre().xz() - home.xz()).normalize_or_zero();
    let distance = rng.random_range(MINEFIELD_DISTANCE) * CELL_SIZE;
    let spot = home.xz() + toward_middle * distance;
    let sideways = IVec2::new(
        rng.random_range(-MINEFIELD_SPREAD..=MINEFIELD_SPREAD),
        rng.random_range(-MINEFIELD_SPREAD..=MINEFIELD_SPREAD),
    );
    map.nearest_passable(world_to_cell(Vec3::new(spot.x, 0.0, spot.y)) + sideways)
}

const HARVESTER_GUARDS: usize = 4;
const HARVESTER_RESCUE_COOLDOWN_SECS: f32 = 8.0;

type GuardUnit<'a> = (
    &'a Unit,
    &'a Team,
    &'a Transform,
    &'a Mobile,
    Option<&'a AttackTarget>,
    &'a mut Orders,
    &'a SimId,
);

/// When an enemy shoots at one of its harvesters, a commander sends soldiers idling at home to drive it off.
pub fn defend_harvesters(
    time: Res<Time>,
    mut cadences: ResMut<crate::sim::cadence::SimulationCadences>,
    commanders: Res<AiCommanders>,
    mut hits: MessageReader<DamageDealt>,
    harvesters: Query<&Transform, With<Harvester>>,
    mut army: Query<GuardUnit>,
) {
    let cooldowns = &mut cadences.harvester_rescue_cooldown_secs;
    for cooldown in cooldowns.iter_mut() {
        *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    }
    let mut attacked: Vec<(Team, Vec3)> = Vec::new();
    for hit in hits.read() {
        let is_ai = commanders.0.iter().any(|ai| ai.team == hit.team);
        if let (true, Ok(transform)) = (is_ai, harvesters.get(hit.victim))
            && !attacked.iter().any(|(team, _)| *team == hit.team)
        {
            attacked.push((hit.team, transform.translation));
        }
    }
    for (team, spot) in attacked {
        if *cooldowns.of(team) > 0.0 {
            continue;
        }
        *cooldowns.of_mut(team) = HARVESTER_RESCUE_COOLDOWN_SECS;
        let Some(ai) = commanders.0.iter().find(|ai| ai.team == team) else {
            continue;
        };
        let home = footprint_center(ai.base, BuildingKind::CommandCenter.spec().footprint);
        let mut guards: Vec<_> = army
            .iter_mut()
            .filter(|(unit, owner, transform, mobile, attack, orders, _)| {
                **owner == team
                    && fights(unit.0)
                    && !unit.0.is_engineer()
                    && !mobile.is_moving()
                    && attack.is_none_or(|attack| attack.target.is_none())
                    && orders.current.is_none()
                    && transform.translation.distance(home) < BASE_DEFENSE_RADIUS
            })
            .collect();
        guards.sort_by(|a, b| {
            a.2.translation
                .distance(spot)
                .total_cmp(&b.2.translation.distance(spot))
                .then(a.6.cmp(b.6))
        });
        for (.., orders, _) in guards.into_iter().take(HARVESTER_GUARDS) {
            send(orders, spot);
        }
    }
}

/// Enemies within this distance of a spot count towards how many one barrage would catch there.
const BARRAGE_CATCH_RADIUS: f32 = 7.0;
/// A barrage on fewer visible enemies than this goes to a known structure instead.
const BARRAGE_WORTHY_CROWD: usize = 3;

/// Commanders fly recon over a base site nobody has found yet and drop barrages on the thickest crowd of
/// enemies they can see, or else on the nearest enemy structure they know.
pub fn call_support_powers(
    commanders: Res<AiCommanders>,
    targets: Res<Targets>,
    intel: Res<Intel>,
    mut support: ResMut<SupportPowers>,
    buildings: Query<(&Building, &Team)>,
    starting_sites: Option<Res<StartingSites>>,
) {
    for ai in &commanders.0 {
        let team = ai.team;
        let owned = crate::sim::support_powers::owned_kinds(&buildings, team);
        let home = footprint_center(ai.base, BuildingKind::CommandCenter.spec().footprint);
        let nothing_known = assailable_structures(&intel, &targets, team)
            .next()
            .is_none();
        if support.is_charged(team, SupportPower::ReconSweep)
            && nothing_known
            && let Some(site) =
                intel.base_site_to_search(team, home, claimed_sites(&starting_sites))
        {
            support.call(team, SupportPower::ReconSweep, world_to_cell(site), &owned);
        }
        if !support.is_charged(team, SupportPower::Barrage) {
            continue;
        }
        let visible: Vec<Vec3> = targets
            .iter()
            .filter(|t| !t.is_building && targets.hostile(t.team, team) && t.seen_by(team))
            .map(|t| t.position)
            .collect();
        let crowd = |spot: &Vec3| {
            visible
                .iter()
                .filter(|other| other.distance(*spot) <= BARRAGE_CATCH_RADIUS)
                .count()
        };
        let thickest = visible
            .iter()
            .copied()
            .max_by_key(crowd)
            .filter(|spot| crowd(spot) >= BARRAGE_WORTHY_CROWD);
        let nearest_structure = assailable_structures(&intel, &targets, team)
            .map(|(_, position)| position)
            .min_by(|a, b| a.distance(home).total_cmp(&b.distance(home)));
        if let Some(spot) = thickest.or(nearest_structure) {
            support.call(team, SupportPower::Barrage, world_to_cell(spot), &owned);
        }
    }
}
