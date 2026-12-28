// The dungeon. Shape and paint come from the sculpted pieces; grain, damp,
// moss and darkness are laid on here, in world space, so no two alike pieces
// look alike.
//
// Vertex colour carries paint in rgb and roughness in alpha. The texture
// coordinates carry the kind of matter with openness to light as its fraction,
// and dryness.

import super::matter::{grain, metal, EMBER, EARTH};
import super::noise::noise3;
import bevy_pbr::{
    render::{
        forward_io::{VertexOutput, FragmentOutput},
        pbr_fragment::pbr_input_from_standard_material,
        pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
        mesh_view_bindings::globals,
    },
};

struct Stone {
    moss: vec4<f32>,
    // x: relief strength, y: how damp, z: how far down walls stay visible, w: brightness of embers.
    look: vec4<f32>,
    // Light it gives off by itself: rgb, and how much.
    tint: vec4<f32>,
    // What the paint is multiplied by, and how much of that is left on top of walls.
    shade: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> stone: Stone;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var detail: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var detail_sampler: sampler;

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

// The height of the water, which something has disturbed.
fn swell(q: vec2<f32>, t: f32) -> f32 {
    return noise3(vec3(q * 1.6 + vec2(t * 0.10, -t * 0.07), t * 0.22)) * 0.7
        + noise3(vec3(q * 4.4 - vec2(t * 0.12, 0.0), t * 0.4)) * 0.22;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let kind = clamp(i32(floor(in.uv.x)), 0, 7);
    let open = fract(in.uv.x);
    let near = grain(detail, detail_sampler, p, n, kind);
    let far = grain(detail, detail_sampler, p * 0.13 + 7.3, n, kind);

    // Slope across the surface tilts it.
    let slope = near.slope - n * dot(near.slope, n);
    pbr.N = normalize(n - slope * 0.75 * stone.look.x);

    var color = in.color.rgb;
    var rough = in.color.a;
    let dirt = smoothstep(0.62, 0.28, near.height);
    color *= (1.18 - dirt * 0.62) * (0.62 + far.slow * 0.78);
    rough = clamp(rough + dirt * 0.18 + (near.slow - 0.5) * 0.35, 0.22, 1.0);

    // Moss likes ledges, joints and the foot of the wall.
    let ledge = smoothstep(0.2, 0.9, n.y) * 0.5 + (1.0 - smoothstep(0.0, 1.1, p.y)) * 0.5;
    let moss = smoothstep(0.58, 0.74, (1.0 - far.slow) * 0.75 + near.slow * 0.35 + ledge * 0.12 + (1.0 - open) * 0.14) * stone.moss.a;
    color = mix(color, stone.moss.rgb * (0.35 + near.height), moss * 0.7);
    rough = mix(rough, 0.9, moss * 0.6);

    // Water finds the joints first, then the low stones, and mirrors the torches.
    let pool = blobs(p.xz * 0.34) * 0.72 + blobs(p.zx * 0.9 + 5.0) * 0.2 + blobs(p.xz * 3.1) * 0.08;
    let line = mix(-0.060, 0.022, smoothstep(0.50 - stone.look.y * 0.2, 0.80, pool));
    let flat_ground = 1.0 - smoothstep(0.05, 0.12, p.y);
    let water = smoothstep(0.0, 0.010, line - p.y) * flat_ground * step(-0.2, p.y);
    var damp = max(water, (1.0 - in.uv.y) * 0.75);
    // Wet all round the edge, darker than either.
    let soaked = max(damp, smoothstep(-0.022, 0.0, line - p.y) * flat_ground * 0.7);
    color *= mix(1.0, 0.55, soaked);
    rough = mix(rough, 0.42, soaked * 0.7);
    rough = mix(rough, 0.17, damp * 0.95);
    pbr.N = normalize(mix(pbr.N, vec3(0.0, 1.0, 0.0), water * 0.97));
    if water > 0.3 {
        // The surface of a puddle is never quite still.
        let t = globals.time;
        let r = vec2(sin(p.x * 9.0 + t * 1.3) + sin(p.z * 7.0 - t), cos(p.z * 8.0 + t * 1.1) + sin(p.x * 6.0 + t));
        pbr.N = normalize(pbr.N + vec3(r.x, 0.0, r.y) * 0.008);
    }

    // The tops of walls are nobody's business, and take the eye off what is.
    let cap = smoothstep(1.75, 2.05, p.y) * smoothstep(0.35, 0.85, n.y);
    color *= stone.shade.rgb * mix(1.0, stone.shade.a * (0.7 + 0.6 * far.slow), cap);

    // Rock below the floor and the feet of sunk walls go down into the dark.
    let deep = select(stone.look.z, 6.0, kind == EARTH);
    let sunk = smoothstep(-deep, 0.0, p.y);
    color *= sunk * sunk;

    // A pool of it, deep and none too clean. It has a kind of its own, past the others.
    if in.uv.x >= 8.0 {
        let q = p.xz;
        let t = globals.time;
        let mid = swell(q, t);
        let slope = vec2(swell(q + vec2(0.06, 0.0), t) - mid, swell(q + vec2(0.0, 0.06), t) - mid) / 0.06;
        pbr.N = normalize(vec3(-slope.x * 0.30, 1.0, -slope.y * 0.30));
        let murk = noise3(vec3(q * 0.42, 3.0));
        let crust = noise3(vec3(q * 1.25 + slope * 0.10, t * 0.025)) * 0.72 + blobs(q * 5.5 + slope * 0.2) * 0.28;
        let scum = smoothstep(0.60, 0.72, crust);
        color = mix(vec3(0.002, 0.005, 0.005), vec3(0.007, 0.013, 0.008), murk);
        // The vault above, broken up by the ripples.
        let up = reflect(-pbr.V, pbr.N);
        let above = q + up.xz / max(up.y, 0.2) * 1.5;
        let vault = noise3(vec3(above * 0.9, 1.0)) * 0.6 + noise3(vec3(above * 2.6, 5.0)) * 0.4;
        let grazing = 0.35 + 0.65 * pow(1.0 - saturate(dot(pbr.N, pbr.V)), 2.0);
        color += vec3(0.115, 0.125, 0.115) * smoothstep(0.50, 0.78, vault) * grazing;
        color = mix(color, vec3(0.040, 0.046, 0.020) * (0.35 + blobs(q * 13.0) * 0.9), scum * 0.85);
        rough = mix(0.13, 0.75, scum);
        damp = 0.22;
    }

    var glow = vec3(0.0);
    if kind == EMBER && in.uv.x < 8.0 {
        let breath = 0.8 + 0.2 * sin(globals.time * 6.0 + p.x * 11.0 + p.z * 7.0);
        // Coals, not paint: hot seams, dull skin, and it thins towards the edge.
        let coal = noise3(p * 3.1 + vec3(0.0, globals.time * 0.12, 0.0)) * 0.6 + noise3(p * 9.0) * 0.4;
        let facing = saturate(dot(pbr.N, pbr.V));
        let heat = mix(0.16, 1.55, smoothstep(0.34, 0.72, coal)) * mix(0.45, 1.1, facing);
        glow = in.color.rgb * stone.look.w * breath * heat;
        color = vec3(0.0);
    }
    // Marked by the Keeper. Beats slowly, and sits in the high parts.
    let mark = stone.tint.a * (0.72 + 0.28 * sin(globals.time * 3.4));
    glow += stone.tint.rgb * mark * (0.25 + 0.75 * near.height) * (0.35 + 0.65 * open);
    pbr.material.base_color = vec4(color, 1.0);
    pbr.material.perceptual_roughness = rough;
    pbr.material.metallic = metal(kind, rough);
    pbr.material.reflectance = vec3(mix(0.35, 0.50, soaked));
    let shade = open * (0.55 + 0.45 * smoothstep(0.1, 0.6, near.height));
    pbr.diffuse_occlusion *= shade;
    pbr.specular_occlusion *= shade;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    // It is filthy water. It gives back only so much of the light.
    let bright = max(out.color.r, max(out.color.g, out.color.b));
    out.color = vec4(out.color.rgb / (1.0 + bright * damp * 9.0), out.color.a);
    // Torchlight does not reach into joints either.
    out.color = vec4(out.color.rgb * mix(0.22, 1.0, smoothstep(0.0, 0.7, open)) + glow, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
