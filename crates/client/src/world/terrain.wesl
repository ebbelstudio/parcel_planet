// Terrain: blends the six ground textures by per-vertex weights
// (vertex colour = grass, soil, sand, rock; uv_b = snow, water), sampled in
// world space so neighbouring chunks line up. Lighting is the standard PBR path.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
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
@group(constants::MATERIAL_BIND_GROUP) @binding(113) var<uniform> far: array<vec4<f32>, 6>;

// Smooth value noise in 0..1.
fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let uv = in.world_position.xz / params.x;
    // A second layer, turned and stretched, faded in and out over a few
    // tiles: the repeat of one tile no longer reads as a grid.
    let uv2 = mat2x2<f32>(0.80, -0.60, 0.60, 0.80) * uv * 0.71 + vec2<f32>(0.37, 0.13);
    let k = smoothstep(0.3, 0.7, noise(uv * 0.23));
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

    var c = mix(textureSample(t_grass, s_grass, uv), textureSample(t_grass, s_grass, uv2), k) * w0.x
        + mix(textureSample(t_soil, s_soil, uv), textureSample(t_soil, s_soil, uv2), k) * w0.y
        + mix(textureSample(t_sand, s_sand, uv), textureSample(t_sand, s_sand, uv2), k) * w0.z
        + mix(textureSample(t_rock, s_rock, uv), textureSample(t_rock, s_rock, uv2), k) * w0.w
        + mix(textureSample(t_snow, s_snow, uv), textureSample(t_snow, s_snow, uv2), k) * w1.x
        + mix(textureSample(t_water, s_water, uv), textureSample(t_water, s_water, uv2), k) * w1.y;
    c = c / total;

    // Far from the camera the ground is flat like the planet tiles around
    // the city: their colours and no facets, so the city's ground has no
    // visible edge and its small triangles do not flicker.
    let flat = smoothstep(params.y, params.z, distance(in.world_position.xyz, view.world_position));
    let plain = (far[0] * w0.x + far[1] * w0.y + far[2] * w0.z + far[3] * w0.w + far[4] * w1.x + far[5] * w1.y) / total;
    c = mix(c, plain, flat);
    pbr_input.N = normalize(mix(pbr_input.N, vec3<f32>(0.0, 1.0, 0.0), flat));
    pbr_input.world_normal = pbr_input.N;

    pbr_input.material.base_color = vec4<f32>(c.rgb, 1.0);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
