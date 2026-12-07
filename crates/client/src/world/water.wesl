// Sea surface. The vertex stage moves a fine grid around the camera with the
// same Gerstner waves as procgen::sea (ships ride the same water); the waves
// calm down in shallow water. The fragment stage adds small ripples, colour
// by water depth, foam on crests and along the shore, and a Fresnel
// reflection of the sky on top of the standard lighting (sun glints).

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
    out.world_normal = w.normal;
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

// Slope (d/dx, d/dz) of small wind ripples: short sine waves around the wind.
fn ripples(xz: vec2<f32>, t: f32) -> vec2<f32> {
    let wind = normalize(params.detail.yz + vec2<f32>(1e-4, 0.0));
    let lengths = array<f32, 6>(1.7, 2.9, 4.3, 6.1, 9.7, 14.3);
    let angles = array<f32, 6>(-0.9, 0.5, -0.3, 1.1, 0.2, -0.6);
    var slope = vec2<f32>(0.0);
    for (var i = 0u; i < 6u; i++) {
        let a = angles[i];
        let d = vec2<f32>(wind.x * cos(a) - wind.y * sin(a), wind.x * sin(a) + wind.y * cos(a));
        let k = 6.2831853 / lengths[i];
        let omega = sqrt(9.81 * k);
        let amp = 0.08 * lengths[i] / 6.2831853;
        slope += d * (k * amp * cos(k * dot(d, xz) - omega * t + f32(i) * 1.7));
    }
    return slope / 6.0;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let t = params.misc.x;
    let depth = water_depth(p.xz);

    // Normal: waves from the vertex stage plus ripples, which fade out with
    // distance before they turn into a moiré.
    let eye_dist = distance(view.world_position.xyz, p);
    let r = ripples(p.xz, t) * params.detail.x * (1.0 - smoothstep(120.0, 500.0, eye_dist));
    let n = normalize(normalize(in.world_normal) + vec3<f32>(-r.x, 0.0, -r.y));
    pbr_input.N = n;

    // Colour by depth: light over sand, deep blue further out.
    var col = mix(params.shallow.rgb, params.deep.rgb, smoothstep(0.0, params.depth.w, depth));

    // Foam: broken up by moving noise, on high crests and along the shore.
    let grain = value_noise(p.xz * 0.45 + vec2<f32>(t * 0.4, t * 0.25))
        * 0.6 + value_noise(p.xz * 1.7 - vec2<f32>(t * 0.3, 0.0)) * 0.4;
    let crest_h = p.y / max(params.misc.z, 0.05);
    let crest = smoothstep(params.misc.w, params.misc.w + 0.12, crest_h + (grain - 0.5) * 0.3) * params.extra.x;
    let surf = sin(depth * 5.0 - t * 1.6) * 0.5 + 0.5;
    let shore = (1.0 - smoothstep(0.0, params.depth.z * (0.6 + 0.4 * surf), depth)) * step(0.05, depth);
    let foam = clamp(crest * smoothstep(0.35, 0.75, grain) + shore * smoothstep(0.25, 0.6, grain + 0.2), 0.0, 1.0);
    col = mix(col, params.foam.rgb, foam);

    pbr_input.material.base_color = vec4<f32>(col, 1.0);
    pbr_input.material.perceptual_roughness = mix(0.08, 0.7, foam);
    pbr_input.material.metallic = 0.0;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);

    // Sky in the water at grazing angles (Fresnel, Schlick).
    let to_eye = normalize(view.world_position.xyz - p);
    let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(n, to_eye), 0.0), 5.0);
    let sky = params.sky.rgb * params.sky.a * view.exposure;
    out.color = vec4<f32>(mix(out.color.rgb, sky, fresnel * params.detail.w * (1.0 - foam)), 1.0);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
