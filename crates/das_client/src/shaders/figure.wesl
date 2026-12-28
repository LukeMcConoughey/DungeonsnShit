// Everyone and everything that moves. State arrives in the mesh tag, one byte
// each for struck, dissolved, chilled and burning, so a crowd is one batch.
//
// Vertex colour carries paint in rgb and roughness in alpha. The two sets of
// texture coordinates carry where the point was before it was posed, then
// the kind of matter with openness to light as its fraction.

import super::noise::noise3;
import bevy_pbr::render::mesh_functions::get_tag;

@if(!PREPASS_PIPELINE)
import bevy_pbr::{
    render::{
        forward_io::{VertexOutput, FragmentOutput},
        pbr_fragment::pbr_input_from_standard_material,
        pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
        mesh_view_bindings::globals,
    },
};
@if(!PREPASS_PIPELINE)
import super::matter::{grain, metal, CLOTH, IRON, FLESH, EMBER};
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{VertexOutput, FragmentOutput};
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
import bevy_pbr::render::pbr_prepass_functions::calculate_motion_vector;

struct Figure {
    // Light that catches the edges. Alpha is its strength.
    rim: vec4<f32>,
    // What the dying burn away in.
    ash: vec4<f32>,
    // x: relief strength, y: brightness of embers.
    look: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> figure: Figure;
@if(!PREPASS_PIPELINE)
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var detail: texture_2d_array<f32>;
@if(!PREPASS_PIPELINE)
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var detail_sampler: sampler;

fn unpack(tag: u32) -> vec4<f32> {
    return vec4<f32>(vec4<u32>(tag, tag >> 8u, tag >> 16u, tag >> 24u) & vec4(255u)) / 255.0;
}

// Below zero is gone.
fn remains(p: vec3<f32>, dissolved: f32) -> f32 {
    let n = noise3(p * 7.0) * 0.6 + noise3(p * 19.0) * 0.4;
    return n - dissolved * 1.12 + 0.06;
}

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let state = unpack(get_tag(in.instance_index));
    if state.y > 0.0 && remains(in.world_position.xyz, state.y) < 0.0 { discard; }
    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(NORMAL_PREPASS)
    out.normal = vec4(normalize(in.world_normal) * 0.5 + 0.5, 1.0);
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) {
    let state = unpack(get_tag(in.instance_index));
    if state.y > 0.0 && remains(in.world_position.xyz, state.y) < 0.0 { discard; }
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let state = unpack(get_tag(in.instance_index));
    let p = in.world_position.xyz;
    let rest = vec3(in.uv, in.uv_b.x);
    let kind = clamp(i32(floor(in.uv_b.y)), 0, 7);
    let open = fract(in.uv_b.y);
    // How the point before posing moves across the screen, beside how it does after.
    let rx = dpdx(rest);
    let ry = dpdy(rest);
    let px = dpdx(p);
    let py = dpdy(p);
    let g = grain(detail, detail_sampler, rest, normalize(cross(rx, ry) + vec3(0.0, 1e-9, 0.0)), kind);

    var left = 1.0;
    if state.y > 0.0 {
        left = remains(p, state.y);
        if left < 0.0 { discard; }
    }
    var pbr = pbr_input_from_standard_material(in, is_front);
    var color = in.color.rgb;
    var rough = in.color.a;

    // Raise the relief against the posed surface.
    let n = pbr.N;
    let r1 = cross(py, n);
    let r2 = cross(n, px);
    let det = dot(px, r1);
    let raised = (r1 * dot(g.slope, rx) + r2 * dot(g.slope, ry)) * sign(det) * 0.55 * figure.look.x;
    pbr.N = normalize(abs(det) * n - raised);

    // Hollows in the grain hold dirt; heights are rubbed clean.
    let dirt = smoothstep(0.62, 0.30, g.height) * 0.55 + smoothstep(0.55, 0.3, g.slow) * 0.35;
    color *= 1.12 - dirt * 0.78;
    rough = clamp(rough + dirt * 0.30 - 0.08, 0.10, 1.0);
    // Mud from the knees down.
    let mud = 1.0 - smoothstep(0.0, 0.55, p.y + (g.slow - 0.5) * 0.7);
    color = mix(color, color * 0.45 + vec3(0.012, 0.009, 0.006), mud * 0.7);
    rough = mix(rough, 0.75, mud * 0.5);

    // Frost creeps in from above.
    let frost = state.z * smoothstep(0.25, 0.75, g.height * 0.6 + pbr.N.y * 0.3 + state.z * 0.45);
    color = mix(color, vec3(0.45, 0.72, 0.95), frost * mix(0.45, 0.8, smoothstep(0.5, 1.0, state.z)));
    rough = mix(rough, 0.1, frost);
    var glow = vec3(0.01, 0.06, 0.12) * frost;

    // Embers crawl over the burning.
    if state.w > 0.0 {
        let crawl = noise3(vec3(p.x, p.y - globals.time * 1.1, p.z) * 13.0) * 0.6
            + noise3(vec3(p.x, p.y - globals.time * 1.9, p.z) * 29.0) * 0.4;
        color *= 1.0 - state.w * 0.45;
        glow += (vec3(1.9, 0.36, 0.03) * smoothstep(0.55, 0.76, crawl) + vec3(3.0, 1.5, 0.3) * smoothstep(0.72, 0.86, crawl)) * state.w;
    }
    if kind == EMBER {
        let breath = 0.82 + 0.18 * sin(globals.time * 5.0 + rest.x * 40.0 + rest.z * 31.0);
        // Coals, not paint: hot seams, dull skin, and it thins towards the edge.
        let coal = noise3(rest * 3.1 + vec3(0.0, globals.time * 0.12, 0.0)) * 0.6 + noise3(rest * 9.0) * 0.4;
        let facing = saturate(dot(pbr.N, pbr.V));
        let heat = mix(0.16, 1.55, smoothstep(0.34, 0.72, coal)) * mix(0.45, 1.1, facing);
        glow += in.color.rgb * figure.look.y * breath * heat * (1.0 - frost);
        color = vec3(0.0);
    }
    pbr.material.base_color = vec4(color, 1.0);
    pbr.material.perceptual_roughness = rough;
    pbr.material.metallic = metal(kind, rough) * (1.0 - frost);
    let shade = open * (0.55 + 0.45 * smoothstep(0.15, 0.6, g.height));
    pbr.diffuse_occlusion *= shade;
    pbr.specular_occlusion *= shade;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    // Torchlight does not reach into folds either.
    // More of it reaches people than the floor they stand on, or nobody would
    // ever find themselves down here.
    var lit = out.color.rgb * mix(0.35, 1.0, smoothstep(0.0, 0.75, open)) * 1.55;
    let facing = clamp(abs(dot(n, pbr.V)), 0.0, 1.0);
    let rim = pow(1.0 - facing, 3.5) * open * (0.25 + 0.75 * clamp(n.y * 0.5 + 0.3 - n.z * 0.7, 0.0, 1.0));
    lit += figure.rim.rgb * figure.rim.a * rim + glow;
    // Struck: everything flares, edges most.
    lit = lit * (1.0 + state.x * 1.4) + vec3(1.0, 0.72, 0.45) * (0.08 + 1.0 * pow(1.0 - facing, 2.0)) * state.x;
    if state.y > 0.0 {
        lit += figure.ash.rgb * figure.ash.a * smoothstep(0.055, 0.0, left);
    }
    out.color = vec4(lit, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
