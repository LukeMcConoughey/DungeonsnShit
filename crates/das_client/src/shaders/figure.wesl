// Everyone and everything that moves. State arrives in the mesh tag, one byte
// each for struck, dissolved, chilled and burning, so a crowd is one batch.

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
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{VertexOutput, FragmentOutput};
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
import bevy_pbr::render::pbr_prepass_functions::calculate_motion_vector;

struct Figure {
    // Light that catches the edges. Alpha is its strength.
    rim: vec4<f32>,
    // What the dying burn away in.
    ash: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> figure: Figure;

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
    var left = 1.0;
    if state.y > 0.0 {
        left = remains(p, state.y);
        if left < 0.0 { discard; }
    }
    var pbr = pbr_input_from_standard_material(in, is_front);
    var color = pbr.material.base_color.rgb;

    // Wear and tear, so painted surfaces do not look like plastic.
    let wear = noise3(p * 11.0) * 0.5 + noise3(p * 31.0) * 0.5;
    // Grime in patches, and mud from the knees down.
    let grime = noise3(p * 3.7 + 11.0) * 0.6 + noise3(p * 8.3) * 0.4;
    color *= (0.80 + wear * 0.36) * (0.72 + 0.45 * smoothstep(0.25, 0.7, grime));
    color = mix(color * vec3(0.55, 0.47, 0.40), color, smoothstep(-0.05, 0.62, p.y + (grime - 0.5) * 0.3));
    pbr.material.perceptual_roughness = clamp(pbr.material.perceptual_roughness + (wear - 0.5) * 0.35, 0.12, 1.0);

    // Frost creeps in from above.
    let frost = state.z * smoothstep(0.25, 0.75, wear * 0.6 + pbr.N.y * 0.3 + state.z * 0.45);
    color = mix(color, vec3(0.45, 0.72, 0.95), frost * mix(0.45, 0.8, smoothstep(0.5, 1.0, state.z)));
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.1, frost);
    var glow = vec3(0.01, 0.06, 0.12) * frost;

    // Embers crawl over the burning.
    if state.w > 0.0 {
        let crawl = noise3(vec3(p.x, p.y - globals.time * 1.1, p.z) * 13.0) * 0.6
            + noise3(vec3(p.x, p.y - globals.time * 1.9, p.z) * 29.0) * 0.4;
        color *= 1.0 - state.w * 0.45;
        glow += (vec3(1.9, 0.36, 0.03) * smoothstep(0.55, 0.76, crawl) + vec3(3.0, 1.5, 0.3) * smoothstep(0.72, 0.86, crawl)) * state.w;
    }
    pbr.material.base_color = vec4(color, 1.0);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    // The inside of a cloak faces away, and should not light up.
    let facing = clamp(abs(dot(pbr.N, pbr.V)), 0.0, 1.0);
    let rim = pow(1.0 - facing, 3.0) * (0.35 + 0.65 * clamp(pbr.N.y * 0.6 + 0.4 - pbr.N.z * 0.6, 0.0, 1.0));
    var lit = out.color.rgb + figure.rim.rgb * figure.rim.a * rim + glow;
    // Struck: everything flares, edges most.
    lit = lit * (1.0 + state.x * 1.4) + vec3(1.0, 0.72, 0.45) * (0.08 + 1.0 * pow(1.0 - facing, 2.0)) * state.x;
    if state.y > 0.0 {
        lit += figure.ash.rgb * figure.ash.a * smoothstep(0.055, 0.0, left);
    }
    out.color = vec4(lit, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
