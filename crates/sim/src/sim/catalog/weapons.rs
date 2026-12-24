use serde::{Deserialize, Serialize};

use crate::sim::cues::Sound;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmorClass {
    Infantry,
    Vehicle,
    Structure,
    Aircraft,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ProjectileStyle {
    Bullet,
    Shell,
    ArtilleryShell,
    Missile,
    Flame,
    Arrow,
    Boulder,
    /// A blow struck at arm's length: nothing flies, the hit lands at once.
    Strike,
}

/// What a shot looks like in flight and where it lands, and what that sounds like; its flight and damage
/// follow `ProjectileStyle`. Worlds send it by position, so new looks go at the end; replays code it through
/// `SHOT_LOOKS` in `src/app/replay.rs`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ShotLook {
    Tracer,
    Shell,
    Rocket,
    Flame,
    Arrow,
    Boulder,
    Blade,
    MusketBall,
    Bomb,
    PulseBolt,
    LaserBeam,
    RailSlug,
    EnergyLance,
}

impl ShotLook {
    pub const ALL: [ShotLook; 13] = [
        ShotLook::Tracer,
        ShotLook::Shell,
        ShotLook::Rocket,
        ShotLook::Flame,
        ShotLook::Arrow,
        ShotLook::Boulder,
        ShotLook::Blade,
        ShotLook::MusketBall,
        ShotLook::Bomb,
        ShotLook::PulseBolt,
        ShotLook::LaserBeam,
        ShotLook::RailSlug,
        ShotLook::EnergyLance,
    ];
}

#[derive(Clone, Copy, Debug)]
pub struct WeaponSpec {
    pub range: f32,
    pub damage: f32,
    pub reload_secs: f32,
    pub projectile_speed: f32,
    pub splash_radius: f32,
    pub style: ProjectileStyle,
    pub look: ShotLook,
    pub versus_infantry: f32,
    pub versus_vehicle: f32,
    pub versus_structure: f32,
    /// Zero for weapons that cannot shoot upwards at aircraft at all.
    pub versus_aircraft: f32,
    /// What firing it sounds like.
    pub report: Sound,
}

impl WeaponSpec {
    pub fn multiplier_against(&self, armor: ArmorClass) -> f32 {
        match armor {
            ArmorClass::Infantry => self.versus_infantry,
            ArmorClass::Vehicle => self.versus_vehicle,
            ArmorClass::Structure => self.versus_structure,
            ArmorClass::Aircraft => self.versus_aircraft,
        }
    }

    pub fn can_hit(&self, armor: ArmorClass) -> bool {
        self.multiplier_against(armor) > 0.0
    }

    pub fn strong_against(&self) -> Vec<ArmorClass> {
        ArmorClass::ALL
            .into_iter()
            .filter(|&armor| self.multiplier_against(armor) >= STRONG_MULTIPLIER)
            .collect()
    }

    pub fn cannot_hit(&self) -> Vec<ArmorClass> {
        ArmorClass::ALL
            .into_iter()
            .filter(|&armor| !self.can_hit(armor))
            .collect()
    }
}

const STRONG_MULTIPLIER: f32 = 0.9;

impl ArmorClass {
    pub const ALL: [ArmorClass; 4] = [
        ArmorClass::Infantry,
        ArmorClass::Vehicle,
        ArmorClass::Structure,
        ArmorClass::Aircraft,
    ];
}
