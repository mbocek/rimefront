use bevy::prelude::*;

use crate::sim::catalog::{ArmorClass, ProjectileStyle, WeaponSpec};
use crate::sim::combat::{TargetInfo, surface_distance};
use crate::world::relief::{HIGHEST_HILL, active_relief, high_ground_factor};

const MUZZLE_ABOVE_GROUND: f32 = 1.5;
const BODY_ABOVE_GROUND: f32 = 1.5;
const STRUCTURE_ABOVE_GROUND: f32 = 3.0;

fn lobs_over_hills(weapon: &WeaponSpec) -> bool {
    matches!(
        weapon.style,
        ProjectileStyle::ArtilleryShell | ProjectileStyle::Boulder
    )
}

/// The farthest the weapon ever reaches, from the highest hill down to level ground.
pub fn longest_reach(weapon: &WeaponSpec) -> f32 {
    weapon.range * high_ground_factor(HIGHEST_HILL)
}

/// Whether no hill stands between a shooter and its target. Shells and boulders fly over hills, and hills
/// never cover an aircraft or anything from one.
pub fn has_line_of_fire(
    weapon: &WeaponSpec,
    from: Vec3,
    airborne: bool,
    target: &TargetInfo,
) -> bool {
    if airborne || target.armor == ArmorClass::Aircraft || lobs_over_hills(weapon) {
        return true;
    }
    let target_height = if target.is_building {
        STRUCTURE_ABOVE_GROUND
    } else {
        BODY_ABOVE_GROUND
    };
    active_relief().is_none_or(|hills| {
        hills.clear_line(from, MUZZLE_ABOVE_GROUND, target.position, target_height)
    })
}

/// How far the weapon reaches towards this target: farther from high ground down, except hand to hand.
fn reach_towards(weapon: &WeaponSpec, from: Vec3, airborne: bool, target: &TargetInfo) -> f32 {
    let height_matters = !airborne
        && target.armor != ArmorClass::Aircraft
        && weapon.style != ProjectileStyle::Strike;
    match active_relief().filter(|_| height_matters) {
        Some(hills) => {
            weapon.range * high_ground_factor(hills.under(from) - hills.under(target.position))
        }
        None => weapon.range,
    }
}

pub fn can_strike(weapon: &WeaponSpec, from: Vec3, airborne: bool, target: &TargetInfo) -> bool {
    surface_distance(from, target) <= reach_towards(weapon, from, airborne, target)
        && has_line_of_fire(weapon, from, airborne, target)
}
