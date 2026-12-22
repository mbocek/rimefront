use bevy::prelude::*;

use crate::app::match_flow::GameState;
use crate::sim::notifications::LastAlert;
use crate::ui::sidebar::{SIDEBAR_WIDTH, set_field};
use crate::ui::theme::{DANGER, PANEL};
use crate::view::camera::RtsCamera;

const ARROW_SIZE: f32 = 46.0;
const HEAD_SIZE: f32 = 16.0;
const HEAD_STROKE: f32 = 4.0;
const EDGE_MARGIN: f32 = 40.0;
const SHOWN_SECS: f32 = 8.0;
const PULSES_PER_SEC: f32 = 1.6;

/// The head is the top right corner of a square: this turn makes it point right.
const CORNER_TO_THE_RIGHT: f32 = std::f32::consts::FRAC_PI_4;

/// Points from the edge of the battlefield to an attack beyond it; a click goes there.
#[derive(Component)]
pub struct AlertArrow {
    remaining_secs: f32,
}

#[derive(Component)]
pub struct AlertArrowHead;

pub fn spawn_alert_arrow(mut commands: Commands) {
    commands
        .spawn((
            AlertArrow {
                remaining_secs: 0.0,
            },
            DespawnOnExit(GameState::Playing),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(ARROW_SIZE),
                height: Val::Px(ARROW_SIZE),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::MAX,
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL.with_alpha(0.85)),
            BorderColor::all(DANGER),
        ))
        .with_children(|arrow| {
            arrow.spawn((
                AlertArrowHead,
                Node {
                    width: Val::Px(HEAD_SIZE),
                    height: Val::Px(HEAD_SIZE),
                    border: UiRect {
                        top: Val::Px(HEAD_STROKE),
                        right: Val::Px(HEAD_STROKE),
                        ..default()
                    },
                    ..default()
                },
                BorderColor::all(DANGER),
                UiTransform::default(),
                Pickable::IGNORE,
            ));
        })
        .observe(look_at_the_alert);
}

fn look_at_the_alert(
    _: On<PointerClick>,
    alert: Res<LastAlert>,
    mut cameras: Query<&mut RtsCamera>,
    mut arrows: Query<&mut AlertArrow>,
) {
    let Some(spot) = alert.0 else { return };
    for mut camera in &mut cameras {
        camera.focus = spot;
    }
    for mut arrow in &mut arrows {
        arrow.remaining_secs = 0.0;
    }
}

/// Where a line from the middle of a `size` field towards `heading` meets its rim, `margin` inside.
fn on_the_rim(size: Vec2, margin: f32, heading: Vec2) -> Vec2 {
    let half = (size * 0.5 - margin).max(Vec2::ONE);
    let reach = (half / heading.abs().max(Vec2::splat(1e-4))).min_element();
    size * 0.5 + heading * reach
}

pub fn point_at_alerts(
    time: Res<Time<Real>>,
    alert: Res<LastAlert>,
    cameras: Query<(&Camera, &GlobalTransform, &RtsCamera)>,
    mut arrows: Query<(&mut AlertArrow, &mut Node, &mut BorderColor)>,
    mut heads: Query<&mut UiTransform, With<AlertArrowHead>>,
) {
    let Ok((camera, view, rts)) = cameras.single() else {
        return;
    };
    let Some(window) = camera.logical_viewport_size() else {
        return;
    };
    let field = Vec2::new(window.x - SIDEBAR_WIDTH, window.y);
    for (mut arrow, mut node, mut border) in &mut arrows {
        if alert.is_changed() && alert.0.is_some() {
            arrow.remaining_secs = SHOWN_SECS;
        }
        arrow.remaining_secs = (arrow.remaining_secs - time.delta_secs()).max(0.0);
        let beyond_the_field = alert.0.filter(|&spot| {
            camera.world_to_viewport(view, spot).map_or(true, |at| {
                !Rect::from_corners(Vec2::ZERO, field).contains(at)
            })
        });
        let (Some(spot), true) = (beyond_the_field, arrow.remaining_secs > 0.0) else {
            set_field(&mut node, |node| &mut node.display, Display::None);
            continue;
        };
        let right = view.right().as_vec3();
        let up_the_screen = Vec3::Y.cross(right);
        let way = spot - rts.focus;
        let heading = Vec2::new(way.dot(right), -way.dot(up_the_screen)).normalize_or(Vec2::X);
        let corner = on_the_rim(field, EDGE_MARGIN, heading) - ARROW_SIZE * 0.5;
        set_field(&mut node, |node| &mut node.display, Display::Flex);
        set_field(&mut node, |node| &mut node.left, Val::Px(corner.x));
        set_field(&mut node, |node| &mut node.top, Val::Px(corner.y));
        let pulse = (time.elapsed_secs() * PULSES_PER_SEC * std::f32::consts::TAU).sin();
        *border = BorderColor::all(DANGER.with_alpha(0.65 + 0.35 * pulse));
        for mut head in &mut heads {
            head.rotation = Rot2::radians(heading.to_angle() + CORNER_TO_THE_RIGHT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_stays_inside_the_rim_on_the_side_of_the_attack() {
        let field = Vec2::new(1300.0, 900.0);
        let right = on_the_rim(field, 40.0, Vec2::X);
        assert!(right.distance(Vec2::new(1260.0, 450.0)) < 0.5, "{right}");
        let up = on_the_rim(field, 40.0, Vec2::NEG_Y);
        assert!(up.distance(Vec2::new(650.0, 40.0)) < 0.5, "{up}");
        let corner = on_the_rim(field, 40.0, Vec2::new(-1.0, 1.0).normalize());
        assert!(
            (corner.y - 860.0).abs() < 0.5 && corner.x > 40.0,
            "{corner}"
        );
    }
}
