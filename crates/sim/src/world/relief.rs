use std::cell::RefCell;
use std::sync::Arc;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::world::map::{
    CELL_SIZE, MapBounds, crystal_fields, map_bounds, near_base, opposite_cell,
};
use crate::world::terrain::{
    Landscape, distance_to_bases_cells, distance_to_roads, fractal_noise, nearest_point_on_roads,
    smoothstep,
};

/// Whether hills that hide, block and give an advantage rise from a level's land.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Relief {
    #[default]
    Gentle,
    Hilly,
}

impl Relief {
    pub const ALL: [Relief; 2] = [Relief::Gentle, Relief::Hilly];
}

/// The height of one cell set by hand in the map editor, in metres above the level ground.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct HeightEdit {
    pub cell: IVec2,
    pub metres: f32,
}

pub const HIGHEST_HILL: f32 = 12.0;
/// The steepest climb between neighbouring cells a unit can still make.
const STEEPEST_CLIMB: f32 = 1.3;
/// The largest step between neighbouring cells a structure can still stand across.
const LEVEL_ENOUGH_TO_BUILD: f32 = 0.6;

const GENERATED_HILL_HEIGHT: f32 = 6.0;
const RAMP_CLIMB: f32 = 1.0;
const HILL_FREQUENCY: f32 = 0.075;
const HILL_THRESHOLD: f32 = -0.08;
const HILL_EDGE: f32 = 0.16;
const HILLS_SALT: u32 = 0x4111;
const RAMP_FREQUENCY: f32 = 0.09;
const RAMPS_SALT: u32 = 0x7a3b;

const EYE_HEIGHT: f32 = 2.0;
const BODY_HEIGHT: f32 = 1.0;

const ADVANTAGE_PER_METRE: f32 = 0.04;
const MOST_ADVANTAGE: f32 = 0.25;

/// How much farther something sees or shoots from `metres` above.
pub fn high_ground_factor(metres: f32) -> f32 {
    1.0 + (metres * ADVANTAGE_PER_METRE).clamp(0.0, MOST_ADVANTAGE)
}

/// How well a cell can be walked and built on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Footing {
    #[default]
    Level,
    Slope,
    Cliff,
}

/// Heights by cell over the level's map. The rules read them cell by cell, which keeps both halves of a
/// mirrored map exactly alike; the ground units stand on is the smooth surface through them.
#[derive(Clone, PartialEq, Debug)]
pub struct HeightGrid {
    bounds: MapBounds,
    /// Without the edits, so painting a height never moves the forests the generator plants.
    generated: Vec<f32>,
    heights: Vec<f32>,
}

// Kept per thread like the terrain shape; `None` is land without hills, where every rule stays flat.
thread_local! {
    static ACTIVE_RELIEF: RefCell<Option<Arc<HeightGrid>>> = const { RefCell::new(None) };
}

pub fn active_relief() -> Option<Arc<HeightGrid>> {
    ACTIVE_RELIEF.with_borrow(Clone::clone)
}

pub(crate) fn set_active_relief(relief: Option<Arc<HeightGrid>>) {
    ACTIVE_RELIEF.set(relief);
}

/// The hills' share of the ground height at a point in metres.
pub fn relief_height(position: Vec2) -> f32 {
    ACTIVE_RELIEF.with_borrow(|relief| relief.as_ref().map_or(0.0, |grid| grid.surface(position)))
}

/// Raises the hills of a level whose map bounds and terrain shape are already active. `crystals` are the
/// cells painted with crystal, which stay in reach of the roads like the generated fields.
pub fn shape_relief(
    relief: Relief,
    landscape: Landscape,
    seed: u64,
    crystals: impl Iterator<Item = IVec2>,
    edits: &[HeightEdit],
) {
    let hilly = relief == Relief::Hilly && landscape.is_mirrored();
    if !hilly && edits.is_empty() {
        set_active_relief(None);
        return;
    }
    let bounds = map_bounds();
    let generated = if hilly {
        generated_hills(landscape, seed, crystals)
    } else {
        vec![0.0; bounds.area()]
    };
    let mut grid = HeightGrid {
        bounds,
        heights: generated.clone(),
        generated,
    };
    for edit in edits {
        grid.set(edit.cell, edit.metres);
    }
    set_active_relief(Some(Arc::new(grid)));
}

/// Sets heights on the active land without generating its hills again.
pub fn change_heights(edits: &[HeightEdit]) {
    let bounds = map_bounds();
    let mut land = active_relief().unwrap_or_else(|| {
        Arc::new(HeightGrid {
            bounds,
            generated: vec![0.0; bounds.area()],
            heights: vec![0.0; bounds.area()],
        })
    });
    let grid = Arc::make_mut(&mut land);
    for edit in edits {
        grid.set(edit.cell, edit.metres);
    }
    set_active_relief(Some(land));
}

fn generated_hills(
    landscape: Landscape,
    seed: u64,
    crystals: impl Iterator<Item = IVec2>,
) -> Vec<f32> {
    let bounds = map_bounds();
    let seed = (seed ^ (seed >> 32)) as u32;
    let open = OpenGround::of(landscape, crystals);
    let twins = |cell: IVec2| [cell, opposite_cell(cell)];
    let noise_of_twins = |cell: IVec2, frequency: f32, salt: u32| {
        let [here, there] =
            twins(cell).map(|c| fractal_noise(c.as_vec2() * frequency, 2, seed ^ salt));
        (here + there) * std::f32::consts::FRAC_1_SQRT_2
    };
    let mut heights: Vec<f32> = bounds
        .cells()
        .map(|cell| {
            let noise = noise_of_twins(cell, HILL_FREQUENCY, HILLS_SALT);
            let hill = smoothstep(HILL_THRESHOLD, HILL_THRESHOLD + HILL_EDGE, noise);
            let [here, there] = twins(cell).map(|c| open.hills_allowed(c));
            GENERATED_HILL_HEIGHT * hill * here.min(there)
        })
        .collect();
    let ramps: Vec<bool> = bounds
        .cells()
        .map(|cell| noise_of_twins(cell, RAMP_FREQUENCY, RAMPS_SALT) > 0.0)
        .collect();
    wear_down_ramps(bounds, &mut heights, &ramps);
    heights
}

/// Lowers the cells of the ramps until each can be climbed from its lowest neighbour.
fn wear_down_ramps(bounds: MapBounds, heights: &mut Vec<f32>, ramps: &[bool]) {
    loop {
        let before = heights.clone();
        for (index, cell) in bounds.cells().enumerate() {
            if !ramps[index] {
                continue;
            }
            let lowest_neighbour = neighbours(bounds, cell)
                .map(|next| before[next])
                .fold(f32::MAX, f32::min);
            heights[index] = before[index].min(lowest_neighbour + RAMP_CLIMB);
        }
        if *heights == before {
            return;
        }
    }
}

/// Leaves out the last row and column, which no one may use and which have no twin: counting them would make
/// one edge of the map steeper than the other.
fn neighbours(bounds: MapBounds, cell: IVec2) -> impl Iterator<Item = usize> {
    [IVec2::X, IVec2::Y, -IVec2::X, -IVec2::Y]
        .into_iter()
        .map(move |step| cell + step)
        .filter(move |&next| bounds.contains(opposite_cell(next)))
        .filter_map(move |next| bounds.index(next))
}

/// The ground hills keep clear of: bases, water, crystal, the roads and a lane from each crystal to a road,
/// so every base and field can always be reached.
struct OpenGround {
    landscape: Landscape,
    lanes: Vec<Vec<Vec2>>,
    crystals: Vec<(Vec2, f32)>,
}

impl OpenGround {
    fn of(landscape: Landscape, painted: impl Iterator<Item = IVec2>) -> Self {
        let crystals: Vec<(Vec2, f32)> = crystal_fields()
            .into_iter()
            .map(|field| (field.center, field.radius + 2.0))
            .chain(painted.map(|cell| (cell, 1.0)))
            .map(|(cell, radius)| (cell_middle(cell), radius * CELL_SIZE))
            .collect();
        let mut lanes = landscape.roads();
        let to_the_road: Vec<Vec<Vec2>> = crystals
            .iter()
            .filter_map(|&(middle, _)| {
                nearest_point_on_roads(middle, &lanes)
                    .filter(|road| road.distance(middle) > CELL_SIZE)
                    .map(|road| vec![middle, road])
            })
            .collect();
        lanes.extend(to_the_road);
        Self {
            landscape,
            lanes,
            crystals,
        }
    }

    /// 0 where the ground stays level, 1 where hills may rise in full.
    fn hills_allowed(&self, cell: IVec2) -> f32 {
        let middle = cell_middle(cell);
        let (column, row) = (cell.x as f32 + 0.5, cell.y as f32 + 0.5);
        let away_from_bases = smoothstep(10.0, 12.0, distance_to_bases_cells(column, row));
        let away_from_water = smoothstep(2.5, 4.5, self.landscape.distance_to_water(column, row));
        let away_from_lanes = smoothstep(3.5, 7.0, distance_to_roads(middle, &self.lanes));
        let away_from_crystals = self
            .crystals
            .iter()
            .map(|&(crystal, radius)| smoothstep(radius, radius + 4.0, crystal.distance(middle)))
            .fold(1.0, f32::min);
        away_from_bases
            .min(away_from_water)
            .min(away_from_lanes)
            .min(away_from_crystals)
    }
}

fn cell_middle(cell: IVec2) -> Vec2 {
    (cell.as_vec2() + 0.5) * CELL_SIZE
}

fn cell_under(position: Vec2) -> IVec2 {
    (position / CELL_SIZE).floor().as_ivec2()
}

/// Bases need level ground, and the bed of a river or lake follows its water.
pub fn may_change_height(landscape: Landscape, cell: IVec2) -> bool {
    map_bounds().contains(cell)
        && !near_base(cell)
        && landscape.water_depth(cell.x as f32 + 0.5, cell.y as f32 + 0.5) == 0.0
}

impl HeightGrid {
    /// Ground past the map's edge runs on at the height of the edge.
    pub fn at(&self, cell: IVec2) -> f32 {
        self.bounds
            .index(self.bounds.clamp(cell))
            .map_or(0.0, |index| self.heights[index])
    }

    pub fn under(&self, position: Vec3) -> f32 {
        self.at(cell_under(position.xz()))
    }

    fn set(&mut self, cell: IVec2, metres: f32) {
        if let Some(index) = self.bounds.index(cell) {
            self.heights[index] = metres.clamp(0.0, HIGHEST_HILL);
        }
    }

    /// The smooth surface through the cells' heights: a quadratic B-spline, which has no creases.
    fn surface(&self, position: Vec2) -> f32 {
        let in_cells = position / CELL_SIZE - 0.5;
        let nearest = in_cells.round();
        let offset = in_cells - nearest;
        let weights = |t: f32| {
            [
                0.5 * (0.5 - t) * (0.5 - t),
                0.75 - t * t,
                0.5 * (0.5 + t) * (0.5 + t),
            ]
        };
        let (across, down) = (weights(offset.x), weights(offset.y));
        let nearest = nearest.as_ivec2();
        let mut height = 0.0;
        for (dy, row_weight) in (-1..=1).zip(down) {
            for (dx, column_weight) in (-1..=1).zip(across) {
                height += row_weight * column_weight * self.at(nearest + IVec2::new(dx, dy));
            }
        }
        height
    }

    pub fn footing(&self, cell: IVec2) -> Footing {
        self.footing_among(&self.heights, cell)
    }

    /// The footing before any height was edited, which the generator plants forests by.
    pub fn generated_footing(&self, cell: IVec2) -> Footing {
        self.footing_among(&self.generated, cell)
    }

    fn footing_among(&self, heights: &[f32], cell: IVec2) -> Footing {
        let Some(here) = self.bounds.index(cell).map(|index| heights[index]) else {
            return Footing::Level;
        };
        let largest_step = neighbours(self.bounds, cell)
            .map(|next| (heights[next] - here).abs())
            .fold(0.0, f32::max);
        if largest_step > STEEPEST_CLIMB {
            Footing::Cliff
        } else if largest_step > LEVEL_ENOUGH_TO_BUILD {
            Footing::Slope
        } else {
            Footing::Level
        }
    }

    /// Whether no hill rises above the straight line between two points this high above their ground.
    pub fn clear_line(&self, from: Vec3, above_from: f32, to: Vec3, above_to: f32) -> bool {
        let (first, last) = (cell_under(from.xz()), cell_under(to.xz()));
        let (start, end) = (self.at(first) + above_from, self.at(last) + above_to);
        let steps = (from.xz().distance(to.xz()) / (CELL_SIZE * 0.5)).ceil() as i32;
        (1..steps).all(|step| {
            let along = step as f32 / steps as f32;
            let cell = cell_under(from.xz().lerp(to.xz(), along));
            cell == first || cell == last || self.at(cell) <= start + (end - start) * along
        })
    }

    /// The offsets from `center`, row by row, of the cells within `reach` cells whose ground an eye standing
    /// there sees over the hills between. Each ring takes the horizon of the ring inside it, so the cost
    /// follows the cells in reach and not the lines to them.
    pub fn seen_from(&self, center: IVec2, reach: i32) -> SeenCells {
        let side = 2 * reach + 1;
        let index = |offset: IVec2| ((offset.y + reach) * side + offset.x + reach) as usize;
        let mut horizon = vec![f32::MIN; (side * side) as usize];
        let mut seen = vec![true; (side * side) as usize];
        let eye = self.at(center) + EYE_HEIGHT;
        for ring in 1..=reach {
            for offset in ring_offsets(ring) {
                let towards_the_eye = (offset.as_vec2() * ((ring - 1) as f32 / ring as f32))
                    .round()
                    .as_ivec2();
                let hidden_below = horizon[index(towards_the_eye)];
                let ground = self.at(center + offset);
                let distance = offset.as_vec2().length();
                seen[index(offset)] = (ground + BODY_HEIGHT - eye) / distance >= hidden_below;
                horizon[index(offset)] = hidden_below.max((ground - eye) / distance);
            }
        }
        SeenCells { reach, seen }
    }
}

fn ring_offsets(ring: i32) -> impl Iterator<Item = IVec2> {
    (-ring..=ring).flat_map(move |y| {
        let step = if y.abs() == ring { 1 } else { 2 * ring };
        (-ring..=ring)
            .step_by(step as usize)
            .map(move |x| IVec2::new(x, y))
    })
}

pub struct SeenCells {
    reach: i32,
    seen: Vec<bool>,
}

impl SeenCells {
    pub fn contains(&self, offset: IVec2) -> bool {
        let side = 2 * self.reach + 1;
        self.seen[((offset.y + self.reach) * side + offset.x + self.reach) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::{MapSize, cell_center, set_map_size};
    use crate::world::terrain::set_terrain_seed;

    const MIDDLE: IVec2 = IVec2::new(32, 32);

    fn land_with(edits: &[HeightEdit]) -> Arc<HeightGrid> {
        set_map_size(MapSize::Standard);
        shape_relief(Relief::Gentle, Landscape::Plains, 0, [].into_iter(), edits);
        active_relief().unwrap()
    }

    /// A wall of a hill two cells thick from north to south, `metres` high.
    fn ridge(metres: f32) -> Vec<HeightEdit> {
        (24..=40)
            .flat_map(|y| {
                [32, 33].map(|x| HeightEdit {
                    cell: IVec2::new(x, y),
                    metres,
                })
            })
            .collect()
    }

    #[test]
    fn land_without_hills_or_edits_has_no_relief() {
        shape_relief(Relief::Gentle, Landscape::River, 5, [].into_iter(), &[]);
        assert!(active_relief().is_none());
        assert_eq!(relief_height(Vec2::splat(40.0)), 0.0);
    }

    #[test]
    fn a_ridge_hides_what_lies_behind_it_and_shows_its_near_side() {
        let land = land_with(&ridge(5.0));
        let seen = land.seen_from(MIDDLE - IVec2::X * 4, 8);
        assert!(seen.contains(IVec2::new(3, 0)));
        assert!(seen.contains(IVec2::new(4, 0)));
        assert!(!seen.contains(IVec2::new(7, 0)));
        assert!(seen.contains(IVec2::new(-7, 0)));
    }

    #[test]
    fn from_the_top_of_a_ridge_both_sides_are_seen() {
        let land = land_with(&ridge(5.0));
        let seen = land.seen_from(MIDDLE, 8);
        assert!(seen.contains(IVec2::new(-8, 0)));
        assert!(seen.contains(IVec2::new(8, 0)));
    }

    #[test]
    fn sight_is_the_same_in_every_direction() {
        let land = land_with(&ridge(5.0));
        let west = land.seen_from(IVec2::new(27, 32), 9);
        let east = land.seen_from(IVec2::new(38, 32), 9);
        for offset in (1..=9).flat_map(ring_offsets) {
            assert_eq!(west.contains(offset), east.contains(-offset), "{offset}");
        }
    }

    #[test]
    fn a_line_over_a_ridge_is_blocked_and_along_it_is_clear() {
        let land = land_with(&ridge(4.0));
        let (west, east) = (
            cell_center(MIDDLE - IVec2::X * 4),
            cell_center(MIDDLE + IVec2::X * 5),
        );
        assert!(!land.clear_line(west, 1.5, east, 1.5));
        assert!(land.clear_line(west, 1.5, west + Vec3::Z * 12.0, 1.5));
        assert!(land.clear_line(cell_center(MIDDLE), 1.5, east, 1.5));
    }

    #[test]
    fn a_low_rise_hides_nothing() {
        let land = land_with(&ridge(1.0));
        let west = cell_center(MIDDLE - IVec2::X * 4);
        assert!(land.clear_line(west, 1.5, west + Vec3::X * 18.0, 1.5));
    }

    #[test]
    fn steep_steps_are_cliffs_and_gentle_ones_are_climbed() {
        let land = land_with(&ridge(5.0));
        assert_eq!(land.footing(MIDDLE), Footing::Cliff);
        assert_eq!(land.footing(MIDDLE - IVec2::X), Footing::Cliff);
        assert_eq!(land.footing(MIDDLE - IVec2::X * 2), Footing::Level);
        assert_eq!(land.generated_footing(MIDDLE), Footing::Level);
        let slope = land_with(&ridge(1.0));
        assert_eq!(slope.footing(MIDDLE), Footing::Slope);
    }

    #[test]
    fn generated_hills_are_mirrored_and_leave_the_bases_level() {
        for size in [MapSize::Standard, MapSize::Large] {
            for seed in 0..12 {
                for landscape in Landscape::MIRRORED {
                    set_map_size(size);
                    set_terrain_seed(Some(seed));
                    shape_relief(Relief::Hilly, landscape, seed, [].into_iter(), &[]);
                    let land = active_relief().unwrap();
                    for cell in map_bounds().cells() {
                        let twin = opposite_cell(cell);
                        if map_bounds().contains(twin) {
                            assert_eq!(land.at(cell), land.at(twin), "seed {seed} {cell}");
                        }
                        if near_base(cell) {
                            assert_eq!(land.at(cell), 0.0, "seed {seed} {cell}");
                        }
                    }
                }
            }
        }
        set_terrain_seed(None);
        set_active_relief(None);
    }
}
