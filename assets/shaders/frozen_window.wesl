// The main menu's scene seen through a frozen window: snow falls between the glass and the scene, rime grows
// from the edges and melts where the pointer warms the glass.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import super::rime::{ice_needles, rime_growth, scattered};

// Same layout as `WindowView` in src/ui/main_menu/frozen_window.rs.
struct WindowView {
    pointer: vec2<f32>,
    seconds: f32,
    frozen_over: f32,
}

@group(1) @binding(0) var<uniform> window: WindowView;
@group(1) @binding(1) var scene_texture: texture_2d<f32>;
@group(1) @binding(2) var scene_sampler: sampler;
@group(1) @binding(3) var warmth_texture: texture_2d<f32>;
@group(1) @binding(4) var warmth_sampler: sampler;

const SCENE_ASPECT: f32 = 16.0 / 9.0;
// The scene is drawn this much larger than the window, so it can shift without showing its edge.
const SCENE_OVERSIZE: f32 = 1.04;
const SCENE_SHIFT: f32 = 0.012;
// The scene was captured by day; dusk lets the snow, the lit windows and the interface stand out.
const DUSK: vec3<f32> = vec3<f32>(0.40, 0.50, 0.68);
const LAMPLIGHT: vec3<f32> = vec3<f32>(1.25, 0.95, 0.6);

const SNOW_LAYERS: i32 = 4;
const SNOW_BRIGHTNESS: f32 = 0.8;

const RIME_COLOR: vec3<f32> = vec3<f32>(0.50, 0.64, 0.80);
const RIME_OPACITY: f32 = 0.62;
const RIME_BLUR: f32 = 0.006;
const DIMMED_WHEN_FROZEN_OVER: f32 = 0.16;

fn scene(at: vec2<f32>) -> vec3<f32> {
    let by_day = textureSampleLevel(scene_texture, scene_sampler, at, 0.0).rgb;
    let lamplight = smoothstep(0.12, 0.35, by_day.r - by_day.b) * smoothstep(0.55, 0.8, by_day.r);
    return mix(by_day * DUSK, by_day * LAMPLIGHT, lamplight);
}

fn blurred_scene(at: vec2<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var tap = 0; tap < 8; tap++) {
        let angle = f32(tap) * 2.3999632;
        let reach = RIME_BLUR * sqrt((f32(tap) + 0.5) / 8.0);
        sum += scene(at + reach * vec2<f32>(cos(angle), sin(angle) * SCENE_ASPECT));
    }
    return sum / 8.0;
}

fn falling_snow(at: vec2<f32>) -> f32 {
    var snow = 0.0;
    for (var layer = 0; layer < SNOW_LAYERS; layer++) {
        let nearness = f32(layer + 1) / f32(SNOW_LAYERS);
        let cells = mix(26.0, 8.0, nearness);
        let speed = mix(0.035, 0.11, nearness);
        let fallen = vec2<f32>(speed * 0.45, -speed) * window.seconds;
        let place = (at + fallen + window.pointer * 0.03 * nearness) * cells + f32(layer) * 17.3;
        let cell = floor(place);
        let dice = scattered(cell);
        let sway = 0.12 * sin(window.seconds * (0.5 + dice.y) + dice.x * 6.2832);
        let flake = vec2<f32>(0.25 + 0.5 * dice.x + sway, 0.2 + 0.6 * dice.y);
        let radius = mix(0.035, 0.075, dice.y);
        let shown = step(0.45, scattered(cell + 71.0).x);
        let gap = length(fract(place) - flake);
        snow += shown * smoothstep(radius, radius * 0.2, gap) * mix(0.45, 1.0, nearness);
    }
    return min(snow, 1.0);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let aspect = in.size.x / in.size.y;
    let square = vec2<f32>(in.uv.x * aspect, in.uv.y);

    let crop = vec2<f32>(min(1.0, aspect / SCENE_ASPECT), min(1.0, SCENE_ASPECT / aspect));
    let scene_at = 0.5 + (in.uv - 0.5) * crop / SCENE_OVERSIZE + window.pointer * SCENE_SHIFT;

    let needles = ice_needles(square * 5.0) * 0.6 + ice_needles(square * 13.0 + 4.0) * 0.4;
    let reach = mix(0.17, 1.3, window.frozen_over);
    let growth = rime_growth(square, aspect, reach, needles);
    let warmth = textureSampleLevel(warmth_texture, warmth_sampler, in.uv, 0.0).r;
    let rime = smoothstep(0.25, 0.95, growth - warmth * 1.8);

    var color = mix(scene(scene_at), blurred_scene(scene_at), rime);
    color = mix(color, vec3<f32>(0.92, 0.96, 1.0), falling_snow(square) * SNOW_BRIGHTNESS * (1.0 - rime));
    color = mix(color, RIME_COLOR, rime * RIME_OPACITY * (0.35 + 0.65 * needles));
    color *= mix(1.0, DIMMED_WHEN_FROZEN_OVER, window.frozen_over * (1.0 - 0.6 * warmth));
    return vec4<f32>(color, 1.0);
}
