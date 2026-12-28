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
        // Flame: a tongue, narrow at the tip, torn off as it ages.
        case 2: {
            let up = in.uv.y * -1.0 + 1.0;
            let sway = (cloud(vec3(up * 1.7 - now * 1.6, seed * 3.1, now * 0.5)) - 0.5) * up * 1.1;
            let n = cloud(vec3(q.x * 2.1 + seed * 3.7, up * 2.6 - now * 2.4 + seed, now * 0.6 + seed));
            let wide = 0.62 * smoothstep(0.0, 0.22, up) * pow(max(1.0 - up, 0.0), 0.65) * (1.15 - age * 0.55);
            let body = wide - abs(q.x + sway);
            let f = smoothstep(0.0, 0.26, body + (n - 0.62) * 0.55 - age * 0.10);
            let heart = smoothstep(0.12, 0.42, body - up * 0.22 + (n - 0.5) * 0.3 - age * 0.25);
            a *= f * smoothstep(0.0, 0.34, up);
            color = mix(color * vec3(0.55, 0.20, 0.12), color * vec3(1.35, 1.6, 1.4), heart);
        }
        // Smoke, lit from above.
        case 3: {
            let n = cloud(vec3(q * 1.25 + seed * 2.3, seed * 1.7 + age * 0.9));
            a *= smoothstep(0.05, 0.75, 1.0 - r + (n - 0.5) * 1.7 - age * 0.35) * smoothstep(1.0, 0.8, r);
            color *= 0.40 + n * 0.75 - q.y * 0.30;
        }
        // A streak: bright at the front, tapering behind.
        case 4: {
            let along = in.uv.x;
            let thin = abs(q.y) / max(along * 0.9, 0.05);
            a *= max(1.0 - thin, 0.0) * smoothstep(0.0, 0.7, along) * smoothstep(1.0, 0.9, along);
            color *= 1.0 + 2.0 * along * max(1.0 - thin * 2.0, 0.0);
        }
        // A ragged tear of light where a blow lands.
        case 5: {
            let way = q / max(r, 0.001);
            let torn = noise3(vec3(way * 3.6, seed * 1.7)) * 0.65 + noise3(vec3(way * 9.0, seed)) * 0.35;
            let reach = 0.12 + 0.95 * pow(torn, 2.2);
            let f = smoothstep(reach, reach * 0.35, r);
            a *= f;
            color *= 0.7 + 1.8 * smoothstep(0.35, 0.0, r);
        }
        // The path of a blade. u runs tail to head, v from hilt to tip.
        case 6: {
            let u = in.uv.x;
            let v = in.uv.y;
            let grain = noise3(vec3(v * 26.0, u * 2.2 - seed, seed));
            let edge = smoothstep(0.0, 0.8, v) * smoothstep(1.0, 0.95, v);
            let tail = pow(u, 1.6);
            a *= edge * tail * (0.10 + 1.1 * grain * grain);
            let rim = smoothstep(0.78, 0.96, v) * smoothstep(1.0, 0.97, v);
            color *= 0.8 + 2.4 * rim * tail;
            a = min(a + rim * tail * in.color.a * 0.6, 1.0);
        }
        // Shock wave. v runs outwards.
        case 7: {
            let v = in.uv.y;
            let n = noise3(vec3(p.xz * 3.4, now * 3.0));
            a *= smoothstep(0.0, 0.85, v) * smoothstep(1.0, 0.93, v) * smoothstep(0.35, 0.75, n) * 0.9;
            color *= 1.0 + 1.6 * smoothstep(0.8, 0.94, v);
        }
        // Where not to stand: slow chevrons and a crisp edge.
        case 8: {
            let hatch = abs(fract((p.x + p.z) * 1.1 - now * 0.35) - 0.5);
            let n = noise3(vec3(p.xz * 2.2, now * 0.6));
            a *= 0.42 + 0.22 * smoothstep(0.2, 0.34, hatch) + (n - 0.5) * 0.35;
            // Wet, and not evenly.
            color *= 0.10 + 0.34 * n;
        }
        // Venom: a slow boil.
        case 9: {
            let v = in.uv.y;
            let n = cloud(vec3(p.xz * 1.5 + vec2(sin(now * 0.4), cos(now * 0.3)) * 0.4, now * 0.35));
            let ragged = smoothstep(1.0, 0.86, v + (n - 0.5) * 0.35);
            let cell = noise3(vec3(p.xz * 5.0, now * 0.8));
            let bubble = smoothstep(0.76, 0.8, cell) * smoothstep(0.92, 0.84, cell);
            color = mix(color * 0.03, color * 0.17, smoothstep(0.35, 0.75, n)) + color * bubble * 0.35;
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
            color = vec3(0.006, 0.005, 0.005) + film * sheen * vec3(0.012, 0.009, 0.010);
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
            // Scratched into the floor by somebody in a hurry.
            let scrape = smoothstep(0.30, 0.62, noise3(vec3(p.xz * 5.5, 3.0))) * (0.6 + 0.4 * noise3(vec3(p.xz * 23.0, 9.0)));
            a *= clamp((line + rims + runes) * scrape + 0.08 * smoothstep(1.0, 0.9, v), 0.0, 1.0) * step(v, 1.0);
            color *= 1.3;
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
        // An executioner's blade, hanging point down. v runs downwards.
        case 17: {
            let wear = (noise3(vec3(q * 7.0, 4.0)) - 0.5) * 0.07;
            let x = abs(q.x) + wear;
            let blade = max(x - 0.13 * smoothstep(0.98, 0.45, q.y), max(-0.42 - q.y, q.y - 0.98));
            let guard = max(x - 0.40, abs(q.y + 0.46 - x * 0.16) - 0.065);
            let grip = max(x - 0.055, abs(q.y + 0.68) - 0.2);
            let knob = length(q - vec2(0.0, -0.90)) - 0.095 + wear;
            let d = min(min(blade, guard), min(grip, knob));
            let edge = smoothstep(0.03, -0.03, d);
            let halo = smoothstep(0.16, 0.0, d);
            color = mix(vec3(0.0), color * (0.75 + 0.5 * smoothstep(0.02, 0.0, abs(q.x))), edge);
            a *= max(edge, halo * 0.8);
        }
        // The well the hired help climbs out of: arms winding down into nothing.
        case 18: {
            let turn = atan2(q.y, q.x);
            let depth = 1.0 / (r + 0.16);
            let wind = turn * 3.0 + depth * 2.6 - now * 1.15;
            let around = vec2(cos(turn + depth * 0.9 - now * 0.35), sin(turn + depth * 0.9 - now * 0.35));
            let mist = cloud(vec3(around * (1.4 + r * 2.4), depth * 1.3 - now * 0.7));
            let arm = pow(0.5 + 0.5 * sin(wind + (mist - 0.5) * 5.5), 2.4);
            let fine = pow(1.0 - abs(mist * 2.0 - 1.0), 9.0);
            let far = smoothstep(0.05, 0.62, r);
            let stars = smoothstep(0.80, 0.93, noise3(vec3(around * r * 26.0, depth * 4.0 - now * 2.2)));
            let rim = smoothstep(0.78, 0.96, r + (mist - 0.5) * 0.16);
            let light = arm * (0.12 + 0.75 * mist) * far + fine * 0.55 * far + rim * 0.8 + stars * 0.9;
            color = mix(color * vec3(0.55, 0.45, 1.15), color * vec3(1.9, 1.6, 1.35), clamp(light * light, 0.0, 1.0)) * light;
            a *= smoothstep(1.0, 0.965, r);
        }
        default: {}
    }
    a = clamp(a, 0.0, 1.0);
    return vec4(color * a, a * (1.0 - spell.mode.x));
}
