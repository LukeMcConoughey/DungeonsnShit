// The instruments at the bottom of the screen: jars of something, and skill plates.

import super::noise::noise3;
import bevy_render::globals::Globals;
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Gauge {
    color: vec4<f32>,
    // Globes: level, level a moment ago. Skills: cooldown left, how ready, flash, combo step.
    state: vec4<f32>,
    // x: 0 globe, 1 skill, 2 bar. y: how many combo pips.
    kind: vec4<f32>,
}

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> gauge: Gauge;
@group(1) @binding(1) var icon: texture_2d<f32>;
@group(1) @binding(2) var icon_sampler: sampler;

fn grime(p: vec2<f32>) -> f32 {
    return noise3(vec3(p * 3.0, 2.0)) * 0.5 + noise3(vec3(p * 9.0, 5.0)) * 0.3 + noise3(vec3(p * 31.0, 8.0)) * 0.2;
}

// Black iron, going to rust, lit from the upper left. `bevel` is the slope across its width.
fn iron(n: vec2<f32>, bevel: f32, p: vec2<f32>) -> vec3<f32> {
    let g = grime(p);
    let pit = noise3(vec3(p * 52.0, 3.0));
    let lit = clamp(dot(n * (bevel + (pit - 0.5) * 0.7), normalize(vec2(-0.6, -0.8))) * 0.5 + 0.5, 0.0, 1.0);
    let base = mix(vec3(0.010, 0.009, 0.009), vec3(0.17, 0.155, 0.145), pow(lit, 2.0));
    let rust = vec3(0.21, 0.075, 0.026) * (0.15 + lit * 0.9);
    return mix(base, rust, smoothstep(0.50, 0.66, g) * 0.8) * (0.45 + pit * 0.75) + vec3(0.8, 0.75, 0.68) * pow(lit, 16.0) * 0.28;
}

fn over(under: vec4<f32>, color: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4(mix(under.rgb, color, a), max(under.a, a));
}

fn globe(q: vec2<f32>) -> vec4<f32> {
    let r = length(q);
    let n = q / max(r, 0.001);
    let t = globals.time;
    let soft = fwidth(r) * 1.2;
    var out = vec4(0.0, 0.0, 0.0, smoothstep(1.0, 0.9, r) * 0.7);

    // Glass, seen through a sphere.
    let s = q / 0.8;
    let rs = length(s);
    if rs < 1.06 {
        let z = sqrt(max(1.0 - rs * rs, 0.0));
        let bulge = s / (0.55 + z * 0.6);
        let wave = sin(s.x * 6.0 + t * 1.7) * 0.022 + sin(s.x * 11.0 - t * 2.3) * 0.012;
        let depth = s.y - (1.0 - gauge.state.x * 2.0) - wave;
        let ghost = s.y - (1.0 - gauge.state.y * 2.0) - wave;
        let murk = noise3(vec3(bulge * 1.7 + vec2(t * 0.06, t * 0.16), t * 0.11));
        let strand = noise3(vec3(bulge * 4.2 + vec2(murk * 2.0, t * 0.28), t * 0.2 + 7.0));
        let c = gauge.color.rgb;
        // Thick, and not all of it one colour.
        var liquid = c * (0.05 + 0.85 * murk * murk + 1.1 * pow(strand, 4.0));
        let clot = smoothstep(0.52, 0.72, noise3(vec3(bulge * 2.6 - vec2(t * 0.05, t * 0.09), 3.0 + t * 0.05)));
        liquid *= 1.0 - clot * 0.75;
        liquid *= 0.35 + z * 0.95;
        // Brightest just under the surface.
        liquid += c * 0.35 * exp(-max(depth, 0.0) * 9.0);
        // Scum.
        let scum = noise3(vec3(s.x * 9.0 + t * 0.15, depth * 20.0, 4.0));
        liquid += (c * 0.8 + 0.05) * smoothstep(0.05 + scum * 0.06, 0.0, abs(depth)) * (0.3 + scum);
        let empty = vec3(0.012, 0.012, 0.018) + c * 0.03 * z;
        var inside = mix(empty, c * 0.35 + 0.05, smoothstep(0.0, 0.01, ghost) * 0.5);
        inside = mix(inside, liquid, smoothstep(-0.01, 0.01, depth));
        inside *= smoothstep(1.04, 0.72, rs) * 0.75 + 0.25;
        // A torch somewhere behind you.
        let shine = smoothstep(0.42, 0.0, length((s - vec2(-0.32, -0.52)) * vec2(0.9, 1.7)));
        let filth = grime(q * 1.4 + 3.0);
        inside += vec3(0.62, 0.66, 0.62) * shine * shine * 0.16 * filth;
        // Dirt on the glass, thickest round the edge, and two old cracks.
        let caked = smoothstep(0.30, 1.05, rs * 0.75 + (filth - 0.5) * 1.1);
        inside = mix(inside, vec3(0.022, 0.017, 0.013), caked * 0.85);
        let vein = abs(noise3(vec3(q * 2.1 + 9.0, 1.0)) - 0.5 + (filth - 0.5) * 0.12);
        let crack = smoothstep(0.010, 0.002, vein) * smoothstep(0.35, 0.75, rs);
        inside += vec3(0.20, 0.20, 0.18) * crack;
        out = over(out, inside, 1.0);
    }

    // The ring that holds it, with claws.
    let turn = atan2(q.y, q.x);
    // Seven thorns, none of them quite where it should be.
    let spoke = turn * 3.5 + sin(turn * 2.0) * 0.35;
    let claw = pow(abs(cos(spoke)), 30.0);
    let ragged = (grime(q * 1.7) - 0.5) * 0.05;
    let inner = 0.80 - claw * 0.13 + ragged;
    let outer = 0.90 + claw * 0.09 + ragged;
    let across = (r - inner) / (outer - inner);
    if across > -0.2 && across < 1.2 {
        let groove = smoothstep(0.06, 0.0, abs(across - 0.5)) * (1.0 - claw);
        let bead = pow(abs(cos(turn * 24.0)), 3.0) * groove;
        let metal = iron(n, (across - 0.5) * 2.4, q) * (1.0 - groove * 0.75) + vec3(0.16, 0.13, 0.10) * bead * 0.5;
        let edge = smoothstep(inner - soft, inner + soft, r) * (1.0 - smoothstep(outer - soft, outer + soft, r));
        out = over(out, metal, edge);
    }
    return out;
}

fn box_distance(q: vec2<f32>, half: f32, round: f32) -> f32 {
    let d = abs(q) - half + round;
    return length(max(d, vec2(0.0))) + min(max(d.x, d.y), 0.0) - round;
}

fn skill(uv: vec2<f32>) -> vec4<f32> {
    let q = uv * 2.0 - 1.0;
    let t = globals.time;
    let soft = fwidth(q.x) * 1.2;
    let bent = (grime(q * 1.1 + gauge.color.gb * 5.0) - 0.5) * 0.07;
    let edge = box_distance(q, 0.92, 0.07) + bent;
    let hole = box_distance(q, 0.79, 0.03) + bent * 0.8;
    var out = vec4(0.0, 0.0, 0.0, smoothstep(0.08, -0.05, edge) * 0.7);

    let ready = gauge.state.y;
    let picture = textureSample(icon, icon_sampler, (q / 0.8) * 0.5 + 0.5).rgb;
    let grey = dot(picture, vec3(0.3, 0.6, 0.1));
    var face = mix(vec3(grey) * vec3(0.30, 0.32, 0.42), picture, ready);
    // The shadow sweeps round like a clock hand.
    let turn = fract(atan2(q.x, -q.y) / 6.2831853 + 1.0);
    let left = gauge.state.x;
    let shaded = smoothstep(-0.004, 0.004, turn - (1.0 - left)) * step(0.001, left);
    face *= mix(1.0, 0.16, shaded);
    let hand = smoothstep(0.02, 0.0, abs(turn - (1.0 - left))) * step(0.001, left);
    face += gauge.color.rgb * hand * 0.7;
    // Just came back. Below zero, it has been waiting and wants to be used.
    let back = max(gauge.state.z, 0.0);
    let want = max(-gauge.state.z, 0.0);
    face *= 1.0 + want * 0.8;
    face += (gauge.color.rgb + 0.35) * back * (0.4 + 0.6 * smoothstep(-0.5, 0.0, hole));
    // Handled by a great many dirty thumbs.
    let thumbs = grime(q * 1.3 + gauge.color.rg * 7.0);
    face *= 1.0 + 0.7 * thumbs;
    face = mix(face, vec3(0.018, 0.014, 0.011), smoothstep(-0.20, 0.02, hole + (thumbs - 0.5) * 0.30) * 0.9);
    out = over(out, face, 1.0 - smoothstep(-soft, soft, hole));

    let across = clamp((edge + 0.16) / 0.16, 0.0, 1.0);
    let n = select(vec2(0.0, sign(q.y)), vec2(sign(q.x), 0.0), abs(q.x) > abs(q.y));
    var metal = iron(n, (across - 0.5) * 2.4, uv * 1.3) * mix(0.45, 1.0, ready);
    metal += gauge.color.rgb * back * 0.8 + vec3(0.75, 0.045, 0.02) * want * (0.35 + 0.65 * thumbs);
    // Studs in the corners.
    let stud = length(abs(q) - 0.79);
    metal = mix(metal, iron(normalize(abs(q) - 0.79 + 0.001) * sign(q), min(stud * 14.0, 1.0), uv), smoothstep(0.1, 0.07, stud));
    let ring = smoothstep(-soft, soft, hole) * (1.0 - smoothstep(-soft, soft, edge));
    out = over(out, metal, ring);

    // How far into the combo the next press is.
    let pips = i32(gauge.kind.y);
    for (var i = 0; i < pips; i += 1) {
        let at = vec2((f32(i) - f32(pips - 1) * 0.5) * 0.3, 0.6);
        let d = length((q - at) * vec2(1.0, 1.0));
        let on = step(f32(i), gauge.state.w);
        let last = step(f32(pips) - 1.5, f32(i));
        let hot = mix(vec3(1.0, 0.85, 0.55), vec3(1.0, 0.45, 0.12), last) * 1.3;
        out = over(out, vec3(0.0), smoothstep(0.13, 0.10, d) * 0.85);
        out = over(out, mix(vec3(0.07, 0.06, 0.05), hot * 0.75, on), smoothstep(0.085, 0.06, d));
    }
    return out;
}

// A trough of liquid between two brass rails, for the boss.
fn bar(uv: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let p = uv * size;
    let t = globals.time;
    let point = min(p.x, size.x - p.x);
    // Tapers to a point at both ends.
    let half = size.y * 0.5 * clamp(point / (size.y * 0.8), 0.0, 1.0);
    let off = abs(p.y - size.y * 0.5);
    let edge = half - off;
    if edge < 0.0 { return vec4(0.0); }
    let c = gauge.color.rgb;
    let murk = noise3(vec3(p * vec2(0.035, 0.09) + vec2(-t * 0.5, 0.0), t * 0.3));
    let round = 1.0 - pow(off / max(half, 1.0), 2.0) * 0.8;
    var color = vec3(0.012, 0.010, 0.014);
    color = mix(color, vec3(0.42, 0.33, 0.24), step(uv.x, gauge.state.y));
    let liquid = c * (0.20 + 1.2 * murk * murk) * round * (0.6 + 0.7 * grime(p * 0.03));
    color = mix(color, liquid, step(uv.x, gauge.state.x));
    color += c * smoothstep(5.0, 0.0, abs(p.x - gauge.state.x * size.x)) * 0.6 * step(0.004, gauge.state.x);
    let rail = 1.0 - smoothstep(2.5, 3.5, edge);
    let metal = iron(vec2(0.0, sign(p.y - size.y * 0.5)), 0.9, uv * vec2(9.0, 1.0));
    return vec4(mix(color, metal, rail), smoothstep(0.0, 1.0, edge));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    var out: vec4<f32>;
    if gauge.kind.x < 0.5 {
        out = globe(in.uv * 2.0 - 1.0);
    } else if gauge.kind.x < 1.5 {
        out = skill(in.uv);
    } else {
        out = bar(in.uv, in.size);
    }
    return vec4(max(out.rgb, vec3(0.0)), out.a);
}
