use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::app::match_flow::GameState;
use crate::app::settings::GameSettings;

/// Enough for a game in the background, which keeps playing, and for the main menu and a paused battle.
const RESTING_FPS: f32 = 30.0;

fn frame_cap(settings: &GameSettings, resting: bool) -> Option<f32> {
    let chosen = settings.frame_limit.max_fps();
    if !resting {
        return chosen;
    }
    Some(chosen.map_or(RESTING_FPS, |fps| fps.min(RESTING_FPS)))
}

/// Sleeps away whatever is left of the frame budget, so the game does not burn CPU on frames nobody sees.
pub fn pace_frames(
    mut frame_started: Local<Option<Instant>>,
    settings: Res<GameSettings>,
    windows: Query<&Window, With<PrimaryWindow>>,
    state: Res<State<GameState>>,
    game_time: Res<Time<Virtual>>,
) {
    if crate::app::capture::is_capture_run() {
        return;
    }
    let focused = windows.single().is_ok_and(|window| window.focused);
    let resting = !focused || game_time.is_paused() || *state.get() == GameState::MainMenu;
    if let (Some(fps), Some(started)) = (frame_cap(&settings, resting), *frame_started) {
        let budget = Duration::from_secs_f32(1.0 / fps);
        if let Some(left) = budget.checked_sub(started.elapsed()) {
            std::thread::sleep(left);
        }
    }
    *frame_started = Some(Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::settings::FrameLimit;

    #[test]
    fn a_resting_game_is_held_to_thirty_frames() {
        let mut settings = GameSettings {
            frame_limit: FrameLimit::Unlimited,
            ..default()
        };
        assert_eq!(frame_cap(&settings, false), None);
        assert_eq!(frame_cap(&settings, true), Some(RESTING_FPS));
        settings.frame_limit = FrameLimit::Fps120;
        assert_eq!(frame_cap(&settings, false), Some(120.0));
        assert_eq!(frame_cap(&settings, true), Some(RESTING_FPS));
    }
}
