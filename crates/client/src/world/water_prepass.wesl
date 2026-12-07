// Depth and normal prepass of the sea surface: the same wave motion as the
// main pass (water.wesl), so ambient occlusion and depth effects see the
// moving water. Keep the wave code in step with water.wesl.

import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{
        mesh_functions,
        view_transformations::position_world_to_clip,
    },
};

struct WaterParams {
    // per wave: direction x, z, wave number k, angular frequency
    waves_a: array<vec4<f32>, 8>,
    // per wave: amplitude, steepness q, phase, unused
    waves_b: array<vec4<f32>, 8>,
    // time s, wave count, highest crest m, foam level (share of the highest crest)
    misc: vec4<f32>,
    // ripple strength, wind direction x, z, sky reflection strength
    detail: vec4<f32>,
    // depth map: scene x and z of its corner, size x and z
    area: vec4<f32>,
    // metres per depth map unit, depth where the waves reach full height,
    // shore foam width, depth of full deep colour
    depth: vec4<f32>,
    deep: vec4<f32>,
    shallow: vec4<f32>,
    foam: vec4<f32>,
    sky: vec4<f32>,
    // crest foam strength (grows with the wind), unused x3
    extra: vec4<f32>,
    // per ship: scene x, z, cos and sin of its yaw
    hull_pos: array<vec4<f32>, 4>,
    // per ship: half beam, half length, hull bottom height, 1 if present
    hull_size: array<vec4<f32>, 4>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> params: WaterParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var depth_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var depth_sampler: sampler;

// Water depth below sea level in metres; open sea outside the loaded area.
fn water_depth(xz: vec2<f32>) -> f32 {
    let uv = (xz - params.area.xy) / params.area.zw;
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 1000.0;
    }
    return textureSampleLevel(depth_map, depth_sampler, uv, 0.0).r * params.depth.x;
}

// Water height under the ships: inside a hull's footprint the water stays
// below the hull bottom, so waves never cut through a hull; it rises back to
// the wave height within a few metres outside.
fn hull_mask(p: vec3<f32>) -> f32 {
    var y = p.y;
    for (var i = 0u; i < 4u; i++) {
        let s = params.hull_size[i];
        if s.w < 0.5 {
            continue;
        }
        let h = params.hull_pos[i];
        let d = p.xz - h.xy;
        // into the ship's frame: x across, z along (bow +Z)
        let local = vec2<f32>(d.x * h.z - d.y * h.w, d.x * h.w + d.y * h.z);
        let q = abs(local) - s.xy;
        let outside = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
        let low = min(y, s.z - 0.3);
        y = mix(low, y, smoothstep(0.0, 3.0, outside));
    }
    return y;
}

struct Wave {
    offset: vec3<f32>,
    normal: vec3<f32>,
}

fn gerstner(xz: vec2<f32>, t: f32, scale: f32) -> Wave {
    var off = vec3<f32>(0.0);
    var n = vec3<f32>(0.0, 1.0, 0.0);
    let count = u32(params.misc.y);
    for (var i = 0u; i < count; i++) {
        let a = params.waves_a[i];
        let b = params.waves_b[i];
        let dir = a.xy;
        let k = a.z;
        let amp = b.x * scale;
        let th = k * dot(dir, xz) - a.w * t + b.z;
        let s = sin(th);
        let c = cos(th);
        off += vec3<f32>(b.y * amp * dir.x * c, amp * s, b.y * amp * dir.y * c);
        let wa = k * amp;
        n += vec3<f32>(-dir.x * wa * c, -b.y * wa * s, -dir.y * wa * c);
    }
    return Wave(off, normalize(n));
}

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let rest = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0)).xyz;
    let scale = smoothstep(0.0, params.depth.y, water_depth(rest.xz));
    let w = gerstner(rest.xz, params.misc.x, scale);
    var p = rest + w.offset;
    p.y = hull_mask(p);
    out.world_position = vec4<f32>(p, 1.0);
    out.position = position_world_to_clip(p);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_normal = w.normal;
@if(MOTION_VECTOR_PREPASS)
    out.previous_world_position = vec4<f32>(p, 1.0);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
    return out;
}
