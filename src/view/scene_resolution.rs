use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use crate::app::match_flow::{GameState, Persistent};
use crate::app::settings::GameSettings;
use crate::view::camera::RtsCamera;

/// Shows the picture of the battlefield and draws the interface over it at the screen's own resolution.
#[derive(Component)]
pub struct ScreenCamera;

/// The battlefield as the game camera drew it, stretched over the screen.
#[derive(Component)]
pub struct ScenePicture;

/// Apart from the battlefield's layer, or the screen's camera would draw its health bars a second time.
const SCREEN_LAYER: RenderLayers = RenderLayers::layer(1);

pub fn spawn_screen(mut commands: Commands) {
    commands.spawn((
        Persistent,
        ScreenCamera,
        Camera2d,
        Camera {
            order: 1,
            ..default()
        },
        Msaa::Off,
        IsDefaultUiCamera,
        SCREEN_LAYER,
    ));
    commands.spawn((
        Persistent,
        ScenePicture,
        Sprite::default(),
        Pickable::IGNORE,
        SCREEN_LAYER,
    ));
}

fn scene_pixels(screen_pixels: UVec2, scale: f32) -> UVec2 {
    (screen_pixels.as_vec2() * scale)
        .round()
        .as_uvec2()
        .max(UVec2::ONE)
}

/// The picture has fewer pixels than the screen but the same logical size, so the pointer and everything
/// placed over the battlefield need no conversion.
pub fn fit_scene_to_screen(
    mut commands: Commands,
    settings: Res<GameSettings>,
    mut images: ResMut<Assets<Image>>,
    screens: Query<&Camera, With<ScreenCamera>>,
    scenes: Query<Entity, With<RtsCamera>>,
    mut pictures: Query<&mut Sprite, With<ScenePicture>>,
    mut fitted: Local<Option<(UVec2, f32)>>,
) {
    let (Ok(screen), Ok(scene), Ok(mut picture)) =
        (screens.single(), scenes.single(), pictures.single_mut())
    else {
        return;
    };
    let (Some(screen_pixels), Some(screen_scale)) = (
        screen.physical_target_size(),
        screen.target_scaling_factor(),
    ) else {
        return;
    };
    // A minimized window has no pixels.
    if screen_pixels.min_element() == 0 {
        return;
    }
    let scale = settings.scene_resolution.scale(screen_scale);
    let pixels = scene_pixels(screen_pixels, scale);
    let wanted = (pixels, screen_scale * scale);
    if *fitted == Some(wanted) {
        return;
    }
    *fitted = Some(wanted);
    let image = images.add(Image::new_target_texture(
        pixels.x,
        pixels.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    commands
        .entity(scene)
        .insert(RenderTarget::Image(ImageRenderTarget {
            handle: image.clone(),
            scale_factor: screen_scale * scale,
        }));
    picture.image = image;
    picture.custom_size = Some(screen_pixels.as_vec2() / screen_scale);
}

/// The main menu covers the whole screen, so the battlefield behind it need not be drawn.
pub fn rest_scene_behind_main_menu(
    state: Res<State<GameState>>,
    mut scenes: Query<&mut Camera, With<RtsCamera>>,
    mut pictures: Query<&mut Visibility, With<ScenePicture>>,
) {
    if !state.is_changed() {
        return;
    }
    let shown = !matches!(state.get(), GameState::Booting | GameState::MainMenu);
    for mut camera in &mut scenes {
        camera.is_active = shown;
    }
    for mut visibility in &mut pictures {
        *visibility = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::settings::SceneResolution;

    #[test]
    fn only_dense_screens_get_fewer_pixels_on_their_own() {
        assert_eq!(SceneResolution::Automatic.scale(1.0), 1.0);
        assert_eq!(SceneResolution::Automatic.scale(2.0), 0.7);
        assert_eq!(SceneResolution::Full.scale(2.0), 1.0);
        assert_eq!(
            scene_pixels(UVec2::new(3200, 1800), 0.7),
            UVec2::new(2240, 1260)
        );
    }
}
