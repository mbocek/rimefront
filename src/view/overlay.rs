use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use crate::app::settings::{GameSettings, HealthBars};
use crate::missions::levels::ActiveLevel;
use crate::sim::catalog::{HARVESTER_CAPACITY, Team};
use crate::sim::components::*;
use crate::sim::veterancy::{Rank, Veterancy};
use crate::ui::orders::{MarkerKind, OrderMarker};
use crate::view::camera::RtsCamera;
use crate::view::local_view::LocalView;
use crate::view::side_tint::SideColors;
use crate::world::map::cell_center;
use crate::world::terrain::Landscape;

const RANK_COLOR: Color = Color::srgb(1.0, 0.82, 0.25);
const CHEVRON_SPACING: f32 = 0.22;
const CHEVRON_HALF_WIDTH: f32 = 0.14;
const HEALTH_BAR_HEIGHT_UNIT: f32 = 2.6;
const HEALTH_BAR_HEIGHT_BUILDING: f32 = 6.8;

const HEALTH_BAR_WIDTH_PX: f32 = 4.0;
const HEALTH_FRAME_WIDTH_PX: f32 = 8.0;
/// How far the frame in the side's colour reaches past the ends of the bar, in meters.
const HEALTH_FRAME_OVERHANG: f32 = 0.06;
const CARGO_BAR_HEIGHT: f32 = HEALTH_BAR_HEIGHT_UNIT - 0.45;
const CARGO_COLOR: Color = Color::srgb(0.30, 0.95, 0.90);
const EMPTY_CARGO_COLOR: Color = Color::srgb(0.06, 0.16, 0.18);
const LOST_HEALTH_COLOR: Color = Color::srgb(0.38, 0.07, 0.05);

/// Health bars draw thicker than other markers and always on top of models.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct HealthBarGizmos;

/// The frame behind a health bar, in the colour of the side.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct HealthFrameGizmos;

/// The mark on the ground under what is selected.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct SelectionGizmos;

/// A dark line under the selection mark, so it shows on snow too.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct SelectionOutlineGizmos;

pub fn configure_gizmos(mut config_store: ResMut<GizmoConfigStore>) {
    let (config, _) = config_store.config_mut::<DefaultGizmoConfigGroup>();
    config.line.width = 3.0;
    config.depth_bias = -0.5;
    let (bars, _) = config_store.config_mut::<HealthBarGizmos>();
    bars.line.width = HEALTH_BAR_WIDTH_PX;
    bars.depth_bias = -1.0;
    let (frames, _) = config_store.config_mut::<HealthFrameGizmos>();
    frames.line.width = HEALTH_FRAME_WIDTH_PX;
    frames.depth_bias = -0.95;
    let (marks, _) = config_store.config_mut::<SelectionGizmos>();
    marks.line.width = SELECTION_WIDTH_PX;
    marks.depth_bias = SELECTION_DEPTH_BIAS;
    let (outlines, _) = config_store.config_mut::<SelectionOutlineGizmos>();
    outlines.line.width = SELECTION_OUTLINE_WIDTH_PX;
    outlines.depth_bias = SELECTION_DEPTH_BIAS * 0.8;
    let (routes, _) = config_store.config_mut::<RouteGizmos>();
    routes.line.width = ROUTE_WIDTH_PX;
    routes.depth_bias = -0.5;
}

fn ground_circle(position: Vec3, radius: f32) -> (Isometry3d, f32) {
    (
        Isometry3d::new(position + Vec3::Y * 0.08, Quat::from_rotation_x(FRAC_PI_2)),
        radius,
    )
}

const SELECTION_COLOR: Color = Color::WHITE;
const SELECTION_OUTLINE_COLOR: Color = Color::srgba(0.02, 0.03, 0.04, 0.8);
const SELECTION_WIDTH_PX: f32 = 2.5;
const SELECTION_OUTLINE_WIDTH_PX: f32 = 6.0;
/// Enough to lift the mark over uneven ground, yet the unit still stands in front of its ring.
const SELECTION_DEPTH_BIAS: f32 = -0.002;
const SELECTION_MARGIN: f32 = 0.3;
/// How much of each side the corner marks cover.
const SELECTION_CORNER_SHARE: f32 = 0.3;
const MOVE_COLOR: Color = Color::srgb(0.4, 1.0, 0.5);
const ATTACK_COLOR: Color = Color::srgb(1.0, 0.35, 0.2);
const PATROL_COLOR: Color = Color::srgb(0.35, 0.7, 1.0);
const RALLY_COLOR: Color = Color::srgb(1.0, 0.85, 0.3);
const ROUTE_HEIGHT: f32 = 0.15;
const RALLY_FLAG_HEIGHT: f32 = 2.2;

fn marker_color(kind: MarkerKind) -> Color {
    match kind {
        MarkerKind::Move => MOVE_COLOR,
        MarkerKind::Attack => ATTACK_COLOR,
        MarkerKind::Patrol => PATROL_COLOR,
        MarkerKind::Rally => RALLY_COLOR,
    }
}

/// The route a selected group follows draws thicker than other markers.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct RouteGizmos;

const ROUTE_COLOR: Color = Color::srgba(1.0, 1.0, 1.0, 0.85);
const ROUTE_WIDTH_PX: f32 = 5.0;
const ROUTE_DASH: f32 = 1.1;
const ROUTE_GAP: f32 = 0.7;
/// How fast the dashes march towards the destination, in metres a second.
const ROUTE_MARCH_SPEED: f32 = 1.6;
const ROUTE_WAYPOINT_RADIUS: f32 = 0.5;
/// Units whose every destination lies this close to the other's are one group with one route.
const ROUTE_GROUP_RADIUS: f32 = 6.0;

/// Units that were sent the same way, drawn as one route from where they stand on average.
#[derive(Default)]
struct RouteGroup {
    positions: Vec<Vec3>,
    stops: Vec<Vec<Vec3>>,
    patrol_start: Option<Vec3>,
}

impl RouteGroup {
    fn follows(&self, plan: &[Vec3], patrol_start: Option<Vec3>) -> bool {
        let same_patrol = match (self.patrol_start, patrol_start) {
            (None, None) => true,
            (Some(ours), Some(theirs)) => ours.xz().distance(theirs.xz()) < ROUTE_GROUP_RADIUS,
            _ => false,
        };
        same_patrol
            && self.stops.len() == plan.len()
            && self.stops.iter().zip(plan).all(|(stops, stop)| {
                stops
                    .first()
                    .is_some_and(|first| first.xz().distance(stop.xz()) < ROUTE_GROUP_RADIUS)
            })
    }

    fn add(&mut self, position: Vec3, plan: &[Vec3], patrol_start: Option<Vec3>) {
        self.positions.push(position);
        for (step, &stop) in plan.iter().enumerate() {
            if self.stops.len() <= step {
                self.stops.push(Vec::new());
            }
            self.stops[step].push(stop);
        }
        self.patrol_start = self.patrol_start.or(patrol_start);
    }

    fn waypoints(&self) -> Vec<Vec3> {
        std::iter::once(average(&self.positions))
            .chain(self.stops.iter().map(|stops| average(stops)))
            .collect()
    }
}

fn average(points: &[Vec3]) -> Vec3 {
    points.iter().sum::<Vec3>() / points.len().max(1) as f32
}

fn group_routes(units: &Query<(&Transform, &Orders), With<Selected>>) -> Vec<RouteGroup> {
    let mut groups: Vec<RouteGroup> = Vec::new();
    for (transform, orders) in units {
        let planned: Vec<Order> = orders
            .current
            .iter()
            .chain(orders.queued.iter())
            .copied()
            .collect();
        let plan: Vec<Vec3> = planned
            .iter()
            .map(|order| cell_center(order.destination()))
            .collect();
        if plan.is_empty() {
            continue;
        }
        let patrol_start = planned.iter().find_map(|order| match *order {
            Order::Patrol { from, .. } => Some(cell_center(from)),
            _ => None,
        });
        let position = transform.translation;
        match groups
            .iter_mut()
            .find(|group| group.follows(&plan, patrol_start))
        {
            Some(group) => group.add(position, &plan, patrol_start),
            None => {
                let mut group = RouteGroup::default();
                group.add(position, &plan, patrol_start);
                groups.push(group);
            }
        }
    }
    groups
}

/// A dashed line over the ground from `from` to `to`; `march` slides the dashes along it.
fn draw_dashed_leg(
    gizmos: &mut Gizmos<RouteGizmos>,
    landscape: Landscape,
    from: Vec3,
    to: Vec3,
    march: f32,
) {
    let on_ground = |point: Vec2| {
        Vec3::new(
            point.x,
            landscape.height(point.x, point.y).max(0.0) + ROUTE_HEIGHT,
            point.y,
        )
    };
    let (start, end) = (from.xz(), to.xz());
    let length = start.distance(end);
    if length < f32::EPSILON {
        return;
    }
    let period = ROUTE_DASH + ROUTE_GAP;
    let mut dash_start = march.rem_euclid(period) - period;
    while dash_start < length {
        let a = dash_start.max(0.0);
        let b = (dash_start + ROUTE_DASH).min(length);
        if b > a {
            let along = |distance: f32| on_ground(start.lerp(end, distance / length));
            let middle = (a + b) * 0.5;
            gizmos.linestrip([along(a), along(middle), along(b)], ROUTE_COLOR);
        }
        dash_start += period;
    }
}

/// Each group of selected units shows the one route it takes; selected production buildings show their
/// rally flag.
pub fn draw_planned_routes(
    mut gizmos: Gizmos,
    mut routes: Gizmos<RouteGizmos>,
    level: Res<ActiveLevel>,
    time: Res<Time>,
    units: Query<(&Transform, &Orders), With<Selected>>,
    rally_points: Query<(&Transform, &RallyPoint), (With<Selected>, With<Building>)>,
) {
    let landscape = level.0.landscape;
    let march = time.elapsed_secs() * ROUTE_MARCH_SPEED;
    for group in group_routes(&units) {
        let waypoints = group.waypoints();
        for leg in waypoints.windows(2) {
            draw_dashed_leg(&mut routes, landscape, leg[0], leg[1], march);
        }
        for &stop in &waypoints[1..] {
            let ground = stop.with_y(landscape.height(stop.x, stop.z).max(0.0));
            let (isometry, radius) = ground_circle(ground, ROUTE_WAYPOINT_RADIUS);
            routes.circle(isometry, radius, ROUTE_COLOR);
        }
        if let (Some(start), Some(&last)) = (group.patrol_start, waypoints.last()) {
            draw_dashed_leg(&mut routes, landscape, last, start, march);
        }
    }
    let lifted = |cell: IVec2| cell_center(cell) + Vec3::Y * ROUTE_HEIGHT;
    for (transform, rally) in &rally_points {
        let flag = lifted(rally.0);
        gizmos.line(
            transform.translation + Vec3::Y * ROUTE_HEIGHT,
            flag,
            RALLY_COLOR.with_alpha(0.6),
        );
        gizmos.line(flag, flag + Vec3::Y * RALLY_FLAG_HEIGHT, RALLY_COLOR);
        let (isometry, radius) = ground_circle(flag, 0.6);
        gizmos.circle(isometry, radius, RALLY_COLOR);
    }
}

const WEAPON_RANGE_COLOR: Color = Color::srgba(1.0, 0.35, 0.2, 0.55);
const WEAPON_RANGE_SEGMENTS: usize = 96;
const WEAPON_RANGE_LIFT: f32 = 0.2;

/// Selected defensive structures outline how far they shoot, following the hills.
pub fn draw_weapon_ranges(
    mut gizmos: Gizmos,
    view: LocalView,
    level: Res<ActiveLevel>,
    defenses: Query<(&Transform, &Weapon, &Team), (With<Selected>, With<Building>)>,
) {
    let landscape = level.0.landscape;
    for (transform, weapon, &team) in &defenses {
        let center = transform.translation;
        if !view.reveals(team, center) {
            continue;
        }
        let rim = (0..=WEAPON_RANGE_SEGMENTS).map(|segment| {
            let angle = segment as f32 / WEAPON_RANGE_SEGMENTS as f32 * TAU;
            let x = center.x + angle.cos() * weapon.spec.range;
            let z = center.z + angle.sin() * weapon.spec.range;
            Vec3::new(x, landscape.height(x, z) + WEAPON_RANGE_LIFT, z)
        });
        gizmos.linestrip(rim, WEAPON_RANGE_COLOR);
    }
}

/// Gold rank chevrons stacked just left of the health bar.
fn draw_chevrons(
    bars: &mut Gizmos<HealthBarGizmos>,
    bar_start: Vec3,
    screen_right: Vec3,
    rank: Rank,
) {
    for chevron in 0..rank.chevrons() {
        let tip = bar_start + Vec3::Y * (0.12 + chevron as f32 * CHEVRON_SPACING);
        let wing = screen_right * CHEVRON_HALF_WIDTH - Vec3::Y * CHEVRON_HALF_WIDTH;
        bars.line(
            tip - screen_right * CHEVRON_HALF_WIDTH * 2.0 + wing,
            tip,
            RANK_COLOR,
        );
        bars.line(tip, tip + wing, RANK_COLOR);
    }
}

/// A square on the ground around a selected structure, drawn only at its corners.
fn draw_corner_brackets<Group: GizmoConfigGroup>(
    gizmos: &mut Gizmos<Group>,
    color: Color,
    center: Vec3,
    half_side: f32,
) {
    let lifted = center + Vec3::Y * 0.08;
    let arm = half_side * 2.0 * SELECTION_CORNER_SHARE;
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = lifted + Vec3::new(sx * half_side, 0.0, sz * half_side);
        gizmos.line(corner, corner - Vec3::X * sx * arm, color);
        gizmos.line(corner, corner - Vec3::Z * sz * arm, color);
    }
}

pub fn draw_overlays(
    mut gizmos: Gizmos,
    mut bars: Gizmos<HealthBarGizmos>,
    (mut frames, mut marks, mut outlines): (
        Gizmos<HealthFrameGizmos>,
        Gizmos<SelectionGizmos>,
        Gizmos<SelectionOutlineGizmos>,
    ),
    settings: Res<GameSettings>,
    colors: Res<SideColors>,
    view: LocalView,
    time: Res<Time>,
    mut marker: ResMut<OrderMarker>,
    cameras: Query<&GlobalTransform, With<RtsCamera>>,
    entities: Query<
        (
            &Transform,
            &Health,
            &BodyRadius,
            &Team,
            Option<&Harvester>,
            Option<&Veterancy>,
            Has<Selected>,
            Has<Building>,
        ),
        Without<crate::sim::transport::Embarked>,
    >,
) {
    let Ok(camera) = cameras.single() else { return };
    let screen_right = camera.right().as_vec3();

    for (transform, health, radius, &team, harvester, veterancy, selected, is_building) in &entities
    {
        if !view.reveals(team, transform.translation) {
            continue;
        }
        let damaged = health.current < health.max;
        if selected {
            let reach = radius.0 + SELECTION_MARGIN;
            if is_building {
                let center = transform.translation;
                draw_corner_brackets(&mut outlines, SELECTION_OUTLINE_COLOR, center, reach);
                draw_corner_brackets(&mut marks, SELECTION_COLOR, center, reach);
            } else {
                let (ring, reach) = ground_circle(transform.translation, reach);
                outlines.circle(ring, reach, SELECTION_OUTLINE_COLOR);
                marks.circle(ring, reach, SELECTION_COLOR);
            }
        }
        let half_width = (radius.0 * 0.9).clamp(0.6, 3.0);
        let bar_span = screen_right * half_width * 2.0;
        if let Some(harvester) = harvester.filter(|_| team == view.team() || selected) {
            let cargo_left =
                transform.translation + Vec3::Y * CARGO_BAR_HEIGHT - screen_right * half_width;
            let cargo = (harvester.cargo as f32 / HARVESTER_CAPACITY as f32).clamp(0.0, 1.0);
            let cargo_end = cargo_left + bar_span * cargo;
            if cargo > 0.0 {
                bars.line(cargo_left, cargo_end, CARGO_COLOR);
            }
            if cargo < 1.0 {
                bars.line(cargo_end, cargo_left + bar_span, EMPTY_CARGO_COLOR);
            }
        }
        let show_health = match settings.health_bars {
            HealthBars::Always => true,
            HealthBars::DamagedOrSelected => selected || damaged,
            HealthBars::SelectedOnly => selected,
        };
        if !show_health {
            continue;
        }
        let height = if is_building {
            HEALTH_BAR_HEIGHT_BUILDING
        } else {
            HEALTH_BAR_HEIGHT_UNIT
        };
        let left = transform.translation + Vec3::Y * height - screen_right * half_width;
        let full = bar_span;
        let fraction = health.fraction();
        let bar_color = match fraction {
            f if f > 0.6 => Color::srgb(0.25, 0.9, 0.3),
            f if f > 0.3 => Color::srgb(0.95, 0.8, 0.2),
            _ => Color::srgb(0.95, 0.25, 0.2),
        };
        let overhang = screen_right * HEALTH_FRAME_OVERHANG;
        frames.line(left - overhang, left + full + overhang, colors.ui_of(team));
        let health_end = left + full * fraction;
        if fraction > 0.0 {
            bars.line(left, health_end, bar_color);
        }
        if fraction < 1.0 {
            bars.line(health_end, left + full, LOST_HEALTH_COLOR);
        }
        let rank = veterancy.map_or(Rank::Recruit, |veterancy| veterancy.rank);
        draw_chevrons(&mut bars, left - screen_right * 0.35, screen_right, rank);
    }

    if marker.remaining_secs > 0.0 {
        marker.remaining_secs -= time.delta_secs();
        let color = marker_color(marker.kind);
        let (isometry, radius) = ground_circle(marker.position, 0.4 + marker.remaining_secs * 1.5);
        gizmos.circle(isometry, radius, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRIDGE: Vec3 = Vec3::new(20.0, 0.0, 20.0);

    #[test]
    fn squads_bound_for_the_same_stops_share_one_route() {
        let mut group = RouteGroup::default();
        group.add(Vec3::ZERO, &[BRIDGE, BRIDGE + Vec3::X * 30.0], None);
        assert!(group.follows(&[BRIDGE + Vec3::X, BRIDGE + Vec3::X * 31.0], None));
    }

    #[test]
    fn squads_parting_after_a_shared_stop_keep_their_own_routes() {
        let mut group = RouteGroup::default();
        group.add(Vec3::ZERO, &[BRIDGE, BRIDGE + Vec3::X * 30.0], None);
        assert!(!group.follows(&[BRIDGE, BRIDGE - Vec3::X * 30.0], None));
        assert!(!group.follows(&[BRIDGE], None));
        assert!(!group.follows(&[BRIDGE, BRIDGE + Vec3::X * 30.0], Some(Vec3::ZERO)));
    }
}
