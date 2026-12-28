// Every spell, spark, puff of smoke and marking on the floor. One material, so
// it all goes out in a handful of draw calls; the style travels per vertex.

import super::noise::noise3;
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::globals,
};

struct Spell {
    // x: 1 to add light, 0 to cover what is behind.
    mode: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> spell: Spell;

fn cloud(p: vec3<f32>) -> f32 {
    return noise3(p) * 0.55 + noise3(p * 2.1 + 5.0) * 0.3 + noise3(p * 4.3 + 9.0) * 0.15;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let style = i32(in.uv_b.x + 0.5);
    let seed = floor(in.uv_b.y);
    // How far through its life, for particles.
    let age = fract(in.uv_b.y);
    let q = in.uv * 2.0 - 1.0;
    let r = length(q);
    let p = in.world_position.xyz;
    let now = globals.time;
    var color = in.color.rgb;
    var a = in.color.a;

    switch style {
        // Soft dot with a hot heart.
        case 1: {
            let f = max(1.0 - r, 0.0);
            a *= f * f;
            color *= 1.0 + 1.8 * f * f * f;
        }
        // Flame: licked away from below as it ages.
        case 2: {
            let n = cloud(vec3(q.x * 1.5 + seed * 3.7, q.y * 1.1 + now * 0.9 + seed, now * 0.7 + seed));
            let body = 1.0 - r;
            let f = smoothstep(0.0, 0.35, body * 1.25 + n * 0.9 - 0.62 - age * 0.72);
            let heart = smoothstep(0.25, 0.85, body + n * 0.4 - age * 0.9);
            a *= f;
            color = mix(color * vec3(0.75, 0.4, 0.3), color * vec3(1.35, 1.75, 2.1), heart);
        }
        // Smoke, lit from above.
        case 3: {
            let n = cloud(vec3(q * 1.25 + seed * 2.3, seed * 1.7 + age * 0.9));
            a *= smoothstep(0.0, 0.6, 1.0 - r + (n - 0.5) * 1.3 - age * 0.35);
            color *= 0.55 + n * 0.7 - q.y * 0.25;
        }
        // A streak: bright at the front, tapering behind.
        case 4: {
            let along = in.uv.x;
            let thin = abs(q.y) / max(along * 0.9, 0.05);
            a *= max(1.0 - thin, 0.0) * smoothstep(0.0, 0.7, along) * smoothstep(1.0, 0.9, along);
            color *= 1.0 + 2.0 * along * max(1.0 - thin * 2.0, 0.0);
        }
        // Four-pointed glint where a blow lands.
        case 5: {
            let spin = seed * 1.3;
            let c = cos(spin);
            let s = sin(spin);
            let e = abs(vec2(q.x * c - q.y * s, q.x * s + q.y * c));
            let arms = max(0.0, 1.0 - e.x * 1.0 - e.y * 11.0) + max(0.0, 1.0 - e.y * 1.25 - e.x * 11.0);
            let heart = max(0.0, 1.0 - r * 2.6);
            a *= clamp(arms + heart * heart * 1.5, 0.0, 1.0);
            color *= 1.0 + 3.0 * heart;
        }
        // The path of a blade. u runs tail to head, v from hilt to tip.
        case 6: {
            let u = in.uv.x;
            let v = in.uv.y;
            let grain = noise3(vec3(v * 26.0, u * 2.2 - seed, seed));
            let edge = smoothstep(0.0, 0.8, v) * smoothstep(1.0, 0.95, v);
            let tail = pow(u, 1.6);
            a *= edge * tail * (0.35 + 0.9 * grain);
            let rim = smoothstep(0.78, 0.96, v) * smoothstep(1.0, 0.97, v);
            color *= 1.0 + 3.2 * rim * tail;
            a = min(a + rim * tail * in.color.a * 0.6, 1.0);
        }
        // Shock wave. v runs outwards.
        case 7: {
            let v = in.uv.y;
            let n = noise3(vec3(p.xz * 3.4, now * 3.0));
            a *= smoothstep(0.0, 0.85, v) * smoothstep(1.0, 0.93, v) * (0.5 + n * 0.8);
            color *= 1.0 + 1.6 * smoothstep(0.8, 0.94, v);
        }
        // Where not to stand: slow chevrons and a crisp edge.
        case 8: {
            let hatch = abs(fract((p.x + p.z) * 1.1 - now * 0.35) - 0.5);
            let n = noise3(vec3(p.xz * 2.2, now * 0.6));
            a *= 0.42 + 0.22 * smoothstep(0.2, 0.34, hatch) + (n - 0.5) * 0.35;
            color *= 0.8;
        }
        // Venom: a slow boil.
        case 9: {
            let v = in.uv.y;
            let n = cloud(vec3(p.xz * 1.5 + vec2(sin(now * 0.4), cos(now * 0.3)) * 0.4, now * 0.35));
            let ragged = smoothstep(1.0, 0.86, v + (n - 0.5) * 0.35);
            let cell = noise3(vec3(p.xz * 5.0, now * 0.8));
            let bubble = smoothstep(0.76, 0.8, cell) * smoothstep(0.92, 0.84, cell);
            color = mix(color * 0.05, color * 0.26, smoothstep(0.35, 0.75, n)) + color * bubble * 0.6;
            a *= ragged * (0.5 + n * 0.45);
        }
        // Burning ground: a crust with light in the cracks.
        case 10: {
            let v = in.uv.y;
            let n = cloud(vec3(p.xz * 1.7, now * 0.25));
            let crack = 1.0 - smoothstep(0.0, 0.09, abs(n - 0.5));
            let ragged = smoothstep(1.0, 0.8, v + (n - 0.5) * 0.5);
            let pulse = 0.75 + 0.25 * sin(now * 5.0 + p.x * 2.0);
            color = vec3(0.012, 0.007, 0.006) + color * vec3(4.2, 3.2, 1.8) * (crack * pulse + smoothstep(0.62, 0.8, n) * 0.5);
            a *= ragged * 0.92;
        }
        // Frost: crystals reaching outwards.
        case 11: {
            let v = in.uv.y;
            let n = noise3(vec3(p.xz * 6.0, 1.0));
            let s = abs(fract(p.x * 1.3 + p.z * 0.7 + n * 0.5) - 0.5) * abs(fract(p.z * 1.4 - p.x * 0.6 + n * 0.5) - 0.5) * 4.0;
            let line = 1.0 - smoothstep(0.0, 0.16, s);
            let ragged = smoothstep(1.0, 0.75, v + (n - 0.5) * 0.45);
            color = color * (0.10 + 0.22 * n) + vec3(0.5, 0.8, 1.0) * line * 0.38;
            a *= ragged * (0.34 + 0.4 * line);
        }
        // Lightning on the ground.
        case 12: {
            let v = in.uv.y;
            let t = floor(now * 14.0);
            let n = cloud(vec3(p.xz * 1.9, t * 3.1));
            let arc = 1.0 - smoothstep(0.0, 0.035, abs(n - 0.5));
            color = color * (0.2 + 6.0 * arc);
            a *= smoothstep(1.0, 0.8, v) * (0.12 + arc);
        }
        // Oil: black, with a rainbow that will not keep still.
        case 13: {
            let v = in.uv.y;
            let n = cloud(vec3(p.xz * 1.1, now * 0.12));
            let ragged = smoothstep(1.0, 0.94, v + (n - 0.5) * 0.5);
            let film = 0.5 + 0.5 * cos(6.28318 * (n * 3.0 + vec3(0.0, 0.33, 0.67)));
            let sheen = smoothstep(0.42, 0.6, n) * smoothstep(0.78, 0.6, n);
            color = vec3(0.006, 0.005, 0.005) + film * sheen * 0.045;
            a *= ragged * 0.95;
        }
        // Splashes and scorch marks.
        case 14: {
            let n = cloud(vec3(q * 2.3 + seed * 4.1, seed));
            let drops = noise3(vec3(q * 7.0 + seed * 2.0, seed + 3.0));
            let f = 1.0 - r + (n - 0.5) * 1.1;
            a *= max(smoothstep(0.42, 0.52, f), smoothstep(0.8, 0.86, drops) * smoothstep(1.0, 0.6, r));
        }
        // A turning seal, for magic about to happen.
        case 15: {
            let v = r;
            let spin = atan2(q.y, q.x) + now * 0.5;
            let ticks = smoothstep(0.32, 0.4, abs(fract(spin * 3.8197) - 0.5));
            let tri = abs(fract(spin * 0.95493) - 0.5) * 2.0;
            let line = 1.0 - smoothstep(0.0, 0.035, abs(v - mix(0.45, 0.8, tri)));
            let rims = (1.0 - smoothstep(0.0, 0.02, abs(v - 0.96))) + (1.0 - smoothstep(0.0, 0.015, abs(v - 0.82)));
            let runes = ticks * smoothstep(0.84, 0.86, v) * smoothstep(0.94, 0.92, v);
            a *= clamp(line + rims + runes + 0.1 * smoothstep(1.0, 0.9, v), 0.0, 1.0) * step(v, 1.0);
            color *= 1.4;
        }
        // A comet. One unit is the radius of its head, which sits at the origin.
        case 16: {
            let v = vec2((in.uv.x - 0.707) * 5.8, q.y * 1.7);
            let torn = cloud(vec3(v.x * 0.9 + now * 7.0, v.y * 2.2, now * 1.5 + seed));
            let back = clamp(-v.x / 4.1, 0.0, 1.0);
            // The tail narrows, wanders and breaks up.
            let wide = (1.0 - back) * (0.75 + torn * 0.5);
            let side = abs(v.y + (torn - 0.5) * back * 1.6);
            let tail = smoothstep(wide, wide * 0.15, side) * step(v.x, 0.0) * smoothstep(0.15 + back * 0.5, 0.5 + back * 0.5, torn + 0.25);
            let head = smoothstep(1.25, 0.2, length(v) + (torn - 0.5) * 0.5);
            let heart = smoothstep(0.75, 0.1, length(v));
            let f = max(tail * (1.0 - back), head);
            a *= f;
            color = mix(color * vec3(0.8, 0.5, 0.4), color * vec3(1.2, 1.8, 2.2), heart) * (0.6 + 1.2 * f * f);
        }
        default: {}
    }
    a = clamp(a, 0.0, 1.0);
    return vec4(color * a, a * (1.0 - spell.mode.x));
}
