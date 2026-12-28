// The instruments at the bottom of the screen: liquid globes and skill plates.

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

// Old brass, lit from the upper left. `bevel` is the slope across its width.
fn brass(n: vec2<f32>, bevel: f32, p: vec2<f32>) -> vec3<f32> {
    let lit = clamp(dot(n * bevel, normalize(vec2(-0.6, -0.8))) * 0.5 + 0.5, 0.0, 1.0);
    let wear = noise3(vec3(p * 14.0, 2.0)) * 0.5 + noise3(vec3(p * 40.0, 5.0)) * 0.5;
    let base = mix(vec3(0.045, 0.026, 0.012), vec3(0.62, 0.40, 0.16), pow(lit, 1.8));
    return base * (0.6 + wear * 0.7) + vec3(1.0, 0.8, 0.5) * pow(lit, 14.0) * 0.6;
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
        var liquid = c * (0.10 + 0.75 * murk * murk + 1.5 * pow(strand, 4.0));
        liquid *= 0.35 + z * 0.95;
        // Brightest just under the surface.
        liquid += c * 0.9 * exp(-max(depth, 0.0) * 9.0);
        liquid += (c + 0.3) * smoothstep(0.035, 0.0, abs(depth)) * 0.9;
        let empty = vec3(0.012, 0.012, 0.018) + c * 0.03 * z;
        var inside = mix(empty, c * 0.5 + 0.12, smoothstep(0.0, 0.01, ghost) * 0.5);
        inside = mix(inside, liquid, smoothstep(-0.01, 0.01, depth));
        inside *= smoothstep(1.04, 0.72, rs) * 0.75 + 0.25;
        // A window somewhere behind you, and light pooling at the bottom.
        let shine = smoothstep(0.42, 0.0, length((s - vec2(-0.32, -0.52)) * vec2(0.9, 1.7)));
        inside += vec3(0.9, 0.95, 1.0) * shine * shine * 0.55;
        inside += c * smoothstep(0.75, 1.0, rs) * smoothstep(-0.2, 0.9, s.y) * 0.5;
        out = over(out, inside, 1.0);
    }

    // The ring that holds it, with claws.
    let turn = atan2(q.y, q.x);
    let claw = pow(abs(cos(turn * 2.0)), 26.0);
    let inner = 0.81 - claw * 0.09;
    let outer = 0.93 + claw * 0.05;
    let across = (r - inner) / (outer - inner);
    if across > -0.2 && across < 1.2 {
        let groove = smoothstep(0.06, 0.0, abs(across - 0.5)) * (1.0 - claw);
        let bead = pow(abs(cos(turn * 24.0)), 3.0) * groove;
        let metal = brass(n, (across - 0.5) * 2.4, q) * (1.0 - groove * 0.75) + vec3(0.6, 0.4, 0.18) * bead * 0.5;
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
    let edge = box_distance(q, 0.92, 0.2);
    let hole = box_distance(q, 0.76, 0.1);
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
    // Just came back.
    face += (gauge.color.rgb + 0.35) * gauge.state.z * (0.4 + 0.6 * smoothstep(-0.5, 0.0, hole));
    face *= 0.55 + 0.45 * smoothstep(0.0, -0.28, hole);
    out = over(out, face, 1.0 - smoothstep(-soft, soft, hole));

    let across = clamp((edge + 0.16) / 0.16, 0.0, 1.0);
    let n = select(vec2(0.0, sign(q.y)), vec2(sign(q.x), 0.0), abs(q.x) > abs(q.y));
    var metal = brass(n, (across - 0.5) * 2.4, uv * 1.3) * mix(0.45, 1.0, ready);
    metal += gauge.color.rgb * gauge.state.z * 0.8;
    // Studs in the corners.
    let stud = length(abs(q) - 0.79);
    metal = mix(metal, brass(normalize(abs(q) - 0.79 + 0.001) * sign(q), min(stud * 14.0, 1.0), uv), smoothstep(0.1, 0.07, stud));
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
        out = over(out, mix(vec3(0.12, 0.10, 0.08), hot, on), smoothstep(0.085, 0.06, d));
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
    color = mix(color, vec3(0.85, 0.7, 0.5) * 0.8, step(uv.x, gauge.state.y));
    let liquid = c * (0.35 + 1.1 * murk) * round + vec3(1.0, 0.8, 0.7) * smoothstep(0.35, 0.1, uv.y) * 0.1;
    color = mix(color, liquid, step(uv.x, gauge.state.x));
    color += c * smoothstep(5.0, 0.0, abs(p.x - gauge.state.x * size.x)) * 1.2 * step(0.004, gauge.state.x);
    let rail = 1.0 - smoothstep(2.5, 3.5, edge);
    let metal = brass(vec2(0.0, sign(p.y - size.y * 0.5)), 0.9, uv * vec2(9.0, 1.0));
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
