// What things are made of. Shapes carry no pictures: every vertex has a colour,
// a roughness and a kind of matter, and the fine grain comes from here.

const STONE: i32 = 0;
const BONE: i32 = 1;
const CLOTH: i32 = 2;
const IRON: i32 = 3;
const FLESH: i32 = 4;
const WOOD: i32 = 5;
const EMBER: i32 = 6;
const EARTH: i32 = 7;

struct Grain {
    // Slope of the relief in the space it was sampled in.
    slope: vec3<f32>,
    height: f32,
    // Slow drift, for dirt that comes in patches.
    slow: f32,
}

// Repeats per metre.
fn weave(kind: i32) -> f32 {
    var scales = array<f32, 8>(0.55, 2.6, 2.2, 1.9, 2.4, 1.5, 3.0, 0.8);
    return scales[kind];
}

// How deep each kind of relief bites.
fn bite(kind: i32) -> f32 {
    var deep = array<f32, 8>(1.0, 0.75, 0.8, 0.8, 0.8, 0.95, 0.0, 1.1);
    return deep[kind];
}

// Projected from three sides at `p`, facing `n`.
fn grain(map: texture_2d_array<f32>, smp: sampler, p: vec3<f32>, n: vec3<f32>, kind: i32) -> Grain {
    var w = pow(abs(n), vec3(5.0));
    w /= w.x + w.y + w.z;
    let q = p * weave(kind);
    let x = textureSample(map, smp, q.zy, kind);
    let y = textureSample(map, smp, q.xz, kind);
    let z = textureSample(map, smp, q.xy, kind);
    var out: Grain;
    out.slope = (vec3(0.0, x.y - 0.5, x.x - 0.5) * w.x
        + vec3(y.x - 0.5, 0.0, y.y - 0.5) * w.y
        + vec3(z.x - 0.5, z.y - 0.5, 0.0) * w.z) * 2.0 * bite(kind);
    let sum = x * w.x + y * w.y + z * w.z;
    out.height = sum.z;
    out.slow = sum.w;
    return out;
}

// How much of it is bare metal. Rust and dirt are rough, and are not.
fn metal(kind: i32, rough: f32) -> f32 {
    return select(0.0, 0.85 * (1.0 - smoothstep(0.42, 0.72, rough)), kind == IRON);
}
