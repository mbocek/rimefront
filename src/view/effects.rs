use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use rand::RngExt;
use std::f32::consts::TAU;

use crate::sim::catalog::ShotLook;
use crate::sim::combat::Projectile;
use crate::sim::cues::{BlastCue, BlastSize};
use crate::view::camera::RtsCamera;
use crate::view::local_view::LocalView;

#[derive(Resource)]
pub struct EffectAssets {
    tracer_mesh: Handle<Mesh>,
    shell_mesh: Handle<Mesh>,
    arrow_mesh: Handle<Mesh>,
    boulder_mesh: Handle<Mesh>,
    arrow_material: Handle<StandardMaterial>,
    boulder_material: Handle<StandardMaterial>,
    flame_mesh: Handle<Mesh>,
    puff_mesh: Handle<Mesh>,
    puff_materials: PuffMaterials,
    spark_mesh: Handle<Mesh>,
    tracer_material: Handle<StandardMaterial>,
    shell_material: Handle<StandardMaterial>,
    fire_material: Handle<StandardMaterial>,
    sparkle_mesh: Handle<Mesh>,
    sparkle_material: Handle<StandardMaterial>,
    beam_mesh: Handle<Mesh>,
    pulse_mesh: Handle<Mesh>,
    rail_mesh: Handle<Mesh>,
    lance_mesh: Handle<Mesh>,
    bomb_material: Handle<StandardMaterial>,
    pulse_material: Handle<StandardMaterial>,
    laser_material: Handle<StandardMaterial>,
    rail_material: Handle<StandardMaterial>,
    lance_material: Handle<StandardMaterial>,
    energy_material: Handle<StandardMaterial>,
}

/// A laser's light standing between the muzzle and the target for a moment.
#[derive(Component)]
pub struct Beam {
    age: f32,
}

const BEAM_LIFETIME_SECS: f32 = 0.14;
const BEAM_WIDTH_SCALE: f32 = 1.0;

/// A tiny glowing mote drifting up from crystal ore.
#[derive(Component)]
pub struct Sparkle {
    age: f32,
    lifetime: f32,
    velocity: Vec3,
    peak_scale: f32,
}

/// A soft puff of fire, smoke or dust, always turned to the camera.
#[derive(Component)]
pub struct Blast {
    look: PuffLook,
    age: f32,
    lifetime: f32,
    peak_scale: f32,
    rise_speed: f32,
    roll: f32,
}

/// A glowing splinter thrown out of an explosion.
#[derive(Component)]
pub struct Spark {
    age: f32,
    lifetime: f32,
    velocity: Vec3,
}

const SPARK_GRAVITY: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PuffLook {
    Fire,
    Flash,
    Energy,
    Smoke,
    Dust,
    PowderSmoke,
}

impl PuffLook {
    const ALL: [PuffLook; 6] = [
        PuffLook::Fire,
        PuffLook::Flash,
        PuffLook::Energy,
        PuffLook::Smoke,
        PuffLook::Dust,
        PuffLook::PowderSmoke,
    ];

    /// Values over one glow with bloom on.
    fn color(self) -> LinearRgba {
        match self {
            PuffLook::Fire => LinearRgba::new(5.0, 1.7, 0.3, 0.95),
            PuffLook::Flash => LinearRgba::new(9.0, 6.5, 2.6, 0.95),
            PuffLook::Energy => LinearRgba::new(2.4, 5.5, 7.5, 0.95),
            PuffLook::Smoke => LinearRgba::new(0.035, 0.033, 0.031, 0.7),
            PuffLook::Dust => LinearRgba::new(0.27, 0.20, 0.12, 0.45),
            PuffLook::PowderSmoke => LinearRgba::new(0.62, 0.61, 0.57, 0.5),
        }
    }

    fn glows(self) -> bool {
        matches!(self, PuffLook::Fire | PuffLook::Flash | PuffLook::Energy)
    }
}

const PUFF_FADE_STEPS: usize = 8;
const PUFF_TEXELS: u32 = 64;
/// The soft rim of a puff is barely seen, so its picture is drawn larger than the puff.
const PUFF_RIM: f32 = 1.35;

/// Every look in a few steps of opacity: puffs share these materials, so they draw in batches.
struct PuffMaterials([[Handle<StandardMaterial>; PUFF_FADE_STEPS]; PuffLook::ALL.len()]);

impl PuffMaterials {
    fn create(images: &mut Assets<Image>, materials: &mut Assets<StandardMaterial>) -> Self {
        let glow = images.add(puff_picture(0.0));
        let cloud = images.add(puff_picture(0.55));
        Self(PuffLook::ALL.map(|look| {
            std::array::from_fn(|step| {
                let color = look.color();
                let opacity = 1.0 - step as f32 / PUFF_FADE_STEPS as f32;
                let picture = if look.glows() { &glow } else { &cloud };
                materials.add(StandardMaterial {
                    base_color: color.with_alpha(color.alpha * opacity).into(),
                    base_color_texture: Some(picture.clone()),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    cull_mode: None,
                    ..default()
                })
            })
        }))
    }

    /// The look's material with `faded` of its opacity gone, from 0 to 1.
    fn at(&self, look: PuffLook, faded: f32) -> &Handle<StandardMaterial> {
        let step = (faded.clamp(0.0, 1.0) * PUFF_FADE_STEPS as f32) as usize;
        &self.0[look as usize][step.min(PUFF_FADE_STEPS - 1)]
    }
}

/// A white disc fading out towards its rim, with `raggedness` of it eaten away by lumps.
fn puff_picture(raggedness: f32) -> Image {
    let texel = |index: u32| {
        let at = (Vec2::new((index % PUFF_TEXELS) as f32, (index / PUFF_TEXELS) as f32) + 0.5)
            / PUFF_TEXELS as f32
            * 2.0
            - 1.0;
        let lumps = 0.5
            + 0.2 * (at.x * 7.0 + 1.3).sin() * (at.y * 6.0 + 0.4).sin()
            + 0.3 * (at.x * 13.0 + at.y * 5.0).sin() * (at.y * 12.0 - at.x * 4.0).cos();
        let reach = at.length() + raggedness * (lumps - 0.35) * 0.8;
        let density = (1.0 - reach).clamp(0.0, 1.0);
        let opacity = density * density * (3.0 - 2.0 * density);
        [255, 255, 255, (opacity * 255.0) as u8]
    };
    Image::new(
        Extent3d {
            width: PUFF_TEXELS,
            height: PUFF_TEXELS,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        (0..PUFF_TEXELS * PUFF_TEXELS).flat_map(texel).collect(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[derive(Component)]
pub struct FadingLight {
    age: f32,
    lifetime: f32,
    peak_intensity: f32,
}

pub fn create_effect_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let glowing = |materials: &mut Assets<StandardMaterial>, color: Color, emissive: LinearRgba| {
        materials.add(StandardMaterial {
            base_color: color,
            emissive,
            ..default()
        })
    };
    let tracer_material = glowing(
        &mut materials,
        Color::srgb(1.0, 0.9, 0.5),
        LinearRgba::rgb(12.0, 8.0, 2.0),
    );
    let shell_material = glowing(
        &mut materials,
        Color::srgb(1.0, 0.7, 0.3),
        LinearRgba::rgb(10.0, 4.0, 1.0),
    );
    let fire_material = glowing(
        &mut materials,
        Color::srgb(1.0, 0.55, 0.15),
        LinearRgba::rgb(18.0, 6.0, 1.0),
    );
    let sparkle_material = glowing(
        &mut materials,
        Color::srgb(0.5, 1.0, 0.95),
        LinearRgba::rgb(4.0, 16.0, 14.0),
    );
    let arrow_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.22, 0.12),
        perceptual_roughness: 0.8,
        ..default()
    });
    let boulder_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.42, 0.4, 0.37),
        perceptual_roughness: 0.95,
        ..default()
    });
    let pulse_material = glowing(
        &mut materials,
        Color::srgb(0.45, 0.95, 1.0),
        LinearRgba::rgb(3.0, 14.0, 18.0),
    );
    let laser_material = glowing(
        &mut materials,
        Color::srgb(1.0, 0.35, 0.4),
        LinearRgba::rgb(22.0, 3.0, 4.0),
    );
    let rail_material = glowing(
        &mut materials,
        Color::srgb(0.75, 0.85, 1.0),
        LinearRgba::rgb(14.0, 18.0, 30.0),
    );
    let lance_material = glowing(
        &mut materials,
        Color::srgb(0.8, 0.5, 1.0),
        LinearRgba::rgb(14.0, 5.0, 24.0),
    );
    let energy_material = glowing(
        &mut materials,
        Color::srgb(0.7, 0.95, 1.0),
        LinearRgba::rgb(10.0, 20.0, 26.0),
    );
    let bomb_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.17, 0.15),
        perceptual_roughness: 0.6,
        ..default()
    });
    commands.insert_resource(EffectAssets {
        beam_mesh: meshes.add(Cylinder::new(0.035, 1.0)),
        pulse_mesh: meshes.add(Capsule3d::new(0.07, 0.45)),
        rail_mesh: meshes.add(Capsule3d::new(0.05, 2.4)),
        lance_mesh: meshes.add(Capsule3d::new(0.11, 0.9)),
        bomb_material,
        pulse_material,
        laser_material,
        rail_material,
        lance_material,
        energy_material,
        arrow_mesh: meshes.add(Capsule3d::new(0.025, 0.75)),
        boulder_mesh: meshes.add(Sphere::new(0.3).mesh().ico(1).unwrap()),
        arrow_material,
        boulder_material,
        tracer_mesh: meshes.add(Capsule3d::new(0.05, 0.6)),
        shell_mesh: meshes.add(Sphere::new(0.14).mesh().ico(2).unwrap()),
        flame_mesh: meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap()),
        puff_mesh: meshes.add(Rectangle::from_length(2.0 * PUFF_RIM)),
        puff_materials: PuffMaterials::create(&mut images, &mut materials),
        spark_mesh: meshes.add(Capsule3d::new(0.035, 0.28)),
        tracer_material,
        shell_material,
        fire_material,
        sparkle_mesh: meshes.add(Sphere::new(1.0).mesh().ico(0).unwrap()),
        sparkle_material,
    });
}

pub fn spawn_sparkle(
    commands: &mut Commands,
    effects: &EffectAssets,
    position: Vec3,
    velocity: Vec3,
    size: f32,
) {
    let mut rng = rand::rng();
    commands.spawn((
        Sparkle {
            age: 0.0,
            lifetime: rng.random_range(0.9..1.6),
            velocity,
            peak_scale: size,
        },
        Mesh3d(effects.sparkle_mesh.clone()),
        MeshMaterial3d(effects.sparkle_material.clone()),
        Transform::from_translation(position).with_scale(Vec3::splat(0.001)),
    ));
}

pub fn animate_sparkles(
    mut commands: Commands,
    time: Res<Time>,
    mut sparkles: Query<(Entity, &mut Sparkle, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut sparkle, mut transform) in &mut sparkles {
        sparkle.age += dt;
        let progress = sparkle.age / sparkle.lifetime;
        if progress >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        transform.translation += sparkle.velocity * dt;
        let twinkle =
            (progress * std::f32::consts::PI).sin() * (0.7 + 0.3 * (sparkle.age * 23.0).sin());
        transform.scale = Vec3::splat((sparkle.peak_scale * twinkle).max(0.001));
    }
}

pub fn show_blasts(
    mut commands: Commands,
    effects: Res<EffectAssets>,
    view: LocalView,
    mut cues: MessageReader<BlastCue>,
) {
    let seen = cues
        .read()
        .filter(|cue| view.sight().is_visible(cue.position));
    for cue in seen {
        spawn_blast(&mut commands, &effects, cue.position, cue.size);
    }
}

/// A shot shown in flight without the simulation behind it, as replays and worlds run elsewhere show
/// them; it hits nothing.
#[derive(Component, Clone, Copy, Debug)]
pub struct ShotFlight {
    pub look: ShotLook,
    pub start: Vec3,
    pub end: Vec3,
    pub arc_height: f32,
    pub duration: f32,
    pub elapsed: f32,
}

impl ShotFlight {
    /// Moves the shot `dt` seconds along its arc; true once it has landed.
    pub fn advance(&mut self, dt: f32, transform: &mut Transform) -> bool {
        self.elapsed += dt;
        let t = (self.elapsed / self.duration.max(0.05)).min(1.0);
        let previous = transform.translation;
        let arc = 4.0 * self.arc_height * t * (1.0 - t);
        transform.translation = self.start.lerp(self.end, t) + Vec3::Y * arc;
        let heading = transform.translation - previous;
        if heading.length_squared() > 1e-6 {
            transform.rotation = Quat::from_rotation_arc(Vec3::Y, heading.normalize());
        }
        t >= 1.0
    }
}

pub fn dress_shown_shots(
    mut commands: Commands,
    effects: Res<EffectAssets>,
    shots: Query<(Entity, &ShotFlight), Added<ShotFlight>>,
) {
    for (entity, shot) in &shots {
        commands
            .entity(entity)
            .insert(effects.projectile_visual(shot.look));
        if shot.look == ShotLook::LaserBeam {
            spawn_beam(&mut commands, &effects, shot.start, shot.end);
        }
    }
}

pub fn fly_shown_shots(
    mut commands: Commands,
    time: Res<Time>,
    mut shots: Query<(Entity, &mut ShotFlight, &mut Transform)>,
) {
    for (entity, mut shot, mut transform) in &mut shots {
        if shot.advance(time.delta_secs(), &mut transform) {
            commands.entity(entity).despawn();
        }
    }
}

pub fn dress_projectiles(
    mut commands: Commands,
    effects: Res<EffectAssets>,
    view: LocalView,
    projectiles: Query<(Entity, &Projectile), Added<Projectile>>,
) {
    let sight = view.sight();
    for (entity, projectile) in &projectiles {
        let look = projectile.look();
        commands
            .entity(entity)
            .insert(effects.projectile_visual(look));
        let (start, end, ..) = projectile.flight();
        if look == ShotLook::LaserBeam && (sight.is_visible(start) || sight.is_visible(end)) {
            spawn_beam(&mut commands, &effects, start, end);
        }
    }
}

/// Blades, musket balls and lasers fly unseen; a laser's beam is drawn apart by `spawn_beam`.
pub fn flies_unseen(look: ShotLook) -> bool {
    matches!(
        look,
        ShotLook::Blade | ShotLook::MusketBall | ShotLook::LaserBeam
    )
}

impl EffectAssets {
    pub fn projectile_visual(
        &self,
        look: ShotLook,
    ) -> (Mesh3d, MeshMaterial3d<StandardMaterial>, Visibility) {
        let (mesh, material) = match look {
            ShotLook::Rocket => (&self.tracer_mesh, &self.shell_material),
            ShotLook::Tracer | ShotLook::Blade | ShotLook::MusketBall | ShotLook::LaserBeam => {
                (&self.tracer_mesh, &self.tracer_material)
            }
            ShotLook::Shell => (&self.shell_mesh, &self.shell_material),
            ShotLook::Bomb => (&self.shell_mesh, &self.bomb_material),
            ShotLook::Flame => (&self.flame_mesh, &self.fire_material),
            ShotLook::Arrow => (&self.arrow_mesh, &self.arrow_material),
            ShotLook::Boulder => (&self.boulder_mesh, &self.boulder_material),
            ShotLook::PulseBolt => (&self.pulse_mesh, &self.pulse_material),
            ShotLook::RailSlug => (&self.rail_mesh, &self.rail_material),
            ShotLook::EnergyLance => (&self.lance_mesh, &self.lance_material),
        };
        let visibility = if flies_unseen(look) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        (
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            visibility,
        )
    }
}

pub fn spawn_beam(commands: &mut Commands, effects: &EffectAssets, start: Vec3, end: Vec3) {
    let span = end - start;
    let length = span.length();
    if length < 0.01 {
        return;
    }
    commands.spawn((
        Beam { age: 0.0 },
        Mesh3d(effects.beam_mesh.clone()),
        MeshMaterial3d(effects.laser_material.clone()),
        Transform::from_translation(start + span * 0.5)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, span / length))
            .with_scale(Vec3::new(BEAM_WIDTH_SCALE, length, BEAM_WIDTH_SCALE)),
        NotShadowCaster,
    ));
}

pub fn spawn_blast(
    commands: &mut Commands,
    effects: &EffectAssets,
    position: Vec3,
    size: BlastSize,
) {
    let mut rng = rand::rng();
    let (fireballs, scale, smoke_puffs, sparks, light_intensity): (u32, f32, u32, u32, f32) =
        match size {
            BlastSize::MuzzleFlash => (1, 0.25, 0, 0, 0.0),
            BlastSize::BulletImpact => (1, 0.18, 1, 2, 0.0),
            BlastSize::ShellImpact => (2, 0.8, 2, 6, 60_000.0),
            BlastSize::VehicleWreck => (4, 1.4, 4, 14, 400_000.0),
            BlastSize::BuildingCollapse => (8, 2.4, 9, 20, 1_500_000.0),
            BlastSize::DamageSmoke => (0, 0.55, 1, 0, 0.0),
            BlastSize::DamageFire => (1, 0.45, 1, 0, 0.0),
            BlastSize::DustCloud => (0, 1.3, 6, 0, 0.0),
            BlastSize::PowderSmoke => (1, 0.22, 3, 0, 0.0),
            BlastSize::DustPuff => (0, 0.35, 1, 0, 0.0),
            BlastSize::RockImpact => (0, 1.0, 5, 0, 0.0),
            BlastSize::EnergyImpact => (1, 0.28, 0, 2, 0.0),
            BlastSize::EnergyBurst => (2, 0.8, 1, 8, 90_000.0),
            BlastSize::RubbleCollapse => (0, 2.4, 12, 0, 0.0),
        };
    let spread = scale * 0.8;
    let random_offset = |rng: &mut rand::rngs::ThreadRng, spread: f32| {
        Vec3::new(
            rng.random_range(-spread..=spread),
            rng.random_range(0.0..=spread),
            rng.random_range(-spread..=spread),
        )
    };
    let mut puff =
        |look: PuffLook, at: Vec3, lifetime: f32, peak_scale: f32, rise_speed: f32, roll: f32| {
            commands.spawn((
                Blast {
                    look,
                    age: 0.0,
                    lifetime,
                    peak_scale,
                    rise_speed,
                    roll,
                },
                Mesh3d(effects.puff_mesh.clone()),
                MeshMaterial3d(effects.puff_materials.at(look, 0.0).clone()),
                Transform::from_translation(at).with_scale(Vec3::splat(0.01)),
                NotShadowCaster,
            ));
        };

    let core_look = match size {
        BlastSize::MuzzleFlash | BlastSize::PowderSmoke => PuffLook::Flash,
        BlastSize::EnergyImpact | BlastSize::EnergyBurst => PuffLook::Energy,
        _ => PuffLook::Fire,
    };
    for _ in 0..fireballs {
        let at = position + random_offset(&mut rng, spread);
        let lifetime = rng.random_range(0.2..0.42) * scale.clamp(0.4, 1.6);
        let peak = scale * rng.random_range(0.7..1.2);
        puff(
            core_look,
            at,
            lifetime,
            peak,
            0.6,
            rng.random_range(0.0..TAU),
        );
    }
    let puff_look = match size {
        BlastSize::DustCloud
        | BlastSize::DustPuff
        | BlastSize::RockImpact
        | BlastSize::RubbleCollapse => PuffLook::Dust,
        BlastSize::PowderSmoke => PuffLook::PowderSmoke,
        _ => PuffLook::Smoke,
    };
    for _ in 0..smoke_puffs {
        let at = position + random_offset(&mut rng, spread * 1.5);
        let lifetime = rng.random_range(0.9..1.8);
        let peak = scale * rng.random_range(0.8..1.4);
        let rise = rng.random_range(0.8..1.8);
        puff(
            puff_look,
            at,
            lifetime,
            peak,
            rise,
            rng.random_range(0.0..TAU),
        );
    }
    let spark_material = if core_look == PuffLook::Energy {
        &effects.energy_material
    } else {
        &effects.tracer_material
    };
    for _ in 0..sparks {
        let heading = rng.random_range(0.0..TAU);
        let speed = rng.random_range(3.0..7.5) * scale.clamp(0.5, 1.5);
        commands.spawn((
            Spark {
                age: 0.0,
                lifetime: rng.random_range(0.25..0.6),
                velocity: Vec3::new(heading.cos(), rng.random_range(0.5..1.3), heading.sin())
                    * speed,
            },
            Mesh3d(effects.spark_mesh.clone()),
            MeshMaterial3d(spark_material.clone()),
            Transform::from_translation(position),
            NotShadowCaster,
        ));
    }
    if light_intensity > 0.0 {
        commands.spawn((
            PointLight {
                intensity: light_intensity,
                color: if size == BlastSize::EnergyBurst {
                    Color::srgb(0.55, 0.8, 1.0)
                } else {
                    Color::srgb(1.0, 0.6, 0.25)
                },
                range: scale * 14.0,
                shadow_maps_enabled: false,
                ..default()
            },
            FadingLight {
                age: 0.0,
                lifetime: 0.45,
                peak_intensity: light_intensity,
            },
            Transform::from_translation(position + Vec3::Y * 1.5),
        ));
    }
}

pub fn animate_sparks(
    mut commands: Commands,
    time: Res<Time>,
    mut sparks: Query<(Entity, &mut Spark, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut spark, mut transform) in &mut sparks {
        spark.age += dt;
        let progress = spark.age / spark.lifetime;
        if progress >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        spark.velocity.y -= SPARK_GRAVITY * dt;
        transform.translation += spark.velocity * dt;
        transform.rotation = Quat::from_rotation_arc(Vec3::Y, spark.velocity.normalize_or(Vec3::Y));
        transform.scale = Vec3::splat(1.0 - progress);
    }
}

pub fn animate_blasts(
    mut commands: Commands,
    time: Res<Time>,
    effects: Res<EffectAssets>,
    cameras: Query<&Transform, (With<RtsCamera>, Without<Blast>, Without<Beam>)>,
    mut blasts: Query<
        (
            Entity,
            &mut Blast,
            &mut Transform,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        Without<Beam>,
    >,
    mut lights: Query<(Entity, &mut FadingLight, &mut PointLight)>,
    mut beams: Query<(Entity, &mut Beam, &mut Transform), Without<Blast>>,
) {
    let dt = time.delta_secs();
    let to_camera = cameras
        .single()
        .map_or(Quat::IDENTITY, |camera| camera.rotation);
    for (entity, mut beam, mut transform) in &mut beams {
        beam.age += dt;
        let progress = beam.age / BEAM_LIFETIME_SECS;
        if progress >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let narrowing = BEAM_WIDTH_SCALE * (1.0 - progress);
        transform.scale.x = narrowing;
        transform.scale.z = narrowing;
    }
    for (entity, mut blast, mut transform, mut material) in &mut blasts {
        blast.age += dt;
        let progress = blast.age / blast.lifetime;
        if progress >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let swell = 1.0 - (1.0 - progress).powi(4);
        transform.scale = Vec3::splat((blast.peak_scale * (0.35 + 0.65 * swell)).max(0.01));
        transform.rotation = to_camera * Quat::from_rotation_z(blast.roll);
        let faded = effects.puff_materials.at(blast.look, progress * progress);
        if material.0 != *faded {
            material.0 = faded.clone();
        }
        transform.translation.y += blast.rise_speed * dt;
    }
    for (entity, mut light, mut point_light) in &mut lights {
        light.age += dt;
        let progress = light.age / light.lifetime;
        if progress >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        point_light.intensity = light.peak_intensity * (1.0 - progress);
    }
}
