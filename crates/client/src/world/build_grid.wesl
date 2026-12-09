// Build mode grid over the ground (world::build_grid). Lines every 2, 8 and
// 32 m, measured from an anchor near the camera so that f32 stays exact;
// seams (east-west, brown) and meridians (north-south) from the planet grid.
// Lines are a few pixels wide at any distance; a set fades out when its
// spacing on screen gets too small.

import bevy_pbr::render::forward_io::{VertexOutput, FragmentOutput};

struct GridParams {
    // scene x, z of the anchor; seams and meridians in use
    anchor: vec4<f32>,
    // cell, block, large step in metres
    steps: vec4<f32>,
    // scene z of seams and scene x of meridians, relative to the anchor
    seams: vec4<f32>,
    meridians: vec4<f32>,
    cell: vec4<f32>,
    block: vec4<f32>,
    large: vec4<f32>,
    seam: vec4<f32>,
    meridian: vec4<f32>,
    // widths in pixels: cell, block, large, seam and meridian
    width: vec4<f32>,
    // spacing in pixels at which a set of lines is gone and full
    fade: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: GridParams;

// Coverage of the lines every `spacing` metres, `px` pixels wide.
fn lines(p: vec2<f32>, mpp: vec2<f32>, spacing: f32, px: f32) -> f32 {
    let d = abs(fract(p / spacing + 0.5) - 0.5) * spacing / max(mpp, vec2<f32>(1e-6));
    let a = clamp(px * 0.5 + 0.5 - min(d.x, d.y), 0.0, 1.0);
    let on_screen = spacing / max(mpp.x, mpp.y);
    return a * smoothstep(params.fade.x, params.fade.y, on_screen);
}

// Coverage of one line at `at` along a single axis.
fn line(v: f32, at: f32, mpp: f32, px: f32) -> f32 {
    return clamp(px * 0.5 + 0.5 - abs(v - at) / max(mpp, 1e-6), 0.0, 1.0);
}

// Premultiplied "over": the later layer on top.
fn over(dst: vec4<f32>, colour: vec4<f32>, a: f32) -> vec4<f32> {
    let k = colour.a * a;
    return vec4<f32>(dst.rgb * (1.0 - k) + colour.rgb * k, dst.a * (1.0 - k) + k);
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let p = in.world_position.xz - params.anchor.xy;
    let mpp = fwidth(p);
    var c = vec4<f32>(0.0);
    c = over(c, params.cell, lines(p, mpp, params.steps.x, params.width.x));
    c = over(c, params.block, lines(p, mpp, params.steps.y, params.width.y));
    c = over(c, params.large, lines(p, mpp, params.steps.z, params.width.z));
    for (var i = 0; i < 4; i++) {
        if (f32(i) < params.anchor.w) {
            c = over(c, params.meridian, line(p.x, params.meridians[i], mpp.x, params.width.w));
        }
        if (f32(i) < params.anchor.z) {
            c = over(c, params.seam, line(p.y, params.seams[i], mpp.y, params.width.w));
        }
    }
    var out: FragmentOutput;
    if (c.a < 0.004) {
        discard;
    }
    out.color = vec4<f32>(c.rgb / c.a, c.a);
    return out;
}
