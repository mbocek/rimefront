use bevy::prelude::*;

use super::{BuildingKind, BuildingSpec, ProjectileStyle, ShotLook, WeaponSpec};
use crate::sim::cues::Sound;
use crate::sim::eras::{DefenceLine, Era, Eras};

/// Bursting shells that only reach aircraft: the pit cannot depress its guns at the ground.
const FLAK_GUNS: WeaponSpec = WeaponSpec {
    range: 15.0,
    damage: 24.0,
    reload_secs: 0.5,
    projectile_speed: 70.0,
    splash_radius: 1.2,
    style: ProjectileStyle::Bullet,
    look: ShotLook::Tracer,
    versus_infantry: 0.0,
    versus_vehicle: 0.0,
    versus_structure: 0.0,
    versus_aircraft: 2.0,
    report: Sound::FlakShot,
};

pub(super) const COMMAND_CENTER: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Antiquity),
    line: None,
    name: "Command Center",
    role: "Heart of the base. Lose every structure and the war is lost.",
    model_id: "command_center",
    footprint: IVec2::new(3, 3),
    cost: 0,
    build_secs: 0.0,
    max_health: 1600.0,
    power: 20,
    prerequisites: &[],
    weapon: None,
    sight: 18.0,
    faction: None,
};

pub(super) const POWER_PLANT: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Antiquity),
    line: None,
    name: "Power Plant",
    role: "Generates 100 power. Low power halves production speed.",
    model_id: "power_plant",
    footprint: IVec2::new(2, 2),
    cost: 300,
    build_secs: 9.0,
    max_health: 500.0,
    power: 100,
    prerequisites: &[BuildingKind::CommandCenter],
    weapon: None,
    sight: 10.0,
    faction: None,
};

pub(super) const REFINERY: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Antiquity),
    line: None,
    name: "Refinery",
    role: "Turns crystals into credits. Comes with a free harvester.",
    model_id: "refinery",
    footprint: IVec2::new(3, 3),
    cost: 1500,
    build_secs: 18.0,
    max_health: 900.0,
    power: -40,
    prerequisites: &[BuildingKind::PowerPlant],
    weapon: None,
    sight: 12.0,
    faction: None,
};

pub(super) const BARRACKS: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Antiquity),
    line: None,
    name: "Barracks",
    role: "Trains infantry.",
    model_id: "barracks",
    footprint: IVec2::new(2, 2),
    cost: 400,
    build_secs: 11.0,
    max_health: 600.0,
    power: -20,
    prerequisites: &[BuildingKind::PowerPlant],
    weapon: None,
    sight: 10.0,
    faction: None,
};

pub(super) const FACTORY: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Antiquity),
    line: None,
    name: "War Factory",
    role: "Builds vehicles, including harvesters.",
    model_id: "factory",
    footprint: IVec2::new(3, 3),
    cost: 1800,
    build_secs: 22.0,
    max_health: 1000.0,
    power: -50,
    prerequisites: &[BuildingKind::Refinery],
    weapon: None,
    sight: 12.0,
    faction: None,
};

pub(super) const WALL: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Industrial),
    line: Some(DefenceLine::Wall),
    name: "Wall",
    role: "Concrete barrier. Drag to lay a line; each segment is paid as it is placed.",
    model_id: "wall",
    footprint: IVec2::new(1, 1),
    cost: 50,
    build_secs: 0.0,
    max_health: 600.0,
    power: 0,
    prerequisites: &[BuildingKind::Barracks],
    weapon: None,
    sight: 4.0,
    faction: None,
};

pub(super) const HELIPAD: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Industrial),
    line: None,
    name: "Helipad",
    role: "Builds gunships and repairs aircraft hovering over the pad.",
    model_id: "helipad",
    footprint: IVec2::new(2, 2),
    cost: 1000,
    build_secs: 14.0,
    max_health: 700.0,
    power: -30,
    prerequisites: &[BuildingKind::Factory],
    weapon: None,
    sight: 12.0,
    faction: None,
};

pub(super) const FLAK_CANNON: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Industrial),
    line: Some(DefenceLine::AntiAir),
    name: "Flak Cannon",
    role: "Anti-aircraft gun pit. Cannot shoot at ground targets.",
    model_id: "flak_cannon",
    footprint: IVec2::new(1, 1),
    cost: 700,
    build_secs: 10.0,
    max_health: 450.0,
    power: -25,
    prerequisites: &[BuildingKind::Barracks],
    weapon: Some(FLAK_GUNS),
    sight: 18.0,
    faction: None,
};

pub(super) const TECH_CENTER: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Antiquity),
    line: None,
    name: "Tech Center",
    role: "Research labs. Unlocks heavy units: Bulwark or Missile Truck, Howitzer and Gunship.",
    model_id: "tech_center",
    footprint: IVec2::new(2, 2),
    cost: 1500,
    build_secs: 20.0,
    max_health: 800.0,
    power: -60,
    prerequisites: &[BuildingKind::Factory],
    weapon: None,
    sight: 12.0,
    faction: None,
};

pub(super) const REPAIR_BAY: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Antiquity),
    line: None,
    name: "Repair Bay",
    role: "Repairs vehicles that wait next to it.",
    model_id: "repair_bay",
    footprint: IVec2::new(2, 2),
    cost: 800,
    build_secs: 12.0,
    max_health: 700.0,
    power: -20,
    prerequisites: &[BuildingKind::Factory],
    weapon: None,
    sight: 10.0,
    faction: None,
};

/// `cost` of a neutral site is what destroying it is worth to a veteran; nobody pays it.
pub(super) const SUPPLY_DEPOT: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Antiquity),
    line: None,
    name: "Supply Depot",
    role: "Neutral. Once an engineer captures it, it sends its owner credits every few seconds.",
    model_id: "supply_depot",
    footprint: IVec2::new(2, 2),
    cost: 1000,
    build_secs: 0.0,
    max_health: 900.0,
    power: 0,
    prerequisites: &[],
    weapon: None,
    sight: 8.0,
    faction: None,
};

pub(super) const OBSERVATION_POST: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Antiquity),
    line: None,
    name: "Observation Post",
    role: "Neutral. Once an engineer captures it, its tower watches far across the battlefield.",
    model_id: "observation_post",
    footprint: IVec2::new(3, 3),
    cost: 1000,
    build_secs: 0.0,
    max_health: 800.0,
    power: 0,
    prerequisites: &[],
    weapon: None,
    sight: 32.0,
    faction: None,
};

pub(super) const FIELD_HOSPITAL: BuildingSpec = BuildingSpec {
    era: Eras::Since(Era::Antiquity),
    line: None,
    name: "Field Hospital",
    role: "Neutral. Once an engineer captures it, it heals its owner's infantry nearby.",
    model_id: "field_hospital",
    footprint: IVec2::new(2, 2),
    cost: 1000,
    build_secs: 0.0,
    max_health: 800.0,
    power: 0,
    prerequisites: &[],
    weapon: None,
    sight: 10.0,
    faction: None,
};
