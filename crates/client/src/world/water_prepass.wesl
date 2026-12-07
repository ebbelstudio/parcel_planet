// Depth and normal prepass of the sea surface: the same wave motion as the
// main pass (water.wesl), so ambient occlusion and depth effects see the
// moving water. The block between the shared markers is a copy of the one
// in water.wesl.

import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{
        mesh_functions,
        view_transformations::position_world_to_clip,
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
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
@if(MOTION_VECTOR_PREPASS)
    out.previous_world_position = vec4<f32>(p, 1.0);
@if(VERTEX_UVS_A)
    out.uv = rest.xz;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
    return out;
}
