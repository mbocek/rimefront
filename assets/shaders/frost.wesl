// Dims the battle behind the pause menu and the end of a battle, with rime or a glow along the edges.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import super::rime::{ice_needles, rime_growth};

// Same layout as the uniforms of `Frost` in src/ui/frost.rs.
struct FrostLook {
    edge: vec4<f32>,
    // 1 for ice crystals, 0 for a smooth glow.
    crystals: f32,
}

@group(1) @binding(0) var<uniform> look: FrostLook;

const DIMMING: f32 = 0.55;
const REACH: f32 = 0.13;
const GLOW_REACH: f32 = 0.45;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let aspect = in.size.x / in.size.y;
    let square = vec2<f32>(in.uv.x * aspect, in.uv.y);
    let needles = ice_needles(square * 5.0) * 0.6 + ice_needles(square * 13.0 + 4.0) * 0.4;
    let growth = rime_growth(square, aspect, REACH, needles);
    let ice = smoothstep(0.3, 1.1, growth) * (0.25 + 0.75 * needles);
    let to_edge = min(min(square.x, aspect - square.x), min(square.y, 1.0 - square.y));
    let glow = pow(1.0 - min(to_edge / GLOW_REACH, 1.0), 2.5);
    let rime = mix(glow, ice, look.crystals) * look.edge.a;
    let alpha = mix(DIMMING, 1.0, rime);
    return vec4<f32>(look.edge.rgb * rime / alpha, alpha);
}
