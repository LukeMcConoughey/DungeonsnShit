//! Colour, dirt and wear. Nothing here is painted by hand: edges are rubbed
//! bright, hollows hold filth, and shadow gathers where light cannot reach,
//! all worked out from the shape itself.

use crate::form::{Form, noise, rough, v};
use das_art::Matter;
use glam::Vec3;

pub type Rgb = [f32; 3];

#[derive(Clone, Copy, Debug)]
pub struct Paint {
    pub matter: Matter,
    pub base: Rgb,
    /// Drifts towards this in patches.
    pub alt: Rgb,
    /// What collects in the hollows.
    pub deep: Rgb,
    /// What shows where edges are rubbed.
    pub edge: Rgb,
    pub rough: f32,
    /// How much of the edges are worn, 0 to 1.
    pub wear: f32,
    /// A second filth in runs and spatters, and how much of the surface it takes.
    pub stain: Rgb,
    pub stained: f32,
}

const BLACK: Rgb = [0.03, 0.025, 0.022];

impl Paint {
    pub const fn new(matter: Matter, base: Rgb, alt: Rgb, rough: f32) -> Self {
        Self { matter, base, alt, deep: BLACK, edge: base, rough, wear: 0.0, stain: BLACK, stained: 0.0 }
    }
    pub const fn deep(self, deep: Rgb) -> Self {
        Self { deep, ..self }
    }
    pub const fn edge(self, edge: Rgb, wear: f32) -> Self {
        Self { edge, wear, ..self }
    }
    pub const fn stain(self, stain: Rgb, stained: f32) -> Self {
        Self { stain, stained, ..self }
    }
}

pub const BLOOD: Rgb = [0.20, 0.018, 0.014];
pub const RUST: Rgb = [0.27, 0.12, 0.055];
pub const SOOT: Rgb = [0.045, 0.04, 0.04];
pub const SLIME: Rgb = [0.10, 0.13, 0.05];

/// Black iron, pitted and rusting, bright only where it is rubbed.
pub const IRON: Paint = Paint::new(Matter::Iron, [0.20, 0.20, 0.21], [0.13, 0.12, 0.125], 0.42)
    .edge([0.52, 0.51, 0.50], 0.8)
    .deep([0.05, 0.035, 0.03])
    .stain(RUST, 0.38);
pub const STEEL: Paint = Paint::new(Matter::Iron, [0.36, 0.36, 0.37], [0.25, 0.25, 0.26], 0.34)
    .edge([0.72, 0.71, 0.68], 0.9)
    .deep([0.07, 0.05, 0.045])
    .stain(BLOOD, 0.25);
pub const BRASS: Paint = Paint::new(Matter::Iron, [0.36, 0.25, 0.11], [0.22, 0.17, 0.09], 0.42)
    .edge([0.78, 0.60, 0.30], 0.8)
    .deep([0.05, 0.05, 0.03])
    .stain([0.10, 0.17, 0.13], 0.3);
pub const LEATHER: Paint = Paint::new(Matter::Wood, [0.21, 0.145, 0.10], [0.13, 0.095, 0.075], 0.66)
    .edge([0.42, 0.30, 0.21], 0.6)
    .stain(SOOT, 0.3);
pub const TIMBER: Paint = Paint::new(Matter::Wood, [0.25, 0.185, 0.13], [0.155, 0.125, 0.10], 0.85)
    .edge([0.42, 0.33, 0.24], 0.6)
    .deep([0.025, 0.02, 0.018])
    .stain(SLIME, 0.22);
/// Bone that has lain in dirty water.
pub const BONE: Paint = Paint::new(Matter::Bone, [0.50, 0.43, 0.32], [0.33, 0.26, 0.18], 0.62)
    .edge([0.68, 0.61, 0.47], 0.6)
    .deep([0.075, 0.05, 0.035])
    .stain([0.17, 0.10, 0.06], 0.35);
/// Skin with nobody in it.
pub const CORPSE: Paint = Paint::new(Matter::Flesh, [0.33, 0.30, 0.25], [0.24, 0.24, 0.20], 0.48)
    .deep([0.12, 0.045, 0.04])
    .edge([0.43, 0.38, 0.31], 0.4)
    .stain([0.19, 0.09, 0.09], 0.4);
pub const GORE: Paint = Paint::new(Matter::Flesh, [0.24, 0.045, 0.035], [0.14, 0.03, 0.03], 0.24)
    .deep([0.05, 0.008, 0.008])
    .edge([0.40, 0.13, 0.10], 0.4);
pub const LINEN: Paint = Paint::new(Matter::Cloth, [0.27, 0.24, 0.20], [0.19, 0.165, 0.14], 0.95)
    .edge([0.36, 0.32, 0.27], 0.4)
    .deep([0.05, 0.04, 0.035])
    .stain([0.11, 0.075, 0.05], 0.4);
pub const STONE: Paint = Paint::new(Matter::Stone, [0.265, 0.255, 0.245], [0.19, 0.185, 0.185], 0.86)
    .edge([0.40, 0.385, 0.36], 0.6)
    .deep([0.035, 0.032, 0.03])
    .stain([0.12, 0.12, 0.085], 0.35);

const fn shade(c: Rgb, k: f32) -> Rgb {
    [c[0] * k, c[1] * k, c[2] * k]
}

/// Dyed cloth, long faded.
pub const fn cloth(base: Rgb) -> Paint {
    Paint::new(Matter::Cloth, base, shade(base, 0.6), 0.94)
        .edge(shade(base, 1.55), 0.45)
        .deep(shade(base, 0.16))
        .stain([0.07, 0.05, 0.035], 0.34)
}

/// Light of a given colour. Brightness is the game's business.
pub const fn ember(color: Rgb) -> Paint {
    Paint::new(Matter::Ember, color, color, 1.0)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Colour with roughness, and how open the point is to light.
pub fn apply(
    paint: &Paint,
    form: &Form,
    near: &dyn Fn(Vec3) -> f32,
    p: Vec3,
    n: Vec3,
    step: f32,
) -> ([u8; 4], f32) {
    if paint.matter == Matter::Ember {
        return ([byte(paint.base[0]), byte(paint.base[1]), byte(paint.base[2]), 255], 1.0);
    }
    // Ridges curve away on every side, hollows curve towards.
    let side = n.any_orthonormal_vector();
    let other = n.cross(side);
    let curve =
        |r: f32| [side, -side, other, -other].iter().map(|t| form.at(p + *t * r)).sum::<f32>() / (4.0 * r);
    let (tight, wide) = (curve(step * 1.2), curve(step * 4.0));
    let mut hidden = 0.0;
    let mut weight = 0.0;
    for (h, w) in [(0.02f32, 1.0f32), (0.05, 0.9), (0.11, 0.7), (0.24, 0.5)] {
        // A little more from above, where the light is.
        let q = p + (n + v(0.0, 0.25, 0.0)).normalize() * h;
        hidden += w * (1.0 - near(q) / h).clamp(0.0, 1.0);
        weight += w;
    }
    let open = (1.0 - hidden / weight * 1.15).clamp(0.0, 1.0);
    let patch = rough(p * 6.5, 3) * 0.7 + noise(p * 31.0, 5) * 0.3;
    let mut c = mix(paint.base, paint.alt, 0.5 + patch * 1.1);
    let grain = 1.0 + noise(p * 70.0, 8) * 0.10;
    c = c.map(|c| c * grain);
    // Runs of filth: stretched downwards, and thicker in the hollows.
    let run = rough(v(p.x * 11.0, p.y * 3.2, p.z * 11.0), 21) + rough(p * 4.0, 27) * 0.6 - wide * 0.9;
    let run = smooth(0.62 - paint.stained * 1.15, 0.95 - paint.stained * 0.9, run)
        * f32::from(u8::from(paint.stained > 0.0));
    c = mix(c, paint.stain, run * 0.85);
    let rub = smooth(0.10, 0.42, tight + noise(p * 24.0, 11) * 0.12) * paint.wear;
    c = mix(c, paint.edge, rub * (1.0 - run * 0.5));
    let hollow = smooth(0.04, 0.42, -wide * 0.8 - tight * 0.4 + (1.0 - open) * 0.42 - 0.04);
    c = mix(c, paint.deep, hollow * 0.85);
    let rough = (paint.rough + run * 0.28 - rub * 0.12 + patch * 0.10).clamp(0.08, 1.0);
    ([byte(c[0]), byte(c[1]), byte(c[2]), byte(rough)], open)
}

fn byte(c: f32) -> u8 {
    (c.clamp(0.0, 1.0) * 255.0).round() as u8
}
