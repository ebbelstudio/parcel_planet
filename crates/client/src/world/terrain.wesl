// Terrain: blends the six ground textures by per-vertex weights
// (vertex colour = grass, soil, sand, rock; uv_b = snow, water), sampled in
// world space so neighbouring chunks line up. Lighting is the standard PBR path.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> params: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var t_grass: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var s_grass: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var t_soil: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var s_soil: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var t_sand: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var s_sand: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var t_rock: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var s_rock: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(109) var t_snow: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(110) var s_snow: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(111) var t_water: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(112) var s_water: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let uv = in.world_position.xz / params.x;
    var w0 = vec4<f32>(1.0, 0.0, 0.0, 0.0);
    var w1 = vec2<f32>(0.0, 0.0);
@if(VERTEX_COLORS)
    w0 = in.color;
@if(VERTEX_UVS_B)
    w1 = in.uv_b;

    // Sharpen the blend a little so borders read as borders, not smears.
    w0 = pow(w0, vec4<f32>(2.0));
    w1 = pow(w1, vec2<f32>(2.0));
    let total = max(w0.x + w0.y + w0.z + w0.w + w1.x + w1.y, 0.0001);

    var c = textureSample(t_grass, s_grass, uv) * w0.x
        + textureSample(t_soil, s_soil, uv) * w0.y
        + textureSample(t_sand, s_sand, uv) * w0.z
        + textureSample(t_rock, s_rock, uv) * w0.w
        + textureSample(t_snow, s_snow, uv) * w1.x
        + textureSample(t_water, s_water, uv) * w1.y;
    c = c / total;

    pbr_input.material.base_color = vec4<f32>(c.rgb, 1.0);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
