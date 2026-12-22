import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var fog_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var fog_sampler: sampler;
// x, y the map's corner and z, w its size, in metres.
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> map_area: vec4<f32>;

// Same as FOG_GAMMA in terrain.wesl.
const FOG_GAMMA: f32 = 2.2;
// Same as in terrain.wesl.
const UNEXPLORED_HAZE: vec3<f32> = vec3<f32>(0.020, 0.028, 0.038);
// EXPLORED_SHADE in src/view/fog_view.rs, from where on the haze is gone.
const EXPLORED: f32 = 184.0 / 255.0;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let pbr_input = pbr_input_from_standard_material(in, is_front);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);

    let map_uv = (in.world_position.xz - map_area.xy) / map_area.zw;
    // The sampler clamps to the edge, so ground beyond the map takes the fog of the nearest edge.
    let fog = textureSampleLevel(fog_texture, fog_sampler, map_uv, 0.0).r;
    let haze = UNEXPLORED_HAZE * (1.0 - smoothstep(0.0, EXPLORED, fog));
    out.color = vec4<f32>(out.color.rgb * pow(fog, FOG_GAMMA) + haze, out.color.a);
    return out;
}
