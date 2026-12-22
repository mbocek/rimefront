use bevy::asset::RenderAssetUsages;
use bevy::picking::pointer::{PointerId, PointerLocation};
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;

use super::*;

/// A battle scene behind the menu, drawn by assets/shaders/frozen_window.wesl.
const BACKDROP_IMAGE: &str = "ui/menu_backdrop.jpg";
const GLASS_CELLS: UVec2 = UVec2::new(64, 36);
/// How far the pointer warms the glass, as a part of the window's height.
const WARM_REACH: f32 = 0.13;
const SECONDS_TO_REFREEZE: f32 = 3.5;
/// How much of the way to its new place the view moves in a second, as an exponential rate.
const POINTER_FOLLOW_RATE: f32 = 3.0;
const FREEZE_OVER_RATE: f32 = 3.5;

pub use uniforms::WindowView;

mod uniforms {
    // The ShaderType derive emits per-field `check` helpers that rustc reports as unused.
    #![allow(dead_code)]
    use bevy::prelude::*;
    use bevy::render::render_resource::ShaderType;

    /// Same layout as `WindowView` in assets/shaders/frozen_window.wesl.
    #[derive(Clone, Copy, Debug, Default, Reflect, ShaderType)]
    pub struct WindowView {
        /// From -1 to 1 across the window, eased so the scene glides after the pointer.
        pub pointer: Vec2,
        pub seconds: f32,
        /// 0 with rime only along the edges, 1 with the whole window under it.
        pub frozen_over: f32,
    }
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct FrozenWindow {
    #[uniform(0)]
    view: WindowView,
    #[texture(1)]
    #[sampler(2)]
    scene: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    warmth: Handle<Image>,
}

impl UiMaterial for FrozenWindow {
    fn fragment_shader() -> ShaderRef {
        "shaders/frozen_window.wesl".into()
    }
}

/// Where the pointer has lately warmed the glass, from 0 to 1 a cell.
#[derive(Component)]
pub struct WarmGlass {
    cells: Vec<f32>,
    pointer: Option<Vec2>,
}

impl WarmGlass {
    fn cold() -> Self {
        Self {
            cells: vec![0.0; GLASS_CELLS.element_product() as usize],
            pointer: None,
        }
    }

    fn refreeze(&mut self, secs: f32) {
        for warmth in &mut self.cells {
            *warmth = (*warmth - secs / SECONDS_TO_REFREEZE).max(0.0);
        }
    }

    /// Warms the glass along the pointer's way to `pointer`, both in parts of the window; a pointer that rests
    /// lets the glass freeze again.
    fn follow(&mut self, pointer: Option<Vec2>, aspect: f32) {
        let before = std::mem::replace(&mut self.pointer, pointer);
        let (Some(from), Some(to)) = (before, pointer) else {
            return;
        };
        if from == to {
            return;
        }
        let square = Vec2::new(aspect, 1.0);
        let way = Segment2d::new(from * square, to * square);
        for (index, warmth) in self.cells.iter_mut().enumerate() {
            let cell = UVec2::new(index as u32 % GLASS_CELLS.x, index as u32 / GLASS_CELLS.x);
            let middle = (cell.as_vec2() + 0.5) / GLASS_CELLS.as_vec2() * square;
            let distance = way.closest_point(middle).distance(middle);
            *warmth = warmth.max(1.0 - distance / WARM_REACH);
        }
    }

    fn pixels(&self) -> Vec<u8> {
        self.cells
            .iter()
            .map(|warmth| (warmth * 255.0) as u8)
            .collect()
    }
}

pub(super) fn spawn_frozen_window(
    commands: &mut Commands,
    asset_server: &AssetServer,
    images: &mut Assets<Image>,
    windows: &mut Assets<FrozenWindow>,
) {
    let glass = WarmGlass::cold();
    let warmth = images.add(Image::new(
        Extent3d {
            width: GLASS_CELLS.x,
            height: GLASS_CELLS.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        glass.pixels(),
        TextureFormat::R8Unorm,
        RenderAssetUsages::default(),
    ));
    commands.spawn((
        DespawnOnExit(GameState::MainMenu),
        MaterialNode(windows.add(FrozenWindow {
            view: WindowView::default(),
            scene: asset_server.load(BACKDROP_IMAGE),
            warmth,
        })),
        glass,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        GlobalZIndex(-1),
    ));
}

/// Lets the snow fall, the scene glide after the pointer and the rime melt and grow back.
pub fn run_frozen_window(
    time: Res<Time<Real>>,
    menu: Option<Res<MainMenu>>,
    pointers: Query<(&PointerId, &PointerLocation)>,
    mut images: ResMut<Assets<Image>>,
    mut windows: ResMut<Assets<FrozenWindow>>,
    mut panes: Query<(&mut WarmGlass, &MaterialNode<FrozenWindow>, &ComputedNode)>,
) {
    let Some(menu) = menu else { return };
    let secs = time.delta_secs();
    for (mut glass, material, node) in &mut panes {
        let Some(mut window) = windows.get_mut(&material.0) else {
            continue;
        };
        let size = node.size() * node.inverse_scale_factor();
        if size.min_element() <= 0.0 {
            continue;
        }
        let pointer = pointers
            .iter()
            .find(|(id, _)| id.is_mouse())
            .and_then(|(_, at)| at.location())
            .map(|location| location.position / size);
        glass.refreeze(secs);
        glass.follow(pointer, size.x / size.y);
        if let Some(mut warmth) = images.get_mut(&window.warmth) {
            warmth.data = Some(glass.pixels());
        }

        let view = &mut window.view;
        let looked_at = pointer.map_or(Vec2::ZERO, |at| {
            (at * 2.0 - 1.0).clamp(Vec2::NEG_ONE, Vec2::ONE)
        });
        view.pointer
            .smooth_nudge(&looked_at, POINTER_FOLLOW_RATE, secs);
        let frozen_over = if menu.screen == Screen::Hub { 0.0 } else { 1.0 };
        view.frozen_over
            .smooth_nudge(&frozen_over, FREEZE_OVER_RATE, secs);
        view.seconds = time.elapsed_secs_wrapped();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: f32 = 16.0 / 9.0;

    fn warmth_at(glass: &WarmGlass, at: Vec2) -> f32 {
        let cell = (at * GLASS_CELLS.as_vec2()).as_uvec2();
        glass.cells[(cell.y * GLASS_CELLS.x + cell.x) as usize]
    }

    #[test]
    fn a_fast_pointer_melts_the_whole_way_it_took() {
        let mut glass = WarmGlass::cold();
        glass.follow(Some(Vec2::new(0.1, 0.5)), WIDE);
        glass.follow(Some(Vec2::new(0.9, 0.5)), WIDE);
        assert!(warmth_at(&glass, Vec2::new(0.5, 0.5)) > 0.8);
        assert_eq!(warmth_at(&glass, Vec2::new(0.5, 0.9)), 0.0);
    }

    #[test]
    fn the_glass_freezes_again_under_a_resting_pointer() {
        let mut glass = WarmGlass::cold();
        let resting = Some(Vec2::splat(0.5));
        glass.follow(Some(Vec2::splat(0.4)), WIDE);
        glass.follow(resting, WIDE);
        glass.refreeze(SECONDS_TO_REFREEZE);
        glass.follow(resting, WIDE);
        assert_eq!(warmth_at(&glass, Vec2::splat(0.5)), 0.0);
    }
}
