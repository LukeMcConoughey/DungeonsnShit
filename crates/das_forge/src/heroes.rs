//! The three who go down. Also the anatomy and tailoring that everyone shares.
//!
//! References: transi tombs, Gothic field armour, seventeenth-century plague
//! dress, burnt chapels. Long bodies, small heads, heavy shapes at the
//! shoulder, faces that are never quite seen.

use crate::{
    Model,
    form::{Form, all as join, ball, block, chain, drum, egg, hoop, limb, noise, plate, poly, rough, v},
    on,
    paint::{BLOOD, BONE, BRASS, CORPSE, IRON, LEATHER, LINEN, Paint, Rgb, SOOT, STEEL, cloth, ember},
};
use das_art::Matter;
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::{PI, TAU};

pub const FINE: f32 = 0.0065;
pub const FAIR: f32 = 0.010;
pub const LEG_L: [&str; 3] = ["upperleg.l", "lowerleg.l", "hips"];
pub const ARM_L: [&str; 3] = ["upperarm.l", "lowerarm.l", "chest"];
pub const TRUNK: [&str; 3] = ["hips", "spine", "chest"];
pub const ROBE: [&str; 7] =
    ["hips", "skirt.f", "skirt.b", "upperleg.l", "upperleg.r", "lowerleg.l", "lowerleg.r"];
pub const CLOAK: [&str; 4] = ["chest", "cloak.a", "cloak.b", "cloak.c"];
/// Where the head turns, and where the eyes are above it.
pub const NECK: Vec3 = Vec3::new(0.0, 1.655, 0.0);

pub fn all() -> Vec<Model> {
    vec![
        warden(),
        ashcaller(),
        gravestalker(),
        watchman(),
        pilgrim(),
        regalia(warden(), "Vane", Regalia { cloth: [0.30, 0.255, 0.20], rays: Rays::Plume }),
        regalia(ashcaller(), "Regent", Regalia { cloth: [0.40, 0.125, 0.030], rays: Rays::Candles }),
        regalia(gravestalker(), "Huntsman", Regalia { cloth: [0.080, 0.120, 0.070], rays: Rays::Antlers }),
        regalia(
            crate::fiends::mourner(),
            "Saint",
            Regalia { cloth: [0.255, 0.270, 0.285], rays: Rays::Halo },
        ),
    ]
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Hanging cloth: a tube that widens, folds and ends in rags.
pub struct Drape {
    pub top: (f32, f32),
    pub foot: (f32, f32),
    /// Depth against width.
    pub flat: f32,
    pub folds: f32,
    pub deep: f32,
    /// How far up the tears reach.
    pub rags: f32,
    /// Half the angle it covers, from the back. PI goes all the way round.
    pub wrap: f32,
    pub back: f32,
    pub thick: f32,
    pub seed: u32,
}

impl Drape {
    pub const SKIRT: Self = Self {
        top: (1.06, 0.15),
        foot: (0.45, 0.25),
        flat: 0.8,
        folds: 9.0,
        deep: 0.022,
        rags: 0.2,
        wrap: PI,
        back: 0.0,
        thick: 0.012,
        seed: 1,
    };

    pub fn hang(self) -> Form {
        let wide = self.top.1.max(self.foot.1) + self.deep * 2.0 + 0.02;
        let deep = wide * self.flat.max(1.0) + self.back.abs();
        let lo = v(-wide, self.foot.0 - 0.03, -deep);
        let hi = v(wide, self.top.0 + 0.03, deep);
        Form::new(lo, hi, move |p| {
            let t = ((self.top.0 - p.y) / (self.top.0 - self.foot.0)).clamp(0.0, 1.0);
            let q = Vec2::new(p.x, (p.z + self.back * t) / self.flat);
            let a = q.x.atan2(-q.y);
            let s = self.seed as f32;
            let sway = noise(v(a * 1.3, p.y * 1.4, s), self.seed) * 1.1;
            let fold = (a * self.folds + sway * 2.0).cos() * self.deep * (0.25 + 0.75 * t);
            let creased = noise(v(a * 5.0, p.y * 7.0, s), self.seed + 9) * self.deep * 0.35;
            let r = self.top.1 + (self.foot.1 - self.top.1) * t.powf(0.8) + fold + creased;
            let d = (q.length() - r).abs() - self.thick * 0.9;
            // The hem: long shreds, each a different length.
            let shred = noise(v(a * 6.0, s, 0.0), self.seed + 3).abs() * 0.7
                + noise(v(a * 17.0, s, 0.0), self.seed + 4).abs() * 0.5;
            let hem = self.foot.0 + shred * self.rags - p.y;
            // Moth and flame.
            let holes = 0.03 - (rough(v(a * 2.6, p.y * 5.5, s), self.seed + 5) + 0.86 - t * 0.22) * 0.09;
            let side = (a.abs() - self.wrap + noise(v(p.y * 8.0, s, a.signum()), 4) * 0.12) * r;
            let cut = hem.max(holes).max(p.y - self.top.0);
            let cut = if self.wrap >= PI { cut } else { cut.max(side) };
            d.max(cut) * 0.72
        })
    }
}

/// A closed fist around something that runs along z.
pub fn fist(big: f32) -> Form {
    let c = v(0.81, 1.545, 0.0);
    let mut parts = vec![block(c + v(0.028, 0.004, 0.0), v(0.046, 0.021, 0.043) * big, 0.018)];
    for i in 0..4 {
        let z = (i as f32 - 1.5) * 0.0215 * big;
        let long = [0.9, 1.0, 0.97, 0.82][i as usize] * big;
        let a = c + v(0.066, 0.006, z);
        parts.push(chain(
            &[
                (a, 0.0125 * big),
                (a + v(0.034 * long, -0.012, 0.0), 0.0115 * big),
                (a + v(0.026 * long, -0.046, 0.0), 0.0105 * big),
                (a + v(-0.008, -0.052, 0.0), 0.009 * big),
            ],
            0.005,
        ));
    }
    parts.push(chain(
        &[
            (c + v(0.0, -0.005, 0.04 * big), 0.014 * big),
            (c + v(0.035, -0.03, 0.056 * big), 0.0125 * big),
            (c + v(0.056, -0.052, 0.034 * big), 0.010 * big),
        ],
        0.005,
    ));
    join(parts, 0.008)
}

/// Open, clawed, and with too many joints.
pub fn claw(big: f32, nails: f32) -> (Form, Form) {
    let c = v(0.81, 1.545, 0.0);
    let mut flesh = vec![block(c + v(0.025, 0.0, 0.0), v(0.045, 0.016, 0.036) * big, 0.014)];
    let mut horn = Vec::new();
    for i in 0..5 {
        let thumb = i == 4;
        let z = if thumb { 0.045 * big } else { (i as f32 - 1.5) * 0.023 * big };
        let spread = if thumb { 0.05 } else { (i as f32 - 1.5) * 0.013 } * big;
        let a = c + v(if thumb { 0.0 } else { 0.06 * big }, 0.0, z);
        let long = if thumb { 0.6 } else { [0.88, 1.0, 0.96, 0.84][i as usize] } * big;
        let b = a + v(0.052 * long, 0.012, spread * 0.6);
        let d = b + v(0.044 * long, -0.022, spread * 0.4);
        let e = d + v(0.020 * long, -0.036, 0.0);
        flesh.push(chain(&[(a, 0.0105), (b, 0.0095), (d, 0.0085), (e, 0.007)], 0.004));
        horn.push(limb(e, e + v(-0.012, -nails, 0.0), 0.0065, 0.0012));
    }
    (join(flesh, 0.010), join(horn, 0.0))
}

/// A skull with its chin at the neck. No jaw.
pub fn skull() -> Form {
    let brain = egg(v(0.0, 0.150, -0.018), v(0.073, 0.078, 0.094));
    let brow = egg(v(0.0, 0.128, 0.050), v(0.060, 0.020, 0.026));
    let cheek = limb(v(0.030, 0.088, 0.058), v(0.062, 0.100, 0.012), 0.013, 0.009).both();
    let face = block(v(0.0, 0.082, 0.040), v(0.032, 0.045, 0.030), 0.018);
    let teeth = block(v(0.0, 0.044, 0.050), v(0.027, 0.012, 0.022), 0.010);
    let mut all = join([brain, brow, face, cheek, teeth], 0.022);
    let eye = egg(v(0.029, 0.110, 0.074), v(0.0215, 0.0195, 0.034)).both();
    let nose = poly(vec![Vec2::new(-0.011, 0.066), Vec2::new(0.011, 0.066), Vec2::new(0.0, 0.098)]);
    all = all
        .cut(&eye, 0.008)
        .cut(&plate(Vec2::new(-0.02, 0.06), Vec2::new(0.02, 0.1), 0.08, 0.03, 0.001, nose), 0.003);
    let temple = egg(v(0.082, 0.128, 0.018), v(0.018, 0.032, 0.036)).both();
    all = all.cut(&temple, 0.02);
    for i in 0..7 {
        let a = (i as f32 - 3.0) * 0.30;
        let gap = limb(
            v(a.sin() * 0.032, 0.03, 0.036 + a.cos() * 0.036),
            v(a.sin() * 0.032, 0.052, 0.036 + a.cos() * 0.036),
            0.0018,
            0.0012,
        );
        all = all.cut(&gap, 0.002);
    }
    all.lumpy(0.03, 0.0016, 4)
}

pub fn jaw() -> Form {
    let side = chain(
        &[(v(0.056, 0.085, -0.005), 0.008), (v(0.050, 0.030, 0.008), 0.011), (v(0.018, 0.004, 0.066), 0.011)],
        0.01,
    )
    .both();
    let chin = egg(v(0.0, 0.006, 0.066), v(0.022, 0.012, 0.012));
    let teeth = join(
        (0..6).map(|i| {
            let a = (i as f32 - 2.5) * 0.30;
            limb(
                v(a.sin() * 0.033, 0.012, 0.034 + a.cos() * 0.035),
                v(a.sin() * 0.032, 0.030, 0.034 + a.cos() * 0.036),
                0.0048,
                0.0035,
            )
        }),
        0.001,
    );
    join([side, chin, teeth], 0.008)
}

pub fn head_at(f: &Form, size: f32) -> Form {
    f.sized(size).moved(NECK + v(0.0, 0.005, 0.0))
}

/// A cloth hood with a deep opening. Whoever is inside stays there.
pub fn hood(big: f32, droop: f32) -> Form {
    let outer = egg(v(0.0, 0.135, -0.015), v(0.112, 0.145, 0.135))
        .and(&limb(v(0.0, 0.20, -0.06), v(0.0, 0.16, -0.17 - droop), 0.08, 0.02), 0.09)
        .and(&limb(v(0.0, 0.0, -0.02), v(0.0, -0.05, -0.02), 0.10, 0.145), 0.07)
        .and(&limb(v(0.0, 0.245, 0.03), v(0.0, 0.205, 0.125), 0.05, 0.022), 0.05);
    let inner = egg(v(0.0, 0.118, 0.035), v(0.086, 0.118, 0.118))
        .and(&egg(v(0.0, 0.11, 0.14), v(0.077, 0.108, 0.10)), 0.03);
    outer
        .cut(&inner, 0.012)
        .worn(0.012, |p| {
            let a = p.x.atan2(p.z);
            (a * 9.0 + p.y * 22.0 + noise(p * 9.0, 3) * 2.0).cos() * 0.0035 + rough(p * 14.0, 6) * 0.007
        })
        .sized(big)
}

/// Legs of a grown body. `r` is thickness of thigh and calf.
pub fn leg(thigh: f32, calf: f32) -> Form {
    join(
        [
            limb(v(0.10, 1.02, 0.0), v(0.10, 0.60, 0.006), thigh, thigh * 0.66),
            limb(v(0.10, 0.60, 0.006), v(0.10, 0.36, -0.018), calf * 0.92, calf),
            limb(v(0.10, 0.40, -0.02), v(0.10, 0.12, -0.022), calf * 0.98, calf * 0.60),
        ],
        0.04,
    )
}

pub fn boot(big: f32) -> Form {
    join(
        [
            limb(v(0.10, 0.30, -0.020), v(0.10, 0.09, -0.024), 0.056 * big, 0.050 * big),
            egg(v(0.10, 0.045, 0.02), v(0.047, 0.045, 0.095) * big),
            egg(v(0.102, 0.034, 0.105), v(0.046, 0.034, 0.062) * big),
        ],
        0.04,
    )
    .within(&block(v(0.1, 0.25, 0.05), v(0.2, 0.25, 0.3), 0.0))
}

/// A foot with nothing on it.
pub fn bare(big: f32) -> Form {
    let mut all = vec![
        limb(v(0.10, 0.20, -0.021), v(0.10, 0.09, -0.024), 0.034 * big, 0.035 * big),
        egg(v(0.10, 0.042, -0.045), v(0.032, 0.040, 0.036) * big),
        limb(v(0.10, 0.075, -0.01), v(0.10, 0.030, 0.095), 0.036 * big, 0.022 * big),
    ];
    for i in 0..5 {
        let x = 0.066 + i as f32 * 0.0165;
        let l = 0.155 - i as f32 * 0.008;
        all.push(limb(v(x * 0.7 + 0.03, 0.036, 0.085), v(x, 0.013, l), 0.0145 * big, 0.0095));
    }
    join(all, 0.018)
}

pub const FOOT_L: [&str; 3] = ["lowerleg.l", "foot.l", "toes.l"];

/// Arm along x, from shoulder to wrist.
pub fn arm(upper: f32, fore: f32) -> Form {
    join(
        [
            egg(v(0.195, 1.545, 0.0), v(upper * 1.35, upper * 1.3, upper * 1.35)),
            limb(v(0.19, 1.545, 0.0), v(0.47, 1.545, -0.004), upper, upper * 0.76),
            limb(v(0.48, 1.545, -0.006), v(0.60, 1.545, 0.0), fore * 0.9, fore),
            limb(v(0.58, 1.545, 0.0), v(0.80, 1.545, 0.0), fore, fore * 0.58),
        ],
        0.035,
    )
}

/// Trunk of a grown body.
pub fn trunk(wide: f32) -> Form {
    join(
        [
            egg(v(0.0, 1.42, -0.005), v(0.165 * wide, 0.165, 0.115 * wide)),
            egg(v(0.0, 1.20, 0.0), v(0.125 * wide, 0.16, 0.088 * wide)),
            egg(v(0.0, 1.03, 0.0), v(0.150 * wide, 0.105, 0.105 * wide)),
            limb(v(-0.15, 1.545, -0.005), v(0.15, 1.545, -0.005), 0.062 * wide, 0.062 * wide),
            limb(v(0.0, 1.55, -0.008), v(0.0, 1.69, 0.004), 0.056, 0.050),
        ],
        0.07,
    )
}

/// Overlapping plates down a limb, each a little cone.
fn lames(from: Vec3, to: Vec3, r: (f32, f32), count: usize, flare: f32) -> Form {
    let axis = (to - from).normalize();
    let turn = glam::Quat::from_rotation_arc(Vec3::Y, axis);
    let long = from.distance(to) / count as f32;
    join(
        (0..count).map(|i| {
            let t = (i as f32 + 0.5) / count as f32;
            let k = r.0 + (r.1 - r.0) * t;
            drum(Vec3::ZERO, long * 0.62, k, k + flare, 0.004).turned(turn).moved(from.lerp(to, t))
        }),
        0.002,
    )
}

fn rivets(at: impl IntoIterator<Item = Vec3>, r: f32) -> Form {
    join(at.into_iter().map(|p| ball(p, r)), 0.0)
}

/// Links along a curve.
pub fn links(points: &[Vec3], size: f32) -> Form {
    let mut all = Vec::new();
    let mut flip = false;
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let count = (a.distance(b) / (size * 1.55)).ceil().max(1.0) as usize;
        for i in 0..count {
            let c = a.lerp(b, (i as f32 + 0.5) / count as f32);
            let along = (b - a).normalize();
            let q = glam::Quat::from_rotation_arc(Vec3::X, along)
                * glam::Quat::from_rotation_x(if flip { PI * 0.5 } else { 0.0 });
            flip = !flip;
            all.push(
                hoop(Vec3::ZERO, size * 0.62, Vec2::splat(size * 0.2))
                    .stretched(v(1.35, 1.0, 0.9))
                    .turned(q)
                    .moved(c),
            );
        }
    }
    join(all, 0.0)
}

/// Points along a sagging line.
pub fn sag(a: Vec3, b: Vec3, by: f32, count: usize) -> Vec<Vec3> {
    (0..=count)
        .map(|i| {
            let t = i as f32 / count as f32;
            a.lerp(b, t) - Vec3::Y * by * 4.0 * t * (1.0 - t)
        })
        .collect()
}

const OXBLOOD: Rgb = [0.26, 0.070, 0.058];

/// The Warden: a jailer walled into his own armour. The helm has been
/// hammered shut, the shield is a coffin lid.
fn warden() -> Model {
    warden_in(true)
}

fn warden_in(crowned: bool) -> Model {
    let cuirass = trunk(1.12)
        .swell(0.012)
        .and(&egg(v(0.0, 1.43, 0.035), v(0.15, 0.14, 0.105)), 0.05)
        // A keel down the middle, and flutes that spread from the waist.
        .worn(0.014, |p| {
            let keel = (1.0 - p.x.abs() * 22.0).max(0.0) * 0.012 * f32::from(u8::from(p.z > 0.0));
            let a = p.x.atan2((p.y - 0.98).max(0.05));
            keel + (a * 26.0).cos().max(0.2) * 0.0035 * smooth(1.15, 1.3, p.y)
        })
        .within(&block(v(0.0, 1.35, 0.0), v(0.4, 0.23, 0.3), 0.0))
        .lumpy(0.05, 0.004, 12);
    let faulds = join(
        (0..4).map(|i| {
            let y = 1.10 - i as f32 * 0.048;
            drum(v(0.0, y, 0.0), 0.034, 0.182 + i as f32 * 0.012, 0.158 + i as f32 * 0.011, 0.004)
                .stretched(v(1.0, 1.0, 0.76))
        }),
        0.002,
    )
    .cut(&drum(v(0.0, 1.0, 0.0), 0.2, 0.15, 0.14, 0.0).stretched(v(1.0, 1.0, 0.7)), 0.004)
    .lumpy(0.04, 0.003, 14);
    let gorget = join(
        [
            drum(v(0.0, 1.615, 0.0), 0.045, 0.118, 0.090, 0.006).stretched(v(1.0, 1.0, 0.95)),
            hoop(v(0.0, 1.655, 0.0), 0.094, Vec2::splat(0.010)),
        ],
        0.006,
    );
    let shoulder = |big: f32, seed: u32| {
        join(
            (0..4).map(|i| {
                let k = i as f32;
                egg(
                    v(0.215 + k * 0.040, 1.575 - k * 0.016, 0.0),
                    v(0.088 - k * 0.006, 0.090 - k * 0.007, 0.118 - k * 0.009) * big,
                )
                .cut(&egg(v(0.205 + k * 0.034, 1.535 - k * 0.02, 0.0), v(0.088, 0.080, 0.112) * big), 0.004)
            }),
            0.003,
        )
        .lumpy(0.04, 0.004, seed)
    };
    let spikes = join(
        [(0.20, 0.0, 0.17), (0.26, 0.055, 0.12), (0.26, -0.055, 0.12)]
            .map(|(x, z, l)| limb(v(x, 1.66, z), v(x + l * 0.42, 1.66 + l * 0.85, z * 1.9), 0.017, 0.002)),
        0.0,
    );
    let vambrace = lames(v(0.53, 1.545, 0.0), v(0.775, 1.545, 0.0), (0.056, 0.044), 3, 0.009)
        .and(&egg(v(0.485, 1.545, -0.01), v(0.056, 0.060, 0.062)), 0.006)
        .and(&limb(v(0.485, 1.545, -0.05), v(0.485, 1.55, -0.105), 0.024, 0.004), 0.012);
    let rerebrace = lames(v(0.30, 1.545, 0.0), v(0.455, 1.545, 0.0), (0.066, 0.056), 2, 0.006);
    let gauntlet =
        fist(1.18).and(&lames(v(0.755, 1.545, 0.0), v(0.835, 1.55, 0.0), (0.045, 0.056), 2, 0.010), 0.004);
    let greave = lames(v(0.10, 0.52, 0.0), v(0.10, 0.14, -0.02), (0.075, 0.058), 3, 0.007)
        .and(&egg(v(0.10, 0.575, 0.022), v(0.068, 0.074, 0.075)), 0.006)
        .and(&limb(v(0.10, 0.585, 0.08), v(0.10, 0.615, 0.13), 0.022, 0.003), 0.02);
    let cuisse = lames(v(0.10, 0.93, 0.004), v(0.10, 0.64, 0.006), (0.098, 0.078), 3, 0.007);
    let sabaton = boot(1.12).worn(0.006, |p| ((p.z - p.y * 0.6) * 95.0).cos().max(-0.2) * 0.004);

    // The helm: a riveted barrel, flat on top, dented, with a cross of brass and a slit.
    let barrel = drum(v(0.0, 0.125, 0.004), 0.140, 0.108, 0.094, 0.012)
        .stretched(v(0.94, 1.0, 1.10))
        .and(&block(v(0.0, 0.10, 0.085), v(0.05, 0.12, 0.035), 0.03), 0.045);
    let slit = block(v(0.0, 0.148, 0.12), v(0.072, 0.0085, 0.06), 0.002);
    let breaths = join(
        (0..9).map(|i| {
            let (x, y) = (0.022 + (i % 3) as f32 * 0.017, 0.045 + (i / 3) as f32 * 0.021);
            limb(v(x, y, 0.05), v(x * 1.2, y, 0.16), 0.0042, 0.0042)
        }),
        0.0,
    )
    .both();
    let hollow = drum(v(0.0, 0.10, 0.0), 0.150, 0.092, 0.080, 0.01).stretched(v(0.94, 1.0, 1.06));
    let helm = barrel
        .cut(&hollow, 0.0)
        .cut(&slit, 0.002)
        .cut(&breaths, 0.0)
        .cut(&egg(v(0.085, 0.235, 0.05), v(0.05, 0.03, 0.05)), 0.03)
        .lumpy(0.045, 0.004, 31);
    let cross = block(v(0.0, 0.125, 0.128), v(0.011, 0.138, 0.012), 0.003)
        .and(&block(v(0.0, 0.170, 0.108), v(0.078, 0.009, 0.024), 0.003), 0.003)
        .and(&block(v(0.0, 0.127, 0.108), v(0.078, 0.008, 0.024), 0.003), 0.003)
        .cut(&slit, 0.001);
    let crown = join(
        (0..9).map(|i| {
            let a = i as f32 / 9.0 * TAU + 0.35;
            let tall = [0.085, 0.05, 0.10, 0.03, 0.075, 0.09, 0.02, 0.065, 0.10][i as usize];
            let at = v(a.sin() * 0.088, 0.262, a.cos() * 0.100);
            limb(at, at + v(a.sin() * 0.028, tall, a.cos() * 0.028), 0.011, 0.002)
        }),
        0.0,
    )
    .and(&hoop(v(0.0, 0.258, 0.004), 0.096, Vec2::new(0.009, 0.012)).stretched(v(0.94, 1.0, 1.10)), 0.004);
    let bound = links(&sag(v(-0.13, 1.50, 0.15), v(0.15, 1.18, 0.12), -0.02, 8), 0.020)
        .and(&links(&sag(v(0.15, 1.17, 0.12), v(0.16, 1.10, -0.10), 0.0, 5), 0.020), 0.0);
    let keys = hoop(v(0.19, 0.98, 0.10), 0.035, Vec2::splat(0.004)).rx(0.0).and(
        &join(
            (0..4).map(|i| {
                let x = 0.17 + i as f32 * 0.014;
                limb(v(x, 0.965, 0.13), v(x + 0.004, 0.86 - (i % 2) as f32 * 0.03, 0.135), 0.0055, 0.0055)
                    .and(
                        &block(
                            v(x + 0.012, 0.875 - (i % 2) as f32 * 0.03, 0.135),
                            v(0.010, 0.012, 0.003),
                            0.001,
                        ),
                        0.0,
                    )
            }),
            0.0,
        ),
        0.0,
    );
    let coat = if crowned { OXBLOOD } else { [0.105, 0.130, 0.155] };
    let m = Model::figure("Warden")
        .pair(&leg(0.082, 0.056), LEATHER, &LEG_L, FAIR, 500)
        .pair(&cuisse, IRON, &["upperleg.l"], FAIR, 900)
        .pair(&greave, IRON, &["lowerleg.l"], FAIR, 1100)
        .pair(&sabaton, IRON, &FOOT_L, FAIR, 900)
        .add(
            Drape {
                top: (1.05, 0.155),
                foot: (0.36, 0.245),
                folds: 8.0,
                rags: 0.30,
                seed: 5,
                ..Drape::SKIRT
            }
            .hang(),
            cloth(coat),
            on(&ROBE),
            FAIR,
            3200,
        )
        .add(cuirass, IRON, on(&TRUNK), FAIR, 2600)
        .add(faulds, IRON, on(&["hips", "spine"]), FAIR, 1600)
        .add(gorget, IRON, on(&["chest"]), FAIR, 700)
        .pair(&arm(0.056, 0.045), LEATHER, &ARM_L, FAIR, 500)
        .pair(&rerebrace, IRON, &["upperarm.l"], FAIR, 500)
        .pair(&vambrace, IRON, &["lowerarm.l"], FAIR, 900)
        .pair(&gauntlet, IRON, &["hand.l", "wrist.l"], FINE, 1500)
        .add(shoulder(1.30, 17), IRON, on(&["upperarm.l", "chest"]), FAIR, 1700)
        .add(shoulder(1.08, 18).flipped(), IRON, on(&["upperarm.r", "chest"]), FAIR, 1400)
        .add(spikes, STEEL, on(&["upperarm.l", "chest"]), FAIR, 300)
        .add(head_at(&helm, 1.02), IRON, on(&["head"]), FINE, 3200)
        .add(head_at(&cross, 1.02), BRASS, on(&["head"]), FINE, 700)
        .add(
            head_at(&egg(v(0.0, 0.148, 0.055), v(0.055, 0.008, 0.02)), 1.0),
            ember([1.0, 0.42, 0.10]),
            on(&["head"]),
            FINE,
            60,
        )
        .add(bound, IRON, on(&TRUNK), FINE, 2200)
        .add(keys, BRASS, on(&["hips", "skirt.f"]), FINE, 700)
        .add(head_at(&skull(), 0.62).moved(v(-0.17, -0.70, 0.15)), BONE, on(&["hips", "skirt.f"]), FINE, 1000)
        .add(
            Drape {
                top: (1.60, 0.185),
                foot: (0.22, 0.36),
                flat: 0.80,
                folds: 7.0,
                deep: 0.030,
                rags: 0.42,
                wrap: 1.30,
                back: 0.10,
                thick: 0.014,
                seed: 40,
            }
            .hang(),
            cloth(if crowned { [0.185, 0.062, 0.056] } else { [0.085, 0.108, 0.132] }),
            on(&CLOAK),
            0.012,
            3400,
        )
        .add(
            rivets(
                (0..14).map(|i| {
                    let a = i as f32 / 14.0 * TAU;
                    NECK + v(a.sin() * 0.104, 0.02, a.cos() * 0.122)
                }),
                0.006,
            ),
            BRASS,
            on(&["head"]),
            FINE,
            500,
        );
    if crowned { m.add(head_at(&crown, 1.02), IRON, on(&["head"]), FINE, 900) } else { m }
}

const CHAR: Rgb = [0.150, 0.128, 0.122];

/// The Ashcaller: burned as a witch, and it did not take. Antlers of charred
/// pine, a death mask, and a robe that has never quite gone out.
fn ashcaller() -> Model {
    let robe = Drape {
        top: (1.10, 0.125),
        foot: (0.02, 0.36),
        flat: 0.88,
        folds: 11.0,
        deep: 0.034,
        rags: 0.26,
        wrap: PI,
        back: 0.03,
        thick: 0.014,
        seed: 7,
    };
    let over = Drape {
        top: (1.12, 0.150),
        foot: (0.42, 0.30),
        folds: 7.0,
        rags: 0.50,
        seed: 71,
        deep: 0.03,
        ..Drape::SKIRT
    };
    let bodice = trunk(0.90)
        .swell(0.008)
        .worn(0.006, |p| {
            // Bandage wrapped round and round.
            ((p.y + p.x * 0.25 + noise(p * 5.0, 9) * 0.02) * 150.0).cos() * 0.004
        })
        .within(&block(v(0.0, 1.32, 0.0), v(0.4, 0.27, 0.3), 0.0));
    // Sleeves that hang open below the wrist.
    let sleeve = Form::new(v(0.16, 1.16, -0.16), v(0.83, 1.66, 0.16), |p| {
        let t = ((p.x - 0.18) / 0.62).clamp(0.0, 1.0);
        let drop = smooth(0.35, 1.0, t) * 0.26;
        let c = v(p.x, 1.545 - drop * 0.52, 0.0);
        let q = p - c;
        let r = Vec2::new(0.062 + drop * 0.62, 0.062 + t * 0.028);
        let k = Vec2::new(q.y, q.z);
        let e = (k / r).length();
        let wave = (q.z * 60.0 + p.x * 14.0).cos() * 0.004 + noise(p * 16.0, 13) * 0.008;
        let d = ((e - 1.0) * r.min_element() + wave).abs() - 0.006;
        let end = p.x - 0.80 + noise(v(p.y * 26.0, 0.0, p.z * 8.0), 15).abs() * 0.12;
        let holes = 0.02 - (rough(p * 9.0, 16) + 0.80) * 0.05;
        d.max(end).max(0.18 - p.x).max(holes) * 0.6
    });
    let mask = egg(v(0.0, 0.108, 0.022), v(0.070, 0.108, 0.076))
        .and(&limb(v(0.0, 0.125, 0.095), v(0.0, 0.085, 0.112), 0.009, 0.013), 0.018)
        .and(&egg(v(0.0, 0.140, 0.086), v(0.052, 0.012, 0.016)), 0.018)
        .and(&egg(v(0.036, 0.085, 0.074), v(0.020, 0.016, 0.014)).both(), 0.02)
        .cut(&egg(v(0.028, 0.116, 0.100), v(0.0195, 0.0095, 0.03)).both(), 0.004)
        .cut(&block(v(0.0, 0.046, 0.10), v(0.022, 0.0028, 0.03), 0.001), 0.003)
        .cut(&egg(v(0.0, 0.10, -0.03), v(0.064, 0.10, 0.075)), 0.0)
        // It has cracked in the heat.
        .worn(0.006, |p| {
            let c = noise(p * 26.0, 5) + noise(p * 60.0, 6) * 0.4;
            -(1.0 - (c.abs() * 14.0).min(1.0)) * 0.005 * smooth(0.0, 0.03, p.x + 0.02)
        });
    let antler = {
        let main = chain(
            &[
                (v(0.050, 0.215, 0.010), 0.017),
                (v(0.105, 0.310, -0.020), 0.014),
                (v(0.195, 0.385, -0.030), 0.012),
                (v(0.235, 0.500, 0.000), 0.009),
                (v(0.215, 0.600, 0.030), 0.003),
            ],
            0.01,
        );
        let tines = [
            (v(0.105, 0.310, -0.020), v(0.090, 0.430, 0.045), 0.010),
            (v(0.150, 0.350, -0.028), v(0.170, 0.470, -0.080), 0.009),
            (v(0.195, 0.385, -0.030), v(0.305, 0.440, -0.010), 0.009),
            (v(0.225, 0.460, -0.010), v(0.300, 0.560, -0.045), 0.007),
            (v(0.090, 0.430, 0.045), v(0.060, 0.480, 0.060), 0.005),
            (v(0.235, 0.500, 0.0), v(0.165, 0.575, -0.03), 0.006),
        ];
        tines.into_iter().fold(main, |m, (a, b, r)| m.and(&limb(a, b, r, 0.002), 0.010)).lumpy(0.02, 0.003, 8)
    };
    let left = antler.clone();
    // The other one broke.
    let right = antler.flipped().cut(&block(v(-0.25, 0.60, 0.0), v(0.2, 0.17, 0.3), 0.0), 0.0);
    let tips = join(
        [v(0.215, 0.600, 0.030), v(0.305, 0.440, -0.010), v(0.300, 0.560, -0.045), v(0.170, 0.470, -0.080)]
            .map(|p| ball(p, 0.0085)),
        0.0,
    );
    let cinders = join(
        (0..34).map(|i| {
            let a = i as f32 * 2.399;
            let y = 0.05 + (i as f32 * 0.618).fract() * 0.32;
            let r = 0.352 - y * 0.20;
            ball(v(a.sin() * r, y, a.cos() * r * 0.88), 0.006 + (i % 3) as f32 * 0.002)
        }),
        0.0,
    );
    let porcelain = Paint::new(Matter::Bone, [0.46, 0.41, 0.35], [0.36, 0.30, 0.25], 0.36)
        .edge([0.60, 0.55, 0.47], 0.4)
        .stain(SOOT, 0.42);
    let bark = Paint::new(Matter::Wood, [0.145, 0.118, 0.105], [0.08, 0.07, 0.068], 0.9)
        .edge([0.33, 0.28, 0.24], 0.6);
    let burnt = Paint { stain: [0.22, 0.055, 0.025], stained: 0.34, ..CORPSE };
    let necklace = join(
        (0..7).map(|i| {
            let a = (i as f32 - 3.0) * 0.30;
            skull().sized(0.30).moved(v(a.sin() * 0.145, 1.42 + a.abs() * 0.075 - 0.02, a.cos() * 0.128))
        }),
        0.0,
    );
    Model::figure("Ashcaller")
        .add(robe.hang(), cloth(CHAR), on(&ROBE), FAIR, 6200)
        .add(over.hang(), cloth([0.31, 0.100, 0.055]), on(&ROBE), FAIR, 2800)
        .add(cinders, ember([1.0, 0.30, 0.05]), on(&ROBE), 0.008, 900)
        .pair(&boot(0.86), LEATHER, &FOOT_L, FAIR, 300)
        .add(bodice, Paint { stain: SOOT, stained: 0.55, ..LINEN }, on(&TRUNK), FAIR, 2400)
        .add(
            hoop(v(0.0, 1.10, 0.0), 0.132, Vec2::new(0.012, 0.030)).stretched(v(1.0, 1.0, 0.8)),
            LEATHER,
            on(&["hips", "spine"]),
            FAIR,
            500,
        )
        .pair(&sleeve, cloth(CHAR), &["upperarm.l", "lowerarm.l", "chest"], FAIR, 2200)
        .pair(&fist(0.92), burnt, &["hand.l", "wrist.l"], FINE, 1100)
        .pair(&arm(0.040, 0.030), burnt, &ARM_L, FAIR, 300)
        .add(
            head_at(&hood(1.0, 0.05), 1.0),
            cloth([0.195, 0.140, 0.120]),
            on(&["head", "chest", "hood"]),
            0.008,
            3400,
        )
        .add(head_at(&mask, 1.0), porcelain, on(&["head"]), 0.0045, 2600)
        .add(
            head_at(&egg(v(0.027, 0.116, 0.066), v(0.015, 0.0075, 0.010)).both(), 1.0),
            ember([1.0, 0.36, 0.06]),
            on(&["head"]),
            0.004,
            160,
        )
        .add(head_at(&left, 1.0), bark, on(&["head"]), FINE, 1300)
        .add(head_at(&right, 1.0), bark, on(&["head"]), FINE, 1000)
        .add(head_at(&tips, 1.0), ember([1.0, 0.34, 0.06]), on(&["head"]), 0.004, 260)
        .add(
            Drape {
                top: (1.63, 0.125),
                foot: (1.22, 0.29),
                flat: 0.82,
                folds: 9.0,
                deep: 0.020,
                rags: 0.20,
                wrap: PI,
                back: 0.0,
                thick: 0.014,
                seed: 52,
            }
            .hang(),
            cloth([0.170, 0.122, 0.108]),
            on(&["chest", "spine", "cloak.a", "upperarm.l", "upperarm.r"]),
            FAIR,
            2400,
        )
        .add(necklace, BONE, on(&["chest"]), 0.0045, 2800)
}

/// What sets a Lord apart from the people who follow him.
struct Regalia {
    cloth: Rgb,
    rays: Rays,
}

enum Rays {
    /// A crest as tall as his opinion of himself.
    Plume,
    Candles,
    Antlers,
    Halo,
}

/// The same body, dressed for ruling: a mantle, a chain of office, and
/// something behind the head that can be seen from across a dungeon.
fn regalia(mut m: Model, name: &'static str, r: Regalia) -> Model {
    name.clone_into(&mut m.name);
    let mantle = Drape {
        top: (1.66, 0.150),
        foot: (0.10, 0.52),
        flat: 0.84,
        folds: 9.0,
        deep: 0.036,
        rags: 0.16,
        wrap: 1.55,
        back: 0.13,
        thick: 0.018,
        seed: 88,
    };
    let collar = join(
        (0..13).map(|i| {
            let a = (i as f32 - 6.0) / 6.0 * 2.3 + PI;
            egg(v(a.sin() * 0.235, 1.610 - (a.cos() + 1.0) * 0.02, a.cos() * 0.165), v(0.056, 0.052, 0.056))
        }),
        0.035,
    )
    .worn(0.012, |p| rough(p * 30.0, 61) * 0.012);
    let chain = links(&sag(v(-0.17, 1.55, 0.13), v(0.17, 1.55, 0.13), 0.17, 13), 0.026);
    let seal = drum(v(0.0, 1.335, 0.185), 0.010, 0.052, 0.046, 0.004).rx(0.0);
    m = m
        .add(mantle.hang(), cloth(r.cloth), on(&CLOAK), 0.012, 3600)
        .add(collar, Paint { stain: SOOT, stained: 0.25, ..LINEN }, on(&["chest", "cloak.a"]), FAIR, 1800)
        .add(chain, BRASS, on(&["chest"]), FINE, 2000)
        .add(seal, BRASS, on(&["chest"]), FINE, 300);
    let ring =
        |r: f32| hoop(v(0.0, 0.0, 0.0), r, Vec2::new(0.012, 0.012)).rx(PI / 2.0).moved(v(0.0, 0.17, -0.10));
    match r.rays {
        Rays::Plume => {
            let crest = Form::new(v(-0.05, 0.20, -0.42), v(0.05, 0.78, 0.20), |p| {
                let q = Vec2::new(p.z + 0.06, p.y - 0.24);
                let a = q.y.atan2(q.x);
                let edge =
                    0.40 + (a * 19.0).cos() * 0.020 + noise(p * 12.0, 71) * 0.03 - (a - 1.9).abs() * 0.07;
                let thick = 0.026 + (q.length() * 62.0).cos() * 0.004;
                (q.length() - edge).max(p.x.abs() - thick).max(-q.y).max(0.05 - q.length()) * 0.6
            });
            m.add(head_at(&crest, 1.0), cloth([0.34, 0.050, 0.040]), on(&["head"]), FINE, 1800)
        }
        Rays::Candles => {
            let at = |i: i32| {
                let a = (i as f32 - 4.0) * 0.36;
                v(a.sin() * 0.30, 0.17 + a.cos() * 0.30, -0.10)
            };
            let wax = join((0..9).map(|i| limb(at(i), at(i) + Vec3::Y * 0.10, 0.017, 0.014)), 0.0);
            let fire = join(
                (0..9).map(|i| limb(at(i) + Vec3::Y * 0.115, at(i) + Vec3::Y * 0.165, 0.012, 0.002)),
                0.0,
            );
            m.add(head_at(&ring(0.30), 1.0), BRASS, on(&["head"]), FINE, 700)
                .add(head_at(&wax, 1.0), BONE, on(&["head"]), FINE, 900)
                .add(head_at(&fire, 1.0), ember([1.0, 0.46, 0.10]), on(&["head"]), 0.005, 500)
        }
        Rays::Antlers => {
            let beam = chain_of(&[
                (v(0.06, 0.24, -0.04), 0.020),
                (v(0.22, 0.42, -0.10), 0.018),
                (v(0.36, 0.68, -0.06), 0.013),
                (v(0.33, 0.92, 0.02), 0.003),
            ]);
            let tines = [
                (v(0.22, 0.42, -0.10), v(0.42, 0.44, 0.04)),
                (v(0.30, 0.56, -0.08), v(0.52, 0.66, 0.02)),
                (v(0.36, 0.68, -0.06), v(0.54, 0.88, -0.02)),
            ];
            let one = tines.into_iter().fold(beam, |f, (a, b)| f.and(&limb(a, b, 0.014, 0.002), 0.012));
            m.add(head_at(&one.lumpy(0.02, 0.003, 74).both(), 1.0), BONE, on(&["head"]), FINE, 2600)
        }
        Rays::Halo => {
            let rays = join(
                (0..17).map(|i| {
                    let a = i as f32 / 17.0 * TAU;
                    let far = if i % 2 == 0 { 0.46 } else { 0.37 };
                    let to = |r: f32| v(a.sin() * r, 0.17 + a.cos() * r, -0.10);
                    limb(to(0.27), to(far), 0.013, 0.002)
                }),
                0.0,
            );
            m.add(
                head_at(&ring(0.27).and(&ring(0.235), 0.0).and(&rays, 0.0), 1.0),
                BRASS,
                on(&["head"]),
                FINE,
                2600,
            )
        }
    }
}

fn chain_of(points: &[(Vec3, f32)]) -> Form {
    chain(points, 0.01)
}

/// Whoever stands at a gate for money: the gaoler's plate without the crown,
/// under a wide kettle hat, in the colours of whoever pays.
fn watchman() -> Model {
    let mut m = warden_in(false);
    "Watchman".clone_into(&mut m.name);
    let brim = drum(v(0.0, 0.215, 0.0), 0.007, 0.235, 0.225, 0.004)
        .and(&egg(v(0.0, 0.225, 0.0), v(0.130, 0.092, 0.142)), 0.020)
        .worn(0.008, |p| noise(p * 9.0, 92) * 0.008)
        .lumpy(0.06, 0.004, 91);
    m.add(head_at(&brim, 1.02), IRON, on(&["head"]), FINE, 1500)
}

/// The Pilgrim: came a long way on foot to be here, and has not been told what
/// for. A hood, a blindfold, a rope, a bell and everything they own.
fn pilgrim() -> Model {
    let robe = Drape {
        top: (1.12, 0.135),
        foot: (0.16, 0.31),
        flat: 0.90,
        folds: 8.0,
        deep: 0.026,
        rags: 0.22,
        wrap: PI,
        back: 0.02,
        thick: 0.015,
        seed: 23,
    };
    let cape = Drape {
        top: (1.64, 0.120),
        foot: (1.02, 0.33),
        flat: 0.86,
        folds: 7.0,
        deep: 0.022,
        rags: 0.18,
        wrap: PI,
        back: 0.02,
        thick: 0.016,
        seed: 24,
    };
    let face = egg(v(0.0, 0.105, 0.018), v(0.066, 0.100, 0.076))
        .and(&limb(v(0.0, 0.120, 0.090), v(0.0, 0.080, 0.110), 0.009, 0.014), 0.016)
        .cut(&egg(v(0.0, 0.040, 0.088), v(0.022, 0.010, 0.022)), 0.006);
    let blind = hoop(v(0.0, 0.128, 0.014), 0.072, Vec2::new(0.007, 0.024)).stretched(v(0.95, 1.0, 1.10));
    let roll = limb(v(-0.22, 1.40, -0.24), v(0.22, 1.40, -0.24), 0.088, 0.088)
        .worn(0.010, |p| (((p.y - 1.40).atan2(p.z + 0.24) * 3.0) + p.x * 4.0).cos() * 0.006);
    let straps = join(
        [-0.12, 0.12]
            .map(|x| hoop(v(0.0, 0.0, 0.0), 0.092, Vec2::splat(0.011)).rz(PI / 2.0).moved(v(x, 1.40, -0.24))),
        0.0,
    );
    let pots = egg(v(0.20, 1.17, -0.25), v(0.062, 0.058, 0.062))
        .cut(&egg(v(0.20, 1.225, -0.25), v(0.050, 0.040, 0.050)), 0.0);
    let rope = links(&sag(v(-0.13, 1.09, 0.12), v(0.13, 1.09, 0.12), 0.03, 6), 0.022);
    let cross = block(v(0.0, 1.30, 0.165), v(0.013, 0.095, 0.010), 0.003)
        .and(&block(v(0.0, 1.335, 0.165), v(0.055, 0.012, 0.010), 0.003), 0.003);
    let undyed = [0.265, 0.235, 0.190];
    Model::figure("Pilgrim")
        .add(robe.hang(), cloth(undyed), on(&ROBE), FAIR, 5200)
        .add(trunk(0.88).swell(0.010), cloth(undyed), on(&TRUNK), FAIR, 1200)
        .pair(&bare(1.0), CORPSE, &FOOT_L, FAIR, 700)
        .pair(&arm(0.058, 0.050), cloth(undyed), &ARM_L, FAIR, 700)
        .pair(&fist(0.92), CORPSE, &["hand.l", "wrist.l"], FINE, 1000)
        .add(
            cape.hang(),
            cloth([0.150, 0.158, 0.165]),
            on(&["chest", "spine", "cloak.a", "upperarm.l", "upperarm.r"]),
            FAIR,
            3000,
        )
        .add(
            head_at(&hood(1.02, 0.02), 1.0),
            cloth([0.150, 0.158, 0.165]),
            on(&["head", "chest", "hood"]),
            0.008,
            3000,
        )
        .add(head_at(&face, 1.0), CORPSE, on(&["head"]), 0.005, 1500)
        .add(head_at(&blind, 1.0), Paint { stain: BLOOD, stained: 0.35, ..LINEN }, on(&["head"]), 0.005, 700)
        .add(roll, LINEN, on(&["chest", "cloak.a"]), FAIR, 900)
        .add(straps, LEATHER, on(&["chest", "cloak.a"]), FAIR, 400)
        .add(pots, IRON, on(&["chest", "cloak.a"]), FINE, 700)
        .add(rope, LINEN, on(&["hips", "spine"]), FINE, 700)
        .add(cross, crate::paint::TIMBER, on(&["chest"]), FINE, 300)
}

/// One long feather, pointing down.
fn feather(long: f32, wide: f32, seed: u32) -> Form {
    plate(Vec2::new(-wide, -long), Vec2::new(wide, 0.0), 0.0, 0.005, 0.002, move |p| {
        let t = (-p.y / long).clamp(0.0, 1.0);
        let r = wide * (t * 5.0).min(1.0) * (1.0 - t.powi(4)).max(0.0);
        let barbs = noise(v(p.y * 90.0, 0.0, 0.0), seed) * 0.006;
        (p.x.abs() - r + barbs).max(p.y).max(-long - p.y)
    })
    .worn(0.004, |p| (1.0 - p.x.abs() * 200.0).max(0.0) * 0.003)
}

/// The Gravestalker: a plague doctor who kept making house calls.
fn gravestalker() -> Model {
    let coat = Drape {
        top: (1.14, 0.140),
        foot: (0.26, 0.295),
        flat: 0.86,
        folds: 7.0,
        deep: 0.026,
        rags: 0.16,
        wrap: PI - 0.22,
        back: 0.05,
        thick: 0.018,
        seed: 23,
    };
    let jacket = trunk(0.98)
        .swell(0.012)
        .worn(0.006, |p| {
            let seam = (1.0 - ((p.x.abs() - 0.055).abs() * 160.0).min(1.0)) * -0.005;
            seam + rough(p * 13.0, 3) * 0.005
        })
        .within(&block(v(0.0, 1.34, 0.0), v(0.4, 0.29, 0.3), 0.0));
    let sleeve = arm(0.054, 0.045).worn(0.006, |p| {
        ((p.x * 58.0) + noise(p * 14.0, 3) * 3.0).cos() * 0.0035 * (1.0 - (p.x - 0.48).abs() * 3.0).max(0.2)
    });
    let beak = join(
        [
            egg(v(0.0, 0.112, 0.012), v(0.078, 0.112, 0.090)),
            chain(
                &[
                    (v(0.0, 0.092, 0.070), 0.050),
                    (v(0.0, 0.078, 0.150), 0.034),
                    (v(0.0, 0.044, 0.235), 0.019),
                    (v(0.0, 0.000, 0.300), 0.004),
                ],
                0.02,
            ),
        ],
        0.035,
    )
    .worn(0.006, |p| {
        let ridge = (1.0 - p.x.abs() * 55.0).max(0.0) * 0.006 * f32::from(u8::from(p.y > 0.05 || p.z > 0.2));
        let stitch = (1.0 - ((p.y - 0.075 + (p.z - 0.07) * 0.32).abs() * 180.0).min(1.0)) * -0.005;
        ridge + if p.z > 0.075 { stitch } else { 0.0 } + rough(p * 30.0, 8) * 0.003
    });
    let goggles = hoop(Vec3::ZERO, 0.023, Vec2::new(0.007, 0.012))
        .rx(PI * 0.5)
        .ry(0.42)
        .moved(v(0.040, 0.128, 0.086))
        .both();
    let glass = egg(Vec3::ZERO, v(0.019, 0.019, 0.007)).ry(0.42).moved(v(0.040, 0.128, 0.088)).both();
    // Wide enough to hide under, chewed at the edge, and bent.
    let brim = Form::new(v(-0.29, 0.14, -0.30), v(0.29, 0.32, 0.29), |p| {
        let r = p.xz().length();
        let a = p.x.atan2(p.z);
        let high = 0.205 + (a * 2.0 + 0.4).cos() * -0.24 * (r * 1.5).powi(2) + noise(p * 7.0, 4) * 0.010;
        let edge = 0.232 + noise(v(a * 3.0, 0.0, 0.0), 6) * 0.022 + noise(v(a * 12.0, 0.0, 0.0), 7) * 0.008;
        ((p.y - high).abs() - 0.006).max(r - edge) * 0.75
    });
    let crown = drum(v(0.0, 0.305, -0.008), 0.112, 0.100, 0.056, 0.020)
        .bent(0.05, |p| {
            // It has been sat on.
            let up = (p.y - 0.25).max(0.0);
            v(p.x - up * up * 1.6, p.y, p.z + up * up * 2.4)
        })
        .lumpy(0.05, 0.012, 9)
        .rx(-0.10);
    let band = hoop(v(0.0, 0.222, 0.012), 0.098, Vec2::new(0.007, 0.014));
    let mantle = join(
        (0..54).map(|i| {
            let row = i % 3;
            let a = (i as f32 / 54.0 - 0.5) * 5.1;
            let long = 0.25 + (i * 7 % 5) as f32 * 0.022;
            feather(long, 0.029, i as u32).rx(-0.78 + row as f32 * 0.16).ry(a + PI).moved(v(
                (a + PI).sin() * 0.135,
                1.640 - row as f32 * 0.055,
                (a + PI).cos() * 0.110,
            ))
        }),
        0.0,
    );
    let vials = join(
        (0..5).map(|i| {
            let t = i as f32 / 4.0;
            let at = v(-0.115 + t * 0.21, 1.46 - t * 0.26, 0.140 - (t - 0.5).abs() * 0.05);
            drum(at, 0.026, 0.0125, 0.0125, 0.006)
                .and(&drum(at + v(0.0, 0.032, 0.0), 0.010, 0.007, 0.006, 0.002), 0.004)
        }),
        0.0,
    );
    let strap = Form::new(v(-0.22, 1.08, -0.18), v(0.20, 1.62, 0.18), {
        let t = trunk(0.98).swell(0.020);
        move |p| (t.at(p).abs() - 0.006).max((p.y - 1.385 + p.x * 1.22).abs() * 0.63 - 0.022).max(-p.z - 0.2)
    });
    let hide = Paint { base: [0.205, 0.155, 0.115], alt: [0.125, 0.100, 0.082], ..LEATHER };
    let black = Paint::new(Matter::Cloth, [0.095, 0.098, 0.112], [0.052, 0.052, 0.060], 0.5)
        .edge([0.24, 0.25, 0.28], 0.8);
    Model::figure("Gravestalker")
        .pair(&leg(0.072, 0.052), hide, &LEG_L, FAIR, 700)
        .pair(
            &boot(1.02).worn(0.004, |p| ((p.y * 120.0).cos() * 0.003).max(-0.001)),
            LEATHER,
            &FOOT_L,
            FAIR,
            800,
        )
        .add(coat.hang(), Paint { rough: 0.7, ..hide }, on(&ROBE), FAIR, 5200)
        .add(jacket, hide, on(&TRUNK), FAIR, 2600)
        .add(
            hoop(v(0.0, 1.12, 0.0), 0.150, Vec2::new(0.012, 0.024)).stretched(v(1.0, 1.0, 0.8)),
            LEATHER,
            on(&["spine", "hips"]),
            FAIR,
            500,
        )
        .pair(&sleeve, hide, &ARM_L, FAIR, 1100)
        .pair(
            &lames(v(0.60, 1.545, 0.0), v(0.76, 1.545, 0.0), (0.052, 0.045), 2, 0.006),
            IRON,
            &["lowerarm.l"],
            FAIR,
            500,
        )
        .pair(&fist(1.0), LEATHER, &["hand.l", "wrist.l"], FINE, 1100)
        .add(mantle, black, on(&["chest", "cloak.a", "upperarm.l", "upperarm.r"]), 0.007, 6500)
        .add(strap, LEATHER, on(&TRUNK), FAIR, 500)
        .add(vials, ember([0.10, 0.34, 0.07]), on(&TRUNK), 0.005, 900)
        .add(
            head_at(&beak, 1.02),
            Paint::new(Matter::Wood, [0.27, 0.225, 0.17], [0.18, 0.14, 0.105], 0.55)
                .edge([0.42, 0.36, 0.28], 0.6)
                .stain(BLOOD, 0.34),
            on(&["head"]),
            0.0055,
            2600,
        )
        .add(head_at(&goggles, 1.02), BRASS, on(&["head"]), 0.004, 700)
        .add(head_at(&glass, 1.02), ember([0.42, 1.0, 0.30]), on(&["head"]), 0.004, 200)
        .add(head_at(&brim, 1.02), cloth([0.125, 0.108, 0.096]), on(&["head"]), FINE, 2200)
        .add(head_at(&crown, 1.02), cloth([0.125, 0.108, 0.096]), on(&["head"]), FINE, 900)
        .add(head_at(&band, 1.02), LEATHER, on(&["head"]), FINE, 300)
        .add(
            Drape {
                top: (1.58, 0.165),
                foot: (0.55, 0.31),
                flat: 0.78,
                folds: 6.0,
                deep: 0.026,
                rags: 0.50,
                wrap: 1.05,
                back: 0.09,
                thick: 0.013,
                seed: 61,
            }
            .hang(),
            cloth([0.120, 0.140, 0.108]),
            on(&CLOAK),
            0.012,
            2400,
        )
}
