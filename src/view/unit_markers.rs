use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::sim::catalog::Team;
use crate::sim::components::{Selected, Unit};
use crate::sim::eras::UnitLine;
use crate::view::camera::RtsCamera;
use crate::view::side_tint::SideColors;

/// Camera distances between which the markers fade in as the units themselves grow too small to tell apart.
const FIRST_SHOWN_AT: f32 = 65.0;
const FULLY_SHOWN_AT: f32 = 90.0;
const HALF_SIZE_PX: f32 = 8.0;
const ABOVE_UNIT_PX: f32 = 22.0;
const LINE_WIDTH_PX: f32 = 3.5;
const OUTLINE_WIDTH_PX: f32 = 7.5;
const OUTLINE_COLOR: Color = Color::srgb(0.02, 0.03, 0.04);
const CIRCLE_SEGMENTS: usize = 12;

#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct UnitMarkerGizmos;

/// The wider line under a marker, dark, or white around a selected unit's.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct UnitMarkerOutlineGizmos;

pub fn configure_marker_gizmos(mut config_store: ResMut<GizmoConfigStore>) {
    let (markers, _) = config_store.config_mut::<UnitMarkerGizmos>();
    markers.line.width = LINE_WIDTH_PX;
    markers.line.joints = GizmoLineJoint::Miter;
    markers.depth_bias = -1.0;
    let (outlines, _) = config_store.config_mut::<UnitMarkerOutlineGizmos>();
    outlines.line.width = OUTLINE_WIDTH_PX;
    outlines.line.joints = GizmoLineJoint::Miter;
    outlines.depth_bias = -0.95;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MarkerShape {
    /// Soldiers.
    Circle,
    /// Fighting vehicles and carriers.
    Square,
    /// Artillery.
    Triangle,
    /// Aircraft.
    Wing,
    /// Healers, builders and repair trucks.
    Cross,
    Harvester,
}

impl MarkerShape {
    fn of(line: UnitLine) -> Self {
        match line {
            UnitLine::Infantry
            | UnitLine::AntiArmour
            | UnitLine::Ranged
            | UnitLine::Marksman
            | UnitLine::Flame => MarkerShape::Circle,
            UnitLine::Healer | UnitLine::Builder | UnitLine::Repair => MarkerShape::Cross,
            UnitLine::Fast
            | UnitLine::Raider
            | UnitLine::Main
            | UnitLine::Heavy
            | UnitLine::Stealth
            | UnitLine::AntiAir
            | UnitLine::Transport => MarkerShape::Square,
            UnitLine::Siege | UnitLine::RocketArtillery => MarkerShape::Triangle,
            UnitLine::Harvester => MarkerShape::Harvester,
            UnitLine::Gunship | UnitLine::Fighter | UnitLine::Bomber => MarkerShape::Wing,
        }
    }

    /// The lines to draw, within -1 to 1 with y up the screen.
    fn strokes(self) -> Vec<Vec<Vec2>> {
        let closed = |corners: &[(f32, f32)]| {
            let points = corners.iter().chain(corners.first());
            vec![points.map(|&(x, y)| Vec2::new(x, y)).collect()]
        };
        match self {
            MarkerShape::Circle => {
                let rim = (0..=CIRCLE_SEGMENTS)
                    .map(|segment| segment as f32 / CIRCLE_SEGMENTS as f32 * TAU)
                    .map(|angle| Vec2::from_angle(angle) * 0.7);
                vec![rim.collect()]
            }
            MarkerShape::Square => {
                closed(&[(-0.85, -0.7), (0.85, -0.7), (0.85, 0.7), (-0.85, 0.7)])
            }
            MarkerShape::Triangle => closed(&[(-0.95, -0.75), (0.95, -0.75), (0.0, 0.95)]),
            MarkerShape::Harvester => closed(&[(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)]),
            MarkerShape::Wing => vec![vec![
                Vec2::new(-1.2, -0.5),
                Vec2::new(0.0, 0.6),
                Vec2::new(1.2, -0.5),
            ]],
            MarkerShape::Cross => vec![
                vec![Vec2::NEG_X * 0.9, Vec2::X * 0.9],
                vec![Vec2::NEG_Y * 0.9, Vec2::Y * 0.9],
            ],
        }
    }
}

/// How strongly markers show with the camera at `distance`, from 0 to 1.
fn marker_opacity(distance: f32) -> f32 {
    ((distance - FIRST_SHOWN_AT) / (FULLY_SHOWN_AT - FIRST_SHOWN_AT)).clamp(0.0, 1.0)
}

/// Seen from high up, a sign in the side's colour stands over every unit and tells its type.
pub fn draw_unit_markers(
    mut markers: Gizmos<UnitMarkerGizmos>,
    mut outlines: Gizmos<UnitMarkerOutlineGizmos>,
    colors: Res<SideColors>,
    cameras: Query<(&Camera, &GlobalTransform, &RtsCamera)>,
    units: Query<(
        &Unit,
        &Transform,
        &Team,
        &InheritedVisibility,
        Has<Selected>,
    )>,
) {
    let Ok((camera, view, rts)) = cameras.single() else {
        return;
    };
    let opacity = marker_opacity(rts.distance);
    let Some(viewport) = camera.logical_viewport_size() else {
        return;
    };
    if opacity <= 0.0 {
        return;
    }
    let (right, up) = (view.right().as_vec3(), view.up().as_vec3());
    let screen = Rect::from_corners(Vec2::ZERO, viewport);
    for (unit, transform, &team, visible, selected) in &units {
        if !visible.get() {
            continue;
        }
        let Ok(at) = camera.world_to_viewport_with_depth(view, transform.translation) else {
            continue;
        };
        if !screen.contains(at.xy()) {
            continue;
        }
        let meters_per_pixel = 2.0 * at.z / (camera.clip_from_view().y_axis.y * viewport.y);
        let center = transform.translation + up * ABOVE_UNIT_PX * meters_per_pixel;
        let half_size = HALF_SIZE_PX * meters_per_pixel;
        let outline = if selected {
            Color::WHITE
        } else {
            OUTLINE_COLOR
        };
        for stroke in MarkerShape::of(unit.0.spec().line).strokes() {
            let points = stroke
                .into_iter()
                .map(|point| center + (right * point.x + up * point.y) * half_size);
            outlines.linestrip(points.clone(), outline.with_alpha(opacity));
            markers.linestrip(points, colors.ui_of(team).with_alpha(opacity));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::catalog::UnitKind;

    #[test]
    fn markers_leave_the_usual_view_alone_and_show_fully_from_high_up() {
        assert_eq!(marker_opacity(40.0), 0.0);
        assert_eq!(marker_opacity(160.0), 1.0);
    }

    #[test]
    fn units_of_different_use_wear_different_signs() {
        let shape = |kind: UnitKind| MarkerShape::of(kind.spec().line);
        assert_eq!(shape(UnitKind::Rifleman), MarkerShape::Circle);
        assert_eq!(shape(UnitKind::Tank), MarkerShape::Square);
        assert_eq!(shape(UnitKind::Artillery), MarkerShape::Triangle);
        assert_eq!(shape(UnitKind::Gunship), MarkerShape::Wing);
        assert_eq!(shape(UnitKind::Medic), MarkerShape::Cross);
        assert_eq!(shape(UnitKind::Harvester), MarkerShape::Harvester);
    }
}
