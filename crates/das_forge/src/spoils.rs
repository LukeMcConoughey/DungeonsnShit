//! What the dead were carrying: things to wear, made only to be pictured in
//! the bag. Weapons are the ones the figures hold.

use crate::{
    Model,
    form::{Form, all as join, ball, block, chain, drum, egg, hoop, limb, noise, rough, v},
    heroes::hood,
    paint::{BLOOD, BONE, BRASS, GORE, IRON, LEATHER, LINEN, Paint, RUST, SLIME, STEEL, cloth, ember},
};
use das_art::Matter;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const RUSTY: Paint = Paint { stain: RUST, stained: 0.62, ..IRON };
const COPPER: Paint =
    Paint::new(Matter::Iron, [0.34, 0.15, 0.075], [0.09, 0.17, 0.12], 0.38).edge([0.72, 0.38, 0.20], 0.8);

/// Copies of `f` stood around the upright axis.
fn around(n: usize, f: impl Fn(usize) -> Form) -> Form {
    join((0..n).map(|i| f(i).ry(i as f32 / n as f32 * TAU)), 0.0)
}

fn pot() -> Model {
    let wall = |r: f32| {
        drum(v(0.0, 0.16, 0.0), 0.15, 0.155 + r, 0.135 + r, 0.012)
            .and(&egg(v(0.0, 0.30, 0.0), v(0.135 + r, 0.065 + r, 0.135 + r)), 0.02)
            .stretched(v(0.92, 1.0, 1.08))
    };
    let slit = |x: f32| block(v(x, 0.195, 0.17), v(0.046, 0.0085, 0.08), 0.004).rz(-x * 0.9);
    let breaths = join(
        (0..8).map(|i| {
            let (x, y) = ((i % 2) as f32 * 0.026 + 0.045, (i / 2) as f32 * 0.026 + 0.055);
            limb(v(x, y, 0.05), v(x, y, 0.25), 0.0058, 0.0058)
        }),
        0.0,
    );
    let pot = wall(0.0)
        .cut(&wall(-0.016).moved(v(0.0, -0.02, 0.0)), 0.004)
        .cut(&slit(0.058).and(&slit(-0.058), 0.0).and(&breaths, 0.0), 0.003)
        .cut(&limb(v(-0.02, 0.36, 0.13), v(-0.09, 0.27, 0.16), 0.010, 0.005), 0.004)
        .worn(0.012, |p| rough(p * 12.0, 3) * 0.010 - (noise(p * 7.0, 9) - 0.6).max(0.0) * 0.03);
    let cross = join(
        [
            block(v(0.0, 0.18, 0.163), v(0.013, 0.15, 0.008), 0.004).rx(-0.05),
            block(v(0.0, 0.232, 0.150), v(0.088, 0.013, 0.012), 0.004),
        ],
        0.004,
    )
    .and(&hoop(v(0.0, 0.03, 0.0), 0.158, Vec2::new(0.008, 0.016)).stretched(v(0.92, 1.0, 1.08)), 0.0);
    let rivets = around(11, |_| ball(v(0.0, 0.03, 0.172), 0.0075));
    Model::prop("pot")
        .with(pot, RUSTY, 0.0062, 3600)
        .with(cross, IRON, 0.006, 1100)
        .with(rivets, BRASS, 0.004, 400)
}

/// An empty coat, standing as if someone were in it. `long` is how far it
/// hangs below the belt.
fn coat(long: f32, sleeve: f32, thick: f32) -> Form {
    let body = |t: f32| {
        chain(
            &[
                (v(0.0, 0.48, 0.0), 0.125 + t),
                (v(0.0, 0.30, 0.0), 0.150 + t),
                (v(0.0, 0.10, 0.0), 0.130 + t),
                (v(0.0, -long, 0.0), 0.150 + long * 0.22 + t),
            ],
            0.04,
        )
        .stretched(v(1.20, 1.0, 0.74))
    };
    let arm = |t: f32| {
        chain(
            &[
                (v(0.12, 0.50, 0.0), 0.075 + t),
                (v(0.235, 0.44, 0.0), 0.078 + t),
                (v(0.235 + sleeve * 0.45, 0.44 - sleeve, 0.03), 0.066 + t + sleeve * 0.06),
            ],
            0.03,
        )
        .both()
    };
    let end = v(0.235 + sleeve * 0.45, 0.44 - sleeve, 0.03);
    let along = (end - v(0.235, 0.44, 0.0)).normalize();
    body(0.0)
        .and(&arm(0.0), 0.05)
        .cut(&body(-thick).and(&arm(-thick), 0.03), 0.004)
        .cut(&block(v(0.0, -long - 0.4, 0.0), v(0.6, 0.41, 0.6), 0.0), 0.0)
        .cut(&limb(end + along * 0.045, end + along * 0.13, 0.09, 0.10).both(), 0.0)
        .cut(&limb(v(0.0, 0.575, 0.025), v(0.0, 0.80, 0.05), 0.066, 0.12), 0.015)
}

fn mail() -> Model {
    let weave = |p: Vec3| {
        let a = p.x.atan2(p.z) * 21.0;
        let row = (p.y * 62.0).round();
        ((a + row * PI * 0.5).sin() * (p.y * 62.0 * PI).cos().abs()) * 0.0052
    };
    let tear = |x: f32, y: f32, s: f32| {
        chain(
            &[
                (v(x, y - s, 0.15), 0.008),
                (v(x + 0.01, y, 0.15), s * 0.45),
                (v(x - 0.015, y + s, 0.15), 0.004),
            ],
            0.02,
        )
    };
    let links = coat(0.16, 0.14, 0.018)
        .cut(&tear(0.07, 0.30, 0.055), 0.004)
        .cut(&tear(-0.10, -0.12, 0.07), 0.004)
        .worn(0.014, move |p| weave(p) + rough(p * 9.0, 4) * 0.008);
    let plates = join(
        [0.0f32, 1.0, 2.0].map(|i| {
            egg(v(0.235 + i * 0.030, 0.505 - i * 0.050, 0.0), v(0.105 - i * 0.008, 0.055, 0.108 - i * 0.006))
                .cut(&egg(v(0.225 + i * 0.030, 0.480 - i * 0.050, 0.0), v(0.100, 0.055, 0.115)), 0.004)
        }),
        0.0,
    )
    .both()
    .lumpy(0.05, 0.006, 8);
    let belt = hoop(v(0.0, 0.085, 0.0), 0.138, Vec2::new(0.012, 0.022))
        .stretched(v(1.20, 1.0, 0.76))
        .and(&block(v(0.0, 0.085, 0.115), v(0.030, 0.030, 0.010), 0.006), 0.0);
    Model::prop("mail")
        .with(links, RUSTY, 0.0058, 7000)
        .with(plates, STEEL, 0.006, 2200)
        .with(belt, LEATHER, 0.007, 900)
}

fn robe() -> Model {
    let folds = |p: Vec3| {
        let a = p.x.atan2(p.z);
        let low = (0.20 - p.y).clamp(0.0, 0.5);
        (a * 11.0 + noise(p * 5.0, 2) * 3.0).sin() * low * 0.038
    };
    let hem = |p: Vec3| -0.40 + noise(v(p.x * 16.0, 0.0, p.z * 16.0), 6) * 0.12;
    let gown = coat(0.42, 0.24, 0.016).worn(0.025, move |p| folds(p) + rough(p * 10.0, 5) * 0.010);
    let gown = {
        let whole = gown.clone();
        Form::new(gown.lo, gown.hi, move |p| whole.at(p).max(hem(p) - p.y))
    };
    let stole = join(
        [-1.0f32, 1.0].map(|s| {
            chain(
                &[
                    (v(s * 0.085, 0.53, 0.04), 0.022),
                    (v(s * 0.070, 0.36, 0.122), 0.024),
                    (v(s * 0.055, 0.12, 0.112), 0.024),
                    (v(s * 0.065, -0.22, 0.165), 0.028),
                ],
                0.02,
            )
        }),
        0.0,
    )
    .lumpy(0.03, 0.006, 3);
    let cord = hoop(v(0.0, 0.095, 0.0), 0.142, Vec2::splat(0.011))
        .stretched(v(1.20, 1.0, 0.78))
        .and(&limb(v(0.02, 0.09, 0.125), v(0.035, -0.17, 0.165), 0.010, 0.013), 0.01)
        .worn(0.004, |p| ((p.x + p.y + p.z) * 210.0).sin() * 0.003);
    Model::prop("robe")
        .with(gown, cloth([0.115, 0.075, 0.085]).stain(SLIME, 0.35), 0.0066, 6500)
        .with(stole, LINEN.stain(BLOOD, 0.45), 0.006, 1500)
        .with(cord, LINEN, 0.005, 1200)
}

fn cowl() -> Model {
    let veil = egg(v(0.0, 0.115, 0.068), v(0.083, 0.115, 0.060))
        .worn(0.012, |p| (p.x * 95.0 + noise(p * 10.0, 4) * 3.0).sin() * 0.0045 + rough(p * 20.0, 8) * 0.006);
    let stitches = join(
        (0..5).map(|i| {
            let x = (i as f32 - 2.0) * 0.017;
            limb(v(x, 0.052, 0.112), v(x + 0.004, 0.078, 0.120), 0.0032, 0.0032)
        }),
        0.0,
    );
    Model::prop("cowl")
        .with(hood(1.0, 0.06), cloth([0.075, 0.075, 0.085]).stain(SLIME, 0.4), 0.0058, 4200)
        .with(veil, LINEN.stain(BLOOD, 0.35), 0.005, 1800)
        .with(stitches, LEATHER, 0.0028, 300)
}

fn greave() -> Model {
    let shin = chain(
        &[(v(0.0, 0.10, -0.02), 0.064), (v(0.0, 0.26, -0.035), 0.084), (v(0.0, 0.42, -0.02), 0.086)],
        0.04,
    );
    let ridge = limb(v(0.0, 0.12, 0.040), v(0.0, 0.41, 0.062), 0.007, 0.010);
    let hollow = shin.swell(-0.012).and(&drum(v(0.0, 0.52, -0.02), 0.07, 0.076, 0.084, 0.0), 0.0);
    let knee = egg(v(0.0, 0.455, 0.022), v(0.080, 0.070, 0.070))
        .and(&limb(v(0.0, 0.46, 0.075), v(0.0, 0.50, 0.130), 0.018, 0.001), 0.02)
        .cut(&egg(v(0.0, 0.455, -0.01), v(0.074, 0.075, 0.074)), 0.004);
    let toes = join(
        (0..5).map(|i| {
            let t = i as f32;
            egg(v(0.0, 0.052 - t * 0.004, 0.02 + t * 0.040), v(0.066 - t * 0.0055, 0.050 - t * 0.005, 0.036))
        }),
        0.002,
    )
    .cut(&block(v(0.0, -0.05, 0.1), v(0.2, 0.052, 0.3), 0.0), 0.002);
    let steel = shin
        .and(&ridge, 0.02)
        .cut(&hollow, 0.003)
        .and(&knee, 0.0)
        .and(&toes, 0.004)
        .worn(0.008, |p| rough(p * 15.0, 6) * 0.007);
    let straps = join(
        [0.17, 0.30].map(|y| {
            hoop(v(0.0, y, -0.03), 0.080 + y * 0.03, Vec2::new(0.007, 0.012))
                .and(&block(v(0.083, y, -0.02), v(0.010, 0.015, 0.014), 0.003), 0.0)
        }),
        0.0,
    );
    Model::prop("greave")
        .with(steel, Paint { stained: 0.4, stain: RUST, ..STEEL }, 0.0062, 3800)
        .with(straps, LEATHER, 0.005, 900)
}

fn shoe() -> Model {
    let boot = join(
        [
            chain(
                &[
                    (v(0.0, 0.09, -0.02), 0.060),
                    (v(0.012, 0.22, -0.035), 0.068),
                    (v(-0.006, 0.36, -0.03), 0.084),
                ],
                0.03,
            ),
            chain(
                &[(v(0.0, 0.055, -0.03), 0.058), (v(0.0, 0.050, 0.09), 0.050), (v(0.0, 0.058, 0.185), 0.040)],
                0.03,
            ),
            drum(v(-0.006, 0.385, -0.03), 0.034, 0.092, 0.104, 0.014),
        ],
        0.03,
    )
    .cut(&drum(v(-0.006, 0.44, -0.03), 0.075, 0.068, 0.088, 0.01), 0.01)
    .cut(&limb(v(-0.02, 0.055, 0.21), v(0.03, 0.050, 0.24), 0.024, 0.018), 0.006)
    .worn(0.014, |p| (p.y * 70.0 + noise(p * 14.0, 2) * 4.0).sin() * 0.004 + rough(p * 16.0, 7) * 0.009);
    let sole = block(v(0.0, 0.010, 0.075), v(0.056, 0.012, 0.150), 0.008)
        .and(&block(v(0.0, 0.0, -0.045), v(0.050, 0.022, 0.040), 0.006), 0.0);
    let laces = join(
        (0..5).map(|i| {
            let y = 0.115 + i as f32 * 0.045;
            let z = 0.045 + i as f32 * 0.006;
            limb(v(-0.034, y, z), v(0.034, y + 0.026, z), 0.0055, 0.0055)
                .and(&limb(v(0.034, y, z), v(-0.034, y + 0.026, z), 0.0055, 0.0055), 0.0)
        }),
        0.0,
    );
    let toe = bone_toe();
    Model::prop("shoe")
        .with(boot, LEATHER.stain(SLIME, 0.45), 0.0062, 3400)
        .with(sole, IRON, 0.006, 700)
        .with(laces, LINEN, 0.004, 900)
        .with(toe, BONE, 0.0032, 700)
}

/// The previous owner is still partly in.
fn bone_toe() -> Form {
    join(
        [(-0.020, 0.0), (0.002, 0.012), (0.022, 0.002)].map(|(x, z)| {
            chain(
                &[
                    (v(x, 0.052, 0.180 + z), 0.0080),
                    (v(x, 0.054, 0.208 + z), 0.0058),
                    (v(x, 0.046, 0.232 + z), 0.0078),
                ],
                0.004,
            )
        }),
        0.0,
    )
}

fn knuckle() -> Model {
    let band = hoop(Vec3::ZERO, 0.105, Vec2::new(0.020, 0.030)).rx(PI * 0.5).worn(0.012, |p| {
        let a = p.y.atan2(p.x);
        (a * 7.0).cos() * 0.006 + rough(p * 22.0, 3) * 0.008
    });
    let skull = join(
        [
            egg(v(0.0, 0.165, 0.004), v(0.050, 0.050, 0.056)),
            egg(v(0.0, 0.126, 0.026), v(0.034, 0.030, 0.034)),
        ],
        0.018,
    )
    .cut(&ball(v(0.0195, 0.158, 0.056), 0.0145).both(), 0.004)
    .cut(&egg(v(0.0, 0.137, 0.062), v(0.0065, 0.0105, 0.010)), 0.002)
    .cut(
        &join(
            (0..5).map(|i| {
                let x = (i as f32 - 2.0) * 0.0095;
                limb(v(x, 0.106, 0.052), v(x, 0.121, 0.066), 0.0016, 0.0016)
            }),
            0.0,
        ),
        0.001,
    );
    Model::prop("knuckle").with(band.and(&skull, 0.012), BONE.stain(BLOOD, 0.3), 0.0036, 5200)
}

fn band() -> Model {
    let ring = hoop(Vec3::ZERO, 0.115, Vec2::new(0.013, 0.036)).rx(PI * 0.5).worn(0.008, |p| {
        let a = p.y.atan2(p.x);
        // Letters nobody reads any more.
        let cut = noise(v(a * 16.0, p.z * 90.0, 0.0), 12) > 0.60 && p.z.abs() < 0.020;
        (if cut { -0.0055 } else { 0.0 }) + rough(p * 24.0, 5) * 0.005
    });
    let stone = egg(v(0.0, 0.142, 0.0), v(0.034, 0.020, 0.030)).lumpy(0.02, 0.003, 4);
    let claws = join(
        (0..4).map(|i| {
            let a = i as f32 / 4.0 * TAU + PI * 0.25;
            limb(
                v(a.cos() * 0.036, 0.122, a.sin() * 0.032),
                v(a.cos() * 0.022, 0.163, a.sin() * 0.020),
                0.0068,
                0.0038,
            )
        }),
        0.0,
    );
    Model::prop("band").with(ring.and(&claws, 0.004), COPPER, 0.0036, 4200).with(
        stone,
        Paint { rough: 0.10, ..GORE },
        0.004,
        600,
    )
}

fn pendant(name: &str, inside: [f32; 3]) -> Model {
    let cage = join(
        [
            hoop(Vec3::ZERO, 0.115, Vec2::new(0.013, 0.013)).rx(PI * 0.5),
            limb(v(0.0, -0.115, 0.0), v(0.0, -0.215, 0.0), 0.014, 0.001),
            limb(v(0.115, 0.0, 0.0), v(0.170, 0.0, 0.0), 0.012, 0.001).both(),
            hoop(v(0.0, 0.0, 0.0), 0.020, Vec2::splat(0.007)).rx(PI * 0.5).moved(v(0.0, 0.145, 0.0)),
        ],
        0.008,
    )
    .and(
        &join(
            [0.5f32, 1.5, 2.5, 3.5, 4.5, 5.5].map(|i| {
                let a = i / 6.0 * TAU;
                let out = v(a.cos(), a.sin(), 0.0);
                chain(
                    &[
                        (out * 0.112, 0.0085),
                        (out * 0.080 + Vec3::Z * 0.035, 0.0065),
                        (out * 0.030 + Vec3::Z * 0.050, 0.0025),
                    ],
                    0.005,
                )
            }),
            0.0,
        ),
        0.004,
    )
    .lumpy(0.03, 0.004, 7);
    let eye = egg(Vec3::ZERO, v(0.072, 0.072, 0.036)).lumpy(0.04, 0.005, 3);
    let links = join(
        (0..14).map(|i| {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let t = (i / 2) as f32;
            let at = v(side * (0.014 + t * 0.026 + t * t * 0.0012), 0.180 + t * 0.040, 0.0);
            let turn = if (i / 2) % 2 == 0 { PI * 0.5 } else { 0.35 };
            hoop(Vec3::ZERO, 0.0175, Vec2::splat(0.0048)).rx(PI * 0.5).ry(turn).rz(-side * 0.55).moved(at)
        }),
        0.0,
    );
    Model::prop(name)
        .with(cage, Paint { stain: SLIME, stained: 0.5, ..BRASS }, 0.0036, 4200)
        .with(eye, ember(inside), 0.005, 900)
        .with(links, IRON, 0.0034, 3600)
}

fn drowned_crown() -> Model {
    let ring = hoop(v(0.0, 0.05, 0.0), 0.150, Vec2::new(0.010, 0.030));
    let spires = around(9, |i| {
        let tall = 0.13 + noise(v(i as f32 * 3.7, 0.0, 0.0), 2) * 0.12;
        let bend = noise(v(0.0, i as f32 * 2.3, 0.0), 5) * 0.05 - 0.02;
        chain(
            &[
                (v(0.0, 0.05, 0.150), 0.020),
                (v(bend, 0.05 + tall * 0.6, 0.168), 0.012),
                (v(bend * 0.4, 0.06 + tall, 0.158), 0.002),
            ],
            0.01,
        )
    });
    let gold = ring.and(&spires, 0.018).worn(0.012, |p| rough(p * 16.0, 9) * 0.011);
    let limpets = around(7, |i| {
        let y = 0.03 + noise(v(i as f32, 5.0, 0.0), 1) * 0.05;
        egg(v(0.03, y, 0.163), v(0.021, 0.018, 0.014)).cut(&ball(v(0.03, y, 0.181), 0.0085), 0.003)
    });
    let gems = around(3, |_| egg(v(0.0, 0.05, 0.163), v(0.017, 0.022, 0.012)));
    Model::prop("sunk_crown")
        .with(gold, Paint { stain: SLIME, stained: 0.6, ..BRASS }, 0.0056, 4600)
        .with(limpets, BONE, 0.004, 1300)
        .with(gems, ember([0.05, 0.30, 0.34]), 0.0042, 400)
}

/// Everything here, unposed.
pub fn all() -> Vec<Model> {
    vec![
        pot(),
        mail(),
        robe(),
        cowl(),
        greave(),
        shoe(),
        knuckle(),
        band(),
        pendant("pendant", [0.06, 0.24, 0.28]),
        pendant("locket", [0.24, 0.36, 0.03]),
        drowned_crown(),
    ]
}
