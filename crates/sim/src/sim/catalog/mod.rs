use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::sim::eras::{DefenceLine, Era, Eras, UnitLine};

mod antiquity;
mod future;
mod gunpowder;
mod industrial;
mod modern;
mod structures;
mod teams;
mod weapons;

use antiquity::{
    ARCHER, BUILDER, CATAPULT, CHARIOT, HEALER, HORSEMAN, ORE_CART, PALISADE, SCORPION_CREW,
    SPEARMAN, WAGON, WAR_ELEPHANT, WATCHTOWER,
};
use future::{
    EXO_TROOPER, FABRICATOR, HARVEST_DRONE, HOVER_BIKE, HOVER_CARRIER, HOVER_TANK, INTERCEPTOR,
    JUGGERNAUT, LANCER, LASER_TURRET, MEDTECH, PHANTOM, PROJECT, RAIL_CANNON, SENTINEL,
    STRIKE_DRONE,
};
use gunpowder::{
    BOMBARDIER, CANNON_TOWER, CUIRASSIER, DRAGOON, FIELD_GUN, JAEGER, MUSKETEER, ORE_WAGON, SAPPER,
    SURGEON, WAR_WAGON,
};
use industrial::{
    AIRSHIP, ARMOURED_CAR, BIPLANE, BIPLANE_BOMBER, FUSILIER, IRONCLAD, LANDSHIP, LORRY,
    MORTAR_TEAM, ORDERLY, PILLBOX, PIONEER, SIEGE_GUN, STEAM_HARVESTER,
};
use modern::{
    ARTILLERY, BOMBER, BULWARK, ENGINEER, FIGHTER, FLAK_TRACK, FLAME_TROOPER, GRENADIER,
    GUN_TURRET, GUNSHIP, HARVESTER, MEDIC, MISSILE_TRUCK, RAIDER_BIKE, REPAIR_TRUCK, RIFLEMAN,
    ROCKET_BUNKER, ROCKETEER, SCOUT, SNIPER, STEALTH_TANK, TANK, TROOP_CARRIER,
};
use structures::{
    BARRACKS, COMMAND_CENTER, FACTORY, FIELD_HOSPITAL, FLAK_CANNON, HELIPAD, OBSERVATION_POST,
    POWER_PLANT, REFINERY, REPAIR_BAY, SUPPLY_DEPOT, TECH_CENTER, WALL,
};
pub use teams::{Alliance, Diplomacy, Faction, SIDE_PALETTE, SideColor, Team};
pub use weapons::{ArmorClass, ProjectileStyle, ShotLook, WeaponSpec};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum UnitKind {
    Rifleman,
    Rocketeer,
    Medic,
    Engineer,
    Scout,
    Tank,
    Bulwark,
    Artillery,
    Harvester,
    Gunship,
    FlakTrack,
    Sniper,
    FlameTrooper,
    MissileTruck,
    Grenadier,
    RepairTruck,
    StealthTank,
    RaiderBike,
    Bomber,
    Fighter,
    TroopCarrier,
    Spearman,
    Archer,
    Healer,
    Builder,
    Horseman,
    Chariot,
    Catapult,
    Wagon,
    OreCart,
    Musketeer,
    Bombardier,
    Surgeon,
    Sapper,
    Dragoon,
    Cuirassier,
    FieldGun,
    OreWagon,
    Fusilier,
    MortarTeam,
    Orderly,
    Pioneer,
    ArmouredCar,
    Landship,
    SiegeGun,
    Lorry,
    SteamHarvester,
    Biplane,
    BiplaneBomber,
    ExoTrooper,
    Lancer,
    Medtech,
    Fabricator,
    HoverBike,
    HoverTank,
    RailCannon,
    HoverCarrier,
    HarvestDrone,
    Interceptor,
    WarElephant,
    ScorpionCrew,
    WarWagon,
    Jaeger,
    Ironclad,
    Airship,
    Juggernaut,
    StrikeDrone,
    Phantom,
    Sentinel,
}

pub struct UnitSpec {
    pub era: Era,
    pub line: UnitLine,
    pub name: &'static str,
    pub role: &'static str,
    pub model_id: &'static str,
    pub cost: i32,
    pub build_secs: f32,
    pub max_health: f32,
    pub speed: f32,
    pub turn_rate: f32,
    pub radius: f32,
    pub armor: ArmorClass,
    pub weapon: Option<WeaponSpec>,
    pub has_turret: bool,
    pub producer: BuildingKind,
    /// A structure needed besides the producer before the unit can be ordered.
    pub requires: Option<BuildingKind>,
    /// None when both factions can order it.
    pub faction: Option<Faction>,
    /// Health restored per second to wounded friendly units of its own armour class nearby (medics treat
    /// infantry, repair trucks vehicles); zero for everyone else.
    pub heal_per_sec: f32,
    /// Radius in meters this unit reveals through the fog of war.
    pub sight: f32,
}

impl UnitKind {
    pub const INFANTRY: [UnitKind; 25] = [
        UnitKind::Spearman,
        UnitKind::Archer,
        UnitKind::Healer,
        UnitKind::Builder,
        UnitKind::ScorpionCrew,
        UnitKind::Musketeer,
        UnitKind::Bombardier,
        UnitKind::Surgeon,
        UnitKind::Sapper,
        UnitKind::Jaeger,
        UnitKind::Fusilier,
        UnitKind::MortarTeam,
        UnitKind::Orderly,
        UnitKind::Pioneer,
        UnitKind::ExoTrooper,
        UnitKind::Lancer,
        UnitKind::Medtech,
        UnitKind::Fabricator,
        UnitKind::Rifleman,
        UnitKind::Rocketeer,
        UnitKind::Grenadier,
        UnitKind::Sniper,
        UnitKind::FlameTrooper,
        UnitKind::Medic,
        UnitKind::Engineer,
    ];
    pub const VEHICLES: [UnitKind; 44] = [
        UnitKind::Horseman,
        UnitKind::Chariot,
        UnitKind::Catapult,
        UnitKind::WarElephant,
        UnitKind::Wagon,
        UnitKind::OreCart,
        UnitKind::Dragoon,
        UnitKind::Cuirassier,
        UnitKind::FieldGun,
        UnitKind::WarWagon,
        UnitKind::OreWagon,
        UnitKind::ArmouredCar,
        UnitKind::Landship,
        UnitKind::SiegeGun,
        UnitKind::Ironclad,
        UnitKind::Lorry,
        UnitKind::SteamHarvester,
        UnitKind::Biplane,
        UnitKind::BiplaneBomber,
        UnitKind::Airship,
        UnitKind::HoverBike,
        UnitKind::HoverTank,
        UnitKind::RailCannon,
        UnitKind::HoverCarrier,
        UnitKind::HarvestDrone,
        UnitKind::Interceptor,
        UnitKind::Juggernaut,
        UnitKind::Phantom,
        UnitKind::Sentinel,
        UnitKind::StrikeDrone,
        UnitKind::Scout,
        UnitKind::TroopCarrier,
        UnitKind::RaiderBike,
        UnitKind::Tank,
        UnitKind::StealthTank,
        UnitKind::Bulwark,
        UnitKind::Artillery,
        UnitKind::MissileTruck,
        UnitKind::FlakTrack,
        UnitKind::Gunship,
        UnitKind::Bomber,
        UnitKind::Fighter,
        UnitKind::RepairTruck,
        UnitKind::Harvester,
    ];
    /// New kinds go at the end: replays store a unit's look as its place in this list.
    pub const ALL: [UnitKind; 69] = [
        UnitKind::Rifleman,
        UnitKind::Rocketeer,
        UnitKind::Medic,
        UnitKind::Engineer,
        UnitKind::Scout,
        UnitKind::Tank,
        UnitKind::Bulwark,
        UnitKind::Artillery,
        UnitKind::Harvester,
        UnitKind::Gunship,
        UnitKind::FlakTrack,
        UnitKind::Sniper,
        UnitKind::FlameTrooper,
        UnitKind::MissileTruck,
        UnitKind::Grenadier,
        UnitKind::RepairTruck,
        UnitKind::StealthTank,
        UnitKind::RaiderBike,
        UnitKind::Bomber,
        UnitKind::Fighter,
        UnitKind::TroopCarrier,
        UnitKind::Spearman,
        UnitKind::Archer,
        UnitKind::Healer,
        UnitKind::Builder,
        UnitKind::Horseman,
        UnitKind::Chariot,
        UnitKind::Catapult,
        UnitKind::Wagon,
        UnitKind::OreCart,
        UnitKind::Musketeer,
        UnitKind::Bombardier,
        UnitKind::Surgeon,
        UnitKind::Sapper,
        UnitKind::Dragoon,
        UnitKind::Cuirassier,
        UnitKind::FieldGun,
        UnitKind::OreWagon,
        UnitKind::Fusilier,
        UnitKind::MortarTeam,
        UnitKind::Orderly,
        UnitKind::Pioneer,
        UnitKind::ArmouredCar,
        UnitKind::Landship,
        UnitKind::SiegeGun,
        UnitKind::Lorry,
        UnitKind::SteamHarvester,
        UnitKind::Biplane,
        UnitKind::BiplaneBomber,
        UnitKind::ExoTrooper,
        UnitKind::Lancer,
        UnitKind::Medtech,
        UnitKind::Fabricator,
        UnitKind::HoverBike,
        UnitKind::HoverTank,
        UnitKind::RailCannon,
        UnitKind::HoverCarrier,
        UnitKind::HarvestDrone,
        UnitKind::Interceptor,
        UnitKind::WarElephant,
        UnitKind::ScorpionCrew,
        UnitKind::WarWagon,
        UnitKind::Jaeger,
        UnitKind::Ironclad,
        UnitKind::Airship,
        UnitKind::Juggernaut,
        UnitKind::StrikeDrone,
        UnitKind::Phantom,
        UnitKind::Sentinel,
    ];

    pub fn flies(self) -> bool {
        self.spec().armor == ArmorClass::Aircraft
    }

    pub fn spec(self) -> &'static UnitSpec {
        match self {
            UnitKind::Rifleman => &RIFLEMAN,
            UnitKind::Scout => &SCOUT,
            UnitKind::Tank => &TANK,
            UnitKind::Artillery => &ARTILLERY,
            UnitKind::Harvester => &HARVESTER,
            UnitKind::Gunship => &GUNSHIP,
            UnitKind::Rocketeer => &ROCKETEER,
            UnitKind::Medic => &MEDIC,
            UnitKind::Engineer => &ENGINEER,
            UnitKind::Bulwark => &BULWARK,
            UnitKind::FlakTrack => &FLAK_TRACK,
            UnitKind::Sniper => &SNIPER,
            UnitKind::FlameTrooper => &FLAME_TROOPER,
            UnitKind::MissileTruck => &MISSILE_TRUCK,
            UnitKind::Grenadier => &GRENADIER,
            UnitKind::RepairTruck => &REPAIR_TRUCK,
            UnitKind::StealthTank => &STEALTH_TANK,
            UnitKind::RaiderBike => &RAIDER_BIKE,
            UnitKind::Bomber => &BOMBER,
            UnitKind::Fighter => &FIGHTER,
            UnitKind::TroopCarrier => &TROOP_CARRIER,
            UnitKind::Spearman => &SPEARMAN,
            UnitKind::Archer => &ARCHER,
            UnitKind::Healer => &HEALER,
            UnitKind::Builder => &BUILDER,
            UnitKind::Horseman => &HORSEMAN,
            UnitKind::Chariot => &CHARIOT,
            UnitKind::Catapult => &CATAPULT,
            UnitKind::Wagon => &WAGON,
            UnitKind::OreCart => &ORE_CART,
            UnitKind::Musketeer => &MUSKETEER,
            UnitKind::Bombardier => &BOMBARDIER,
            UnitKind::Surgeon => &SURGEON,
            UnitKind::Sapper => &SAPPER,
            UnitKind::Dragoon => &DRAGOON,
            UnitKind::Cuirassier => &CUIRASSIER,
            UnitKind::FieldGun => &FIELD_GUN,
            UnitKind::OreWagon => &ORE_WAGON,
            UnitKind::Fusilier => &FUSILIER,
            UnitKind::MortarTeam => &MORTAR_TEAM,
            UnitKind::Orderly => &ORDERLY,
            UnitKind::Pioneer => &PIONEER,
            UnitKind::ArmouredCar => &ARMOURED_CAR,
            UnitKind::Landship => &LANDSHIP,
            UnitKind::SiegeGun => &SIEGE_GUN,
            UnitKind::Lorry => &LORRY,
            UnitKind::SteamHarvester => &STEAM_HARVESTER,
            UnitKind::Biplane => &BIPLANE,
            UnitKind::BiplaneBomber => &BIPLANE_BOMBER,
            UnitKind::ExoTrooper => &EXO_TROOPER,
            UnitKind::Lancer => &LANCER,
            UnitKind::Medtech => &MEDTECH,
            UnitKind::Fabricator => &FABRICATOR,
            UnitKind::HoverBike => &HOVER_BIKE,
            UnitKind::HoverTank => &HOVER_TANK,
            UnitKind::RailCannon => &RAIL_CANNON,
            UnitKind::HoverCarrier => &HOVER_CARRIER,
            UnitKind::HarvestDrone => &HARVEST_DRONE,
            UnitKind::Interceptor => &INTERCEPTOR,
            UnitKind::WarElephant => &WAR_ELEPHANT,
            UnitKind::ScorpionCrew => &SCORPION_CREW,
            UnitKind::WarWagon => &WAR_WAGON,
            UnitKind::Jaeger => &JAEGER,
            UnitKind::Ironclad => &IRONCLAD,
            UnitKind::Airship => &AIRSHIP,
            UnitKind::Juggernaut => &JUGGERNAUT,
            UnitKind::StrikeDrone => &STRIKE_DRONE,
            UnitKind::Phantom => &PHANTOM,
            UnitKind::Sentinel => &SENTINEL,
        }
    }

    /// Aircraft that strike once and fly back to a Helipad to rearm before the next run.
    pub fn rearms_at_pad(self) -> bool {
        self.line() == UnitLine::Bomber
    }

    /// Aircraft that land on their Helipad when idle there instead of hovering, as only a helicopter can.
    pub fn lands_on_pad(self) -> bool {
        matches!(self.line(), UnitLine::Bomber | UnitLine::Fighter)
    }

    pub fn needs_tech_center(self) -> bool {
        self.spec().requires == Some(BuildingKind::TechCenter)
    }

    /// Units that blend into the ground after keeping still for a while.
    pub fn hides_when_still(self) -> bool {
        matches!(self.line(), UnitLine::Marksman | UnitLine::Stealth)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum BuildingKind {
    CommandCenter,
    PowerPlant,
    Refinery,
    Barracks,
    Factory,
    GunTurret,
    Wall,
    Helipad,
    FlakCannon,
    TechCenter,
    RepairBay,
    RocketBunker,
    SupplyDepot,
    ObservationPost,
    FieldHospital,
    Watchtower,
    Palisade,
    CannonTower,
    Pillbox,
    LaserTurret,
    Project,
}

pub struct BuildingSpec {
    pub era: Eras,
    pub line: Option<DefenceLine>,
    pub name: &'static str,
    pub role: &'static str,
    pub model_id: &'static str,
    pub footprint: IVec2,
    pub cost: i32,
    pub build_secs: f32,
    pub max_health: f32,
    pub power: i32,
    pub prerequisites: &'static [BuildingKind],
    pub weapon: Option<WeaponSpec>,
    /// Radius in meters this structure reveals through the fog of war.
    pub sight: f32,
    /// None when both factions can build it.
    pub faction: Option<Faction>,
}

impl BuildingKind {
    pub const CONSTRUCTIBLE: [BuildingKind; 17] = [
        BuildingKind::PowerPlant,
        BuildingKind::Refinery,
        BuildingKind::Barracks,
        BuildingKind::Factory,
        BuildingKind::TechCenter,
        BuildingKind::RepairBay,
        BuildingKind::Helipad,
        BuildingKind::GunTurret,
        BuildingKind::FlakCannon,
        BuildingKind::RocketBunker,
        BuildingKind::Wall,
        BuildingKind::Watchtower,
        BuildingKind::Palisade,
        BuildingKind::CannonTower,
        BuildingKind::Pillbox,
        BuildingKind::LaserTurret,
        BuildingKind::Project,
    ];

    /// Stand unclaimed on the map until an engineer takes one; nobody builds them.
    pub const NEUTRAL_SITES: [BuildingKind; 3] = [
        BuildingKind::SupplyDepot,
        BuildingKind::ObservationPost,
        BuildingKind::FieldHospital,
    ];

    pub fn is_neutral_site(self) -> bool {
        Self::NEUTRAL_SITES.contains(&self)
    }

    /// Walls are bought segment by segment while being placed, and do not keep a defeated side alive.
    pub fn is_wall(self) -> bool {
        self.spec().line == Some(DefenceLine::Wall)
    }

    /// Walls and captured neutral sites do not keep a side in the war.
    pub fn keeps_a_side_alive(self) -> bool {
        !self.is_wall() && !self.is_neutral_site()
    }

    pub fn spec(self) -> &'static BuildingSpec {
        match self {
            BuildingKind::CommandCenter => &COMMAND_CENTER,
            BuildingKind::PowerPlant => &POWER_PLANT,
            BuildingKind::Refinery => &REFINERY,
            BuildingKind::Barracks => &BARRACKS,
            BuildingKind::Factory => &FACTORY,
            BuildingKind::GunTurret => &GUN_TURRET,
            BuildingKind::Wall => &WALL,
            BuildingKind::Helipad => &HELIPAD,
            BuildingKind::FlakCannon => &FLAK_CANNON,
            BuildingKind::TechCenter => &TECH_CENTER,
            BuildingKind::RepairBay => &REPAIR_BAY,
            BuildingKind::RocketBunker => &ROCKET_BUNKER,
            BuildingKind::SupplyDepot => &SUPPLY_DEPOT,
            BuildingKind::ObservationPost => &OBSERVATION_POST,
            BuildingKind::FieldHospital => &FIELD_HOSPITAL,
            BuildingKind::Watchtower => &WATCHTOWER,
            BuildingKind::CannonTower => &CANNON_TOWER,
            BuildingKind::Pillbox => &PILLBOX,
            BuildingKind::LaserTurret => &LASER_TURRET,
            BuildingKind::Project => &PROJECT,
            BuildingKind::Palisade => &PALISADE,
        }
    }
}

pub const STARTING_CREDITS: i32 = 5000;
pub const HARVESTER_CAPACITY: u32 = 500;
pub const CRYSTAL_PER_CELL: u32 = 600;

#[cfg(test)]
mod tests {
    use super::*;

    fn reachable_from_command_center() -> Vec<BuildingKind> {
        let mut owned = vec![BuildingKind::CommandCenter];
        loop {
            let next = BuildingKind::CONSTRUCTIBLE.into_iter().find(|kind| {
                !owned.contains(kind) && kind.spec().prerequisites.iter().all(|p| owned.contains(p))
            });
            match next {
                Some(kind) => owned.push(kind),
                None => return owned,
            }
        }
    }

    #[test]
    fn walls_and_captured_sites_do_not_keep_a_side_in_the_war() {
        assert!(BuildingKind::PowerPlant.keeps_a_side_alive());
        assert!(!BuildingKind::Wall.keeps_a_side_alive());
        for site in BuildingKind::NEUTRAL_SITES {
            assert!(!site.keeps_a_side_alive());
            assert!(!BuildingKind::CONSTRUCTIBLE.contains(&site));
        }
    }

    #[test]
    fn the_whole_tech_tree_is_reachable() {
        let owned = reachable_from_command_center();
        for kind in BuildingKind::CONSTRUCTIBLE {
            assert!(owned.contains(&kind), "{kind:?} can never be built");
        }
        for kind in UnitKind::INFANTRY.iter().chain(UnitKind::VEHICLES.iter()) {
            assert!(
                owned.contains(&kind.spec().producer),
                "{kind:?} has no buildable producer"
            );
            if let Some(required) = kind.spec().requires {
                assert!(
                    owned.contains(&required),
                    "{kind:?} needs an unbuildable {required:?}"
                );
            }
        }
    }

    #[test]
    fn weapons_have_a_clear_role() {
        let rifle = UnitKind::Rifleman.spec().weapon.unwrap();
        let cannon = UnitKind::Tank.spec().weapon.unwrap();
        let howitzer = UnitKind::Artillery.spec().weapon.unwrap();
        assert!(
            rifle.multiplier_against(ArmorClass::Infantry)
                > rifle.multiplier_against(ArmorClass::Vehicle)
        );
        assert!(
            cannon.multiplier_against(ArmorClass::Vehicle)
                > rifle.multiplier_against(ArmorClass::Vehicle)
        );
        assert!(howitzer.range > cannon.range && howitzer.splash_radius > 0.0);
    }

    #[test]
    fn every_armed_unit_is_strong_against_something() {
        for kind in UnitKind::ALL {
            if let Some(weapon) = kind.spec().weapon {
                assert!(!weapon.strong_against().is_empty(), "{kind:?}");
            }
        }
    }

    #[test]
    fn a_base_can_power_its_own_production() {
        let supply: i32 = [BuildingKind::CommandCenter, BuildingKind::PowerPlant]
            .iter()
            .map(|k| k.spec().power)
            .sum();
        let demand: i32 = [BuildingKind::Refinery, BuildingKind::Barracks]
            .iter()
            .map(|k| -k.spec().power)
            .sum();
        assert!(supply >= demand);
        assert!(
            STARTING_CREDITS
                >= BuildingKind::PowerPlant.spec().cost + BuildingKind::Refinery.spec().cost
        );
    }

    #[test]
    fn sides_keep_their_names_in_saved_text() {
        assert_eq!(
            serde_json::to_string(&Team::Crimson).unwrap(),
            r#""Crimson""#
        );
        for team in [
            Team::Azure,
            Team::Violet,
            Team::from_index(4),
            Team::from_index(200),
        ] {
            let text = serde_json::to_string(&team).unwrap();
            assert_eq!(serde_json::from_str::<Team>(&text).unwrap(), team, "{text}");
        }
        assert!(serde_json::from_str::<Team>(r#""Nobody""#).is_err());
    }
}
