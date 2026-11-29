//! What each age may look and sound like. A new unit or weapon that breaks it, an arrow that explodes or a
//! horse with an engine, fails here; how good it looks or sounds is for the eye and the ear (docs/eras.md).

mod common;

use bevy::prelude::*;
use common::Battle;
use rimefront::audio::battle_noise::{Noise, noise_of_unit};
use rimefront::audio::unit_voices::Speaker;
use rimefront::missions::levels::ActiveLevel;
use rimefront::sim::abilities::mine_blast_of;
use rimefront::sim::catalog::{ArmorClass, BuildingKind, ShotLook, Team, UnitKind, WeaponSpec};
use rimefront::sim::components::Health;
use rimefront::sim::cues::Sound;
use rimefront::sim::eras::Era;
use rimefront::sim::support_powers::barrage_shell_of;

const FIELD: IVec2 = IVec2::new(24, 45);

fn looks_of(era: Era) -> &'static [ShotLook] {
    use ShotLook::*;
    match era {
        Era::Antiquity => &[Arrow, Boulder, Blade],
        Era::Gunpowder => &[MusketBall, Shell, Blade],
        Era::Industrial => &[Tracer, Shell, Bomb],
        Era::Modern => &[Tracer, Shell, Rocket, Flame, Bomb],
        Era::Future => &[PulseBolt, LaserBeam, RailSlug, EnergyLance],
    }
}

fn reports_of(era: Era) -> &'static [Sound] {
    use Sound::*;
    match era {
        Era::Antiquity => &[BowShot, BladeStrike, CatapultThrow],
        Era::Gunpowder => &[MusketShot, GrenadeToss, CannonShot, BladeStrike],
        Era::Industrial => &[
            BoltRifleShot,
            VintageMachineGun,
            GrenadeLaunch,
            CannonShot,
            HowitzerShot,
            BombDrop,
            FlakShot,
        ],
        Era::Modern => &[
            RifleShot,
            MachineGunShot,
            SniperShot,
            GrenadeLaunch,
            CannonShot,
            HeavyCannonShot,
            HowitzerShot,
            MissileLaunch,
            FlameBurst,
            FlakShot,
            BombDrop,
        ],
        Era::Future => &[PulseShot, LaserShot, LanceShot, RailShot],
    }
}

fn noises_of(era: Era) -> &'static [Noise] {
    use Noise::*;
    match era {
        Era::Antiquity | Era::Gunpowder => &[Footsteps, Hooves, Harvesting],
        Era::Industrial => &[
            Footsteps,
            TrackedEngines,
            WheeledEngines,
            PropellerEngines,
            Harvesting,
        ],
        Era::Modern => &[
            Footsteps,
            TrackedEngines,
            WheeledEngines,
            Rotors,
            JetEngines,
            Harvesting,
        ],
        Era::Future => &[Footsteps, HoverDrives, JetEngines, Harvesting],
    }
}

fn armed_units() -> impl Iterator<Item = (UnitKind, WeaponSpec)> {
    UnitKind::ALL
        .into_iter()
        .filter_map(|kind| kind.spec().weapon.map(|weapon| (kind, weapon)))
}

/// Defences standing in several ages are checked in the first, where they are built.
fn armed_structures() -> impl Iterator<Item = (BuildingKind, Era, WeaponSpec)> {
    BuildingKind::CONSTRUCTIBLE.into_iter().filter_map(|kind| {
        let weapon = kind.spec().weapon?;
        let first = Era::ALL.into_iter().find(|&era| kind.exists_in(era))?;
        Some((kind, first, weapon))
    })
}

#[test]
fn every_weapon_looks_and_sounds_like_its_age() {
    let mut anachronisms = Vec::new();
    let units = armed_units().map(|(kind, weapon)| (format!("{kind:?}"), kind.era(), weapon));
    let structures =
        armed_structures().map(|(kind, era, weapon)| (format!("{kind:?}"), era, weapon));
    let barrages = Era::ALL
        .into_iter()
        .map(|era| ("Barrage".to_string(), era, barrage_shell_of(era)));
    for (name, era, weapon) in units.chain(structures).chain(barrages) {
        if !looks_of(era).contains(&weapon.look) {
            anachronisms.push(format!("{name} ({era:?}) shoots {:?}", weapon.look));
        }
        if !reports_of(era).contains(&weapon.report) {
            anachronisms.push(format!("{name} ({era:?}) sounds like {:?}", weapon.report));
        }
    }
    assert!(anachronisms.is_empty(), "{anachronisms:#?}");
}

#[test]
fn mines_go_off_the_way_their_age_buries_them() {
    for era in Era::ALL {
        let look = mine_blast_of(era).look;
        assert!(
            looks_of(era).contains(&look),
            "a mine of {era:?} goes off as {look:?}"
        );
    }
}

#[test]
fn every_unit_moves_with_the_noise_of_its_age() {
    let anachronisms: Vec<_> = UnitKind::ALL
        .into_iter()
        .filter_map(|kind| {
            let (noise, _) = noise_of_unit(kind, true, false)?;
            (!noises_of(kind.era()).contains(&noise))
                .then(|| format!("{kind:?} ({:?}) sounds like {noise:?}", kind.era()))
        })
        .collect();
    assert!(anachronisms.is_empty(), "{anachronisms:#?}");
}

#[test]
fn riders_and_crews_before_engines_answer_as_cavalry() {
    for kind in UnitKind::ALL {
        let speaker = Speaker::of(kind);
        let before_engines = !kind.era().is_industrial();
        let on_foot = UnitKind::INFANTRY.contains(&kind);
        assert_eq!(
            speaker == Speaker::Cavalry,
            before_engines && !on_foot && !kind.flies(),
            "{kind:?} answers as {speaker:?}"
        );
    }
}

fn battle_in(era: Era) -> Battle {
    let mut battle = Battle::sandbox();
    battle.world().resource_mut::<ActiveLevel>().0.era = era;
    battle.run_for(0.5);
    battle
}

fn destroy(battle: &mut Battle, entity: Entity) {
    battle.world().get_mut::<Health>(entity).unwrap().current = 0.0;
    battle.run_for(0.2);
}

fn fall_of(kind: UnitKind) -> Sound {
    let era = kind.era();
    if kind.spec().armor == ArmorClass::Infantry {
        return match era {
            Era::Antiquity | Era::Gunpowder => Sound::FallenWarrior,
            Era::Industrial | Era::Modern => Sound::FallenSoldier,
            Era::Future => Sound::FallenExoTrooper,
        };
    }
    if era.is_industrial() {
        Sound::VehicleExplosion
    } else {
        Sound::WreckFall
    }
}

#[test]
fn every_unit_falls_the_way_its_age_does() {
    for kind in UnitKind::ALL {
        let mut battle = battle_in(kind.era());
        let unit = battle.spawn_unit(kind, Team::Azure, FIELD);
        destroy(&mut battle, unit);
        let expected = fall_of(kind);
        assert_eq!(
            battle.heard(expected),
            1,
            "{kind:?} did not fall with {expected:?}"
        );
        assert_eq!(
            battle.heard(Sound::VehicleExplosion) + battle.heard(Sound::WreckFall),
            usize::from(kind.spec().armor != ArmorClass::Infantry),
            "{kind:?} fell with a second sound"
        );
    }
}

#[test]
fn structures_before_the_industrial_age_collapse_without_fire() {
    for era in Era::ALL {
        let mut battle = battle_in(era);
        battle.construct(BuildingKind::PowerPlant, Team::Azure, FIELD);
        let plant = battle
            .building(Team::Azure, BuildingKind::PowerPlant)
            .unwrap();
        destroy(&mut battle, plant);
        let (expected, unexpected) = if era.is_industrial() {
            (Sound::BuildingCollapse, Sound::TimberCollapse)
        } else {
            (Sound::TimberCollapse, Sound::BuildingCollapse)
        };
        assert_eq!(battle.heard(expected), 1, "{era:?}");
        assert_eq!(battle.heard(unexpected), 0, "{era:?}");
    }
}
