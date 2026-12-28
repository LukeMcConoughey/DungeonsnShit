// The dungeon: painted low-poly stone with real surface detail laid over it.
//
// Vertex colour carries baked occlusion in rgb and dryness in alpha.

import bevy_pbr::{
    render::{
        forward_io::{VertexOutput, FragmentOutput},
        pbr_fragment::pbr_input_from_standard_material,
        pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
        mesh_view_bindings::globals,
    },
};

struct Stone {
    tint: vec4<f32>,
    moss: vec4<f32>,
    // x: detail strength, y: how damp, z: how far down walls stay visible, w: saturation kept.
    look: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> stone: Stone;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var detail: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var detail_sampler: sampler;

// Normal in rg, height in b, grime in a.
fn triplanar(p: vec3<f32>, w: vec3<f32>, scale: f32) -> array<vec4<f32>, 3> {
    let q = p * scale;
    return array<vec4<f32>, 3>(
        textureSample(detail, detail_sampler, q.zy) * w.x,
        textureSample(detail, detail_sampler, q.xz) * w.y,
        textureSample(detail, detail_sampler, q.xy) * w.z,
    );
}

fn speck(c: vec2<f32>) -> f32 {
    return fract(sin(dot(c, vec2(127.1, 311.7))) * 43758.547);
}

// Smooth blobs, about one to a unit.
fn blobs(p: vec2<f32>) -> f32 {
    let c = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(speck(c), speck(c + vec2(1.0, 0.0)), s.x),
        mix(speck(c + vec2(0.0, 1.0)), speck(c + vec2(1.0, 1.0)), s.x),
        s.y,
    );
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let n = normalize(in.world_normal);
    var w = pow(abs(n), vec3(5.0));
    w /= w.x + w.y + w.z;

    let near = triplanar(p, w, 0.42);
    let far = triplanar(p + 7.3, w, 0.061);
    let fine = near[0] + near[1] + near[2];
    let broad = far[0] + far[1] + far[2];

    // Bend the normal within each projection's own plane.
    let k = stone.look.x;
    let bend = vec3(0.0, near[0].y - 0.5 * w.x, near[0].x - 0.5 * w.x)
        + vec3(near[1].x - 0.5 * w.y, 0.0, near[1].y - 0.5 * w.y)
        + vec3(near[2].x - 0.5 * w.z, near[2].y - 0.5 * w.z, 0.0);
    pbr.N = normalize(n + bend * 2.0 * k);

    var color = pbr.material.base_color.rgb;
    let occlusion = in.color.rgb;
    let grey = dot(color, vec3(0.3, 0.55, 0.15));
    color = mix(vec3(grey), color, stone.look.w) * stone.tint.rgb;
    color *= mix(1.0, 0.45 + fine.b * 1.1, k);
    color *= 0.62 + broad.a * 0.85;

    // Moss likes ledges, joints and the foot of the wall.
    let ledge = smoothstep(0.2, 0.9, n.y) * 0.55 + (1.0 - smoothstep(0.0, 1.1, p.y)) * 0.5;
    let moss = smoothstep(0.56, 0.72, (1.0 - broad.a) * 0.75 + fine.a * 0.35 + ledge * 0.16) * stone.moss.a;
    color = mix(color, stone.moss.rgb * (0.4 + fine.b), moss * 0.75);

    // Standing water gathers in the low spots of the floor and mirrors the torches.
    let level = smoothstep(0.92, 1.0, n.y) * (1.0 - smoothstep(0.02, 0.2, p.y)) * step(0.0, stone.look.y);
    // Its edge must not follow the chisel marks in the texture, or it breaks into streaks.
    let pool = blobs(p.xz * 0.34) * 0.72 + blobs(p.zx * 0.9 + 5.0) * 0.2 + blobs(p.xz * 3.1) * 0.08;
    let damp = max(1.0 - in.color.a, smoothstep(0.7 - max(stone.look.y, 0.0) * 0.16, 0.76, pool) * level);
    color *= mix(1.0, 0.7, damp);
    var rough = clamp(0.62 + (fine.a - 0.5) * 0.7 + moss * 0.3, 0.3, 1.0);
    rough = mix(rough, 0.13, damp * 0.92);
    pbr.N = normalize(mix(pbr.N, n, damp * 0.85));
    if damp > 0.3 {
        // The surface of a puddle is never quite still.
        let t = globals.time;
        let r = vec2(sin(p.x * 9.0 + t * 1.3) + sin(p.z * 7.0 - t), cos(p.z * 8.0 + t * 1.1) + sin(p.x * 6.0 + t));
        pbr.N = normalize(pbr.N + vec3(r.x, 0.0, r.y) * 0.008);
    }

    // Rock below the floor and the tops of the walls sink into the dark.
    let sunk = smoothstep(-stone.look.z, 0.0, p.y);
    color *= occlusion * sunk * sunk;

    pbr.material.base_color = vec4(color, 1.0);
    pbr.material.perceptual_roughness = rough;
    pbr.material.reflectance = vec3(mix(0.35, 0.65, damp));
    let shade = occlusion.g * (0.55 + 0.45 * fine.b);
    pbr.diffuse_occlusion *= shade;
    pbr.specular_occlusion *= shade;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
