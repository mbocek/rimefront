use bevy::prelude::*;

pub const PANEL: Color = Color::srgb(0.065, 0.075, 0.085);
pub const PANEL_RAISED: Color = Color::srgb(0.10, 0.115, 0.13);
pub const FRAME: Color = Color::srgb(0.22, 0.25, 0.28);
pub const FRAME_BRIGHT: Color = Color::srgb(0.38, 0.43, 0.47);
pub const TEXT_MAIN: Color = Color::srgb(0.90, 0.92, 0.93);
pub const TEXT_DIM: Color = Color::srgb(0.52, 0.56, 0.60);
pub const ACCENT: Color = Color::srgb(0.96, 0.74, 0.26);
pub const GOOD: Color = Color::srgb(0.35, 0.86, 0.42);
pub const WARNING: Color = Color::srgb(0.95, 0.78, 0.22);
pub const DANGER: Color = Color::srgb(1.0, 0.33, 0.28);

pub const BUTTON: Color = Color::srgb(0.13, 0.15, 0.17);
pub const BUTTON_HOVERED: Color = Color::srgb(0.19, 0.22, 0.25);
/// The open tab, the picked entry or the tool in hand.
pub const BUTTON_ACTIVE: Color = Color::srgb(0.17, 0.24, 0.32);
/// The one button a page is about.
pub const PRIMARY: Color = Color::srgb(0.62, 0.45, 0.10);
pub const PRIMARY_HOVERED: Color = Color::srgb(0.76, 0.56, 0.14);

pub const FINE: f32 = 12.0;
pub const BODY: f32 = 15.0;
pub const LABEL: f32 = 18.0;
pub const TITLE: f32 = 20.0;
pub const HEADLINE: f32 = 30.0;
pub const DISPLAY: f32 = 46.0;

pub fn button_fill(active: bool, hovered: bool) -> Color {
    match (active, hovered) {
        (true, _) => BUTTON_ACTIVE,
        (false, true) => BUTTON_HOVERED,
        (false, false) => BUTTON,
    }
}

pub fn primary_fill(hovered: bool) -> Color {
    if hovered { PRIMARY_HOVERED } else { PRIMARY }
}

pub fn button_edge(active: bool) -> Color {
    if active { ACCENT } else { FRAME }
}
