// Sea surface. The vertex stage moves a fine grid around the camera by the
// wave fields of procgen::sea::Ocean (Tessendorf FFT, two cascades, uploaded
// as textures every frame; ships ride the same water); the waves calm down
// in shallow water. The fragment stage takes the slopes of both cascades
// plus fine detail as the normal, colours the water by depth and wind,
// puts white caps where the surface folds together (Jacobian), light
// through thin crests, surf along the shore and a Fresnel reflection of the
// sky on top of the standard lighting (sun glints).

import bevy_pbr::{
    render::{
        pbr_fragment::pbr_input_from_standard_material,
        pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
        forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
        mesh_functions,
        view_transformations::position_world_to_clip,
        mesh_view_bindings::view,
    },
};

// --- shared with water_prepass.wesl (test: shared_wave_code_is_identical) ---
struct WaterParams {
    // time s, significant wave height m, foam Jacobian, slope boost for the light
    misc: vec4<f32>,
    // 1 / patch size of cascade 0 and 1, texel size m of cascade 0 and 1
    cascades: vec4<f32>,
    // grid: inner cell m, cell growth per metre, detail scale, detail strength
    grid: vec4<f32>,
    // foam grain per m, wind direction x, z, sky reflection strength
    detail: vec4<f32>,
    // depth map: scene x and z of its corner, size x and z
    area: vec4<f32>,
    // metres per depth map unit, depth where the waves reach full height,
    // shore foam width, depth of full deep colour
    depth: vec4<f32>,
    deep: vec4<f32>,
    shallow: vec4<f32>,
    foam: vec4<f32>,
    // sky overhead and at the horizon (reflected), brightness
    sky: vec4<f32>,
    horizon: vec4<f32>,
    storm: vec4<f32>,
    // light through crests: colour, strength
    scatter: vec4<f32>,
    // white cap strength (grows with the wind), storm tint, bow tip share of the beam, unused
    extra: vec4<f32>,
    // per ship: scene x, z, cos and sin of its heading
    hull_pos: array<vec4<f32>, 4>,
    // per ship: half beam, half length, keel height, bow taper m (0 = none)
    hull_size: array<vec4<f32>, 4>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> params: WaterParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var depth_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var depth_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var disp_0: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var wave_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var grad_0: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var disp_1: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var grad_1: texture_2d<f32>;

// Water depth below sea level in metres; open sea outside the loaded area.
fn water_depth(xz: vec2<f32>) -> f32 {
    let uv = (xz - params.area.xy) / params.area.zw;
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 1000.0;
    }
    return textureSampleLevel(depth_map, depth_sampler, uv, 0.0).r * params.depth.x;
}

// Water height under the ships: inside a hull's outline (narrowing to the
// bow) the water stays below the keel, so waves never cut through a hull;
// it rises back to the wave height within a few metres outside.
fn hull_mask(p: vec3<f32>) -> f32 {
    var y = p.y;
    for (var i = 0u; i < 4u; i++) {
        let s = params.hull_size[i];
        if s.x <= 0.0 {
            continue;
        }
        let h = params.hull_pos[i];
        let d = p.xz - h.xy;
        // into the ship's frame: x across, z along (bow +Z)
        let local = vec2<f32>(d.x * h.z - d.y * h.w, d.x * h.w + d.y * h.z);
        let taper = clamp((local.y - (s.y - s.w)) / max(s.w, 0.01), 0.0, 1.0);
        let half_beam = s.x * mix(1.0, params.extra.z, taper);
        let q = abs(local) - vec2<f32>(half_beam, s.y);
        let outside = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
        let low = min(y, s.z - 0.3);
        y = mix(low, y, smoothstep(0.0, 3.0, outside));
    }
    return y;
}

// Mip level for the displacement where the grid cells are `cell` metres wide.
fn wave_lod(cell: f32, texel: f32) -> f32 {
    return max(log2(cell / texel), 0.0);
}

// Displacement (x, height, z) of the water resting at `xz`, sampled as
// coarsely as the grid there can show; `centre` is the middle of the grid.
fn wave_offset(xz: vec2<f32>, centre: vec2<f32>) -> vec3<f32> {
    let cell = params.grid.x + params.grid.y * length(xz - centre);
    let a = textureSampleLevel(disp_0, wave_sampler, xz * params.cascades.x, wave_lod(cell, params.cascades.z)).xyz;
    let b = textureSampleLevel(disp_1, wave_sampler, xz * params.cascades.y, wave_lod(cell, params.cascades.w)).xyz;
    return a + b;
}

// Shallow water calms the waves.
fn wave_scale(xz: vec2<f32>) -> f32 {
    return smoothstep(0.0, params.depth.y, water_depth(xz));
}
// --- end shared ---

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let rest = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0)).xyz;
    let centre = world_from_local[3].xz;
    var p = rest + wave_offset(rest.xz, centre) * wave_scale(rest.xz);
    p.y = hull_mask(p);
    out.world_position = vec4<f32>(p, 1.0);
    out.position = position_world_to_clip(p);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
@if(VERTEX_UVS_A)
    out.uv = rest.xz;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
    return out;
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.547);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
@if(VERTEX_UVS_A)
    let rest = in.uv;
@if(!VERTEX_UVS_A)
    let rest = p.xz;
    let t = params.misc.x;
    let hs = params.misc.y;
    let depth = water_depth(p.xz);
    let calm = wave_scale(rest);

    // Slopes and folding of both cascades (mip-mapped: far away they average
    // out instead of flickering), plus the small patch again, smaller and
    // turned, as fine detail.
    let g0 = textureSample(grad_0, wave_sampler, rest * params.cascades.x).xyz;
    let g1 = textureSample(grad_1, wave_sampler, rest * params.cascades.y).xyz;
    let turn = mat2x2<f32>(0.8, -0.6, 0.6, 0.8);
    let g2 = textureSample(grad_1, wave_sampler, turn * rest * params.cascades.y * params.grid.z).xyz;
    // the long swell lights up stronger than it slopes (stylised, readable
    // from the city camera); the physics uses the true slopes
    let slope = (g0.xy * params.misc.w + g1.xy) * calm + g2.xy * params.grid.w;
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    pbr_input.N = n;
    pbr_input.world_normal = n;

    // Colour by depth: light over sand, deep blue further out, greyer in a storm.
    var col = mix(params.shallow.rgb, params.deep.rgb, smoothstep(0.0, params.depth.w, depth));
    col = mix(col, params.storm.rgb, params.extra.y);

    // Light through thin crests facing the eye.
    let to_eye = normalize(view.world_position.xyz - p);
    let crest_h = clamp(p.y / max(hs * 0.6, 0.05), 0.0, 1.0);
    let back = pow(1.0 - max(dot(n, to_eye), 0.0), 2.0);
    col += params.scatter.rgb * params.scatter.a * crest_h * (0.4 + back);

    // White caps where the surface folds together, torn up by moving noise;
    // surf along the shore.
    let jac = (g0.z + g1.z - 1.0);
    let grain_p = rest * params.detail.x;
    let grain = value_noise(grain_p + vec2<f32>(t * 0.3, t * 0.2)) * 0.6 + value_noise(grain_p * 3.1 - vec2<f32>(t * 0.5, 0.0)) * 0.4;
    let fold = smoothstep(params.misc.z + 0.3, params.misc.z - 0.1, jac + (grain - 0.5) * 0.3);
    let caps = fold * params.extra.x * calm;
    let surf = sin(depth * 5.0 - t * 1.6) * 0.5 + 0.5;
    let shore = (1.0 - smoothstep(0.0, params.depth.z * (0.6 + 0.4 * surf), depth)) * step(0.05, depth);
    let foam = clamp(caps * smoothstep(0.2, 0.6, grain + 0.15) + shore * smoothstep(0.25, 0.6, grain + 0.2), 0.0, 1.0);
    col = mix(col, params.foam.rgb, foam);

    pbr_input.material.base_color = vec4<f32>(col, 1.0);
    pbr_input.material.perceptual_roughness = mix(0.06, 0.7, foam);
    pbr_input.material.metallic = 0.0;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);

    // Sky in the water at grazing angles (Fresnel, Schlick): faces turned to
    // the eye mirror the bright horizon, the others the sky overhead.
    let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(n, to_eye), 0.0), 5.0);
    let r = reflect(-to_eye, n);
    let sky_col = mix(params.horizon.rgb, params.sky.rgb, smoothstep(0.0, 0.45, r.y));
    let sky = mix(sky_col, params.storm.rgb, params.extra.y) * params.sky.a * view.exposure;
    out.color = vec4<f32>(mix(out.color.rgb, sky, fresnel * params.detail.w * (1.0 - foam)), 1.0);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
