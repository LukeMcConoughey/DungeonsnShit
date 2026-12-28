//! Things made to hurt people. Grips sit at the origin and blades point up;
//! crossbows point along z.

use crate::{
    Model,
    fiends::bone,
    form::{Form, all as join, ball, block, chain, drum, egg, hoop, limb, noise, plate, poly, rough, v},
    heroes::{links, sag, skull},
    paint::{BLOOD, BONE, BRASS, IRON, LEATHER, Paint, STEEL, TIMBER, ember},
};
use das_art::Matter;
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

pub fn all() -> Vec<Model> {
    vec![
        headsman(),
        coffin_lid(),
        censer(),
        arbalest("Arbalest", false),
        arbalest("GallowsBow", true),
        falchion(),
        round_shield(),
        funeral_staff(),
        tomb_sword(),
        king_axe(),
        bolt(),
    ]
}

const BLOODY: Paint = Paint { stain: BLOOD, stained: 0.42, ..STEEL };

fn haft(lo: f32, hi: f32, r: f32) -> Form {
    limb(v(0.0, lo, 0.0), v(0.0, hi, 0.0), r, r * 0.92).lumpy(0.07, 0.004, 3)
}

/// Strips of hide wound round a grip.
fn wrap(lo: f32, hi: f32, r: f32) -> Form {
    drum(v(0.0, (lo + hi) * 0.5, 0.0), (hi - lo) * 0.5, r, r, 0.004)
        .worn(0.004, |p| ((p.y * 190.0) + p.x.atan2(p.z)).cos() * 0.0032)
}

/// Bites taken out of an edge.
fn chipped(p: Vec2, seed: u32) -> f32 {
    let n =
        noise(v(p.x * 21.0, p.y * 21.0, 0.0), seed) + noise(v(p.x * 55.0, p.y * 55.0, 0.0), seed + 1) * 0.4;
    (n - 0.25).max(0.0) * 0.022
}

/// A blade: thick in the middle, nothing at the edge. `outline` is its shape.
fn blade(
    lo: Vec2,
    hi: Vec2,
    half: f32,
    bevel: f32,
    seed: u32,
    outline: impl Fn(Vec2) -> f32 + Send + Sync + 'static,
) -> Form {
    Form::new(lo.extend(-half), hi.extend(half), move |p| {
        let q = Vec2::new(p.x, p.y);
        let d = outline(q) + chipped(q, seed);
        let thick = half * (-d / bevel).clamp(0.0, 1.0).powf(0.8);
        d.max(p.z.abs() - thick) * 0.6
    })
    .worn(0.003, move |p| rough(p * 22.0, seed + 4) * 0.0022)
}

fn headsman() -> Model {
    let edge = blade(Vec2::new(-0.47, 0.42), Vec2::new(0.02, 1.12), 0.024, 0.13, 7, |p| {
        let big = p.distance(Vec2::new(-0.06, 0.78)) - 0.385;
        let top = p.distance(Vec2::new(-0.02, 1.20)) - 0.235;
        let low = p.distance(Vec2::new(-0.03, 0.38)) - 0.225;
        big.max(-top).max(-low).max(p.x - 0.01)
    });
    let etched = edge.worn(0.004, |p| {
        let r = Vec2::new(p.x + 0.06, p.y - 0.78).length();
        -(1.0 - ((r - 0.235).abs() * 260.0).min(1.0)) * 0.004
    });
    let socket = block(v(0.0, 0.78, 0.0), v(0.046, 0.115, 0.040), 0.014).and(
        &chain(
            &[(v(0.03, 0.80, 0.0), 0.030), (v(0.115, 0.83, 0.0), 0.022), (v(0.215, 0.79, 0.0), 0.002)],
            0.01,
        ),
        0.02,
    );
    Model::prop("Headsman")
        .with(haft(-0.42, 1.02, 0.021), TIMBER, 0.010, 500)
        .with(wrap(-0.16, 0.20, 0.0275), LEATHER, 0.006, 700)
        .with(etched, BLOODY, 0.008, 2200)
        .with(socket, IRON, 0.008, 700)
        .with(
            limb(v(0.0, 1.0, 0.0), v(0.0, 1.17, 0.0), 0.022, 0.002)
                .and(&ball(v(0.0, -0.44, 0.0), 0.034), 0.0),
            IRON,
            0.008,
            400,
        )
        .with(links(&sag(v(0.02, 0.62, 0.03), v(0.03, 0.22, 0.03), -0.0, 6), 0.022), IRON, 0.005, 1000)
}

fn coffin_lid() -> Model {
    let shape = poly(vec![
        Vec2::new(-0.17, -0.62),
        Vec2::new(0.17, -0.62),
        Vec2::new(0.315, 0.24),
        Vec2::new(0.19, 0.55),
        Vec2::new(-0.19, 0.55),
        Vec2::new(-0.315, 0.24),
    ]);
    let rim = shape.clone();
    let boards =
        plate(Vec2::new(-0.33, -0.64), Vec2::new(0.33, 0.57), 0.0, 0.028, 0.008, shape).worn(0.014, |p| {
            let plank = ((p.x + 0.33) / 0.112).fract();
            let gap = (1.0 - (plank.min(1.0 - plank) * 16.0).min(1.0)) * -0.012;
            let grain = noise(v(p.x * 70.0, p.y * 5.0, 1.0), 5) * 0.003;
            let gouge = ((p.x * 0.8 + p.y * 1.1 + 0.1) * 26.0).sin().max(0.93) - 0.93;
            gap + grain - gouge * 0.12 * f32::from(u8::from(p.z > 0.0))
        });
    let edge = Form::new(v(-0.34, -0.65, -0.045), v(0.34, 0.58, 0.045), move |p| {
        let d = rim(Vec2::new(p.x, p.y));
        Vec2::new(d, p.z).abs().max(Vec2::ZERO).max_element().max(0.0) - 0.0
            + (d.abs() - 0.020).max(p.z.abs() - 0.040).min(0.0)
            - (0.0f32).max(0.0)
            + ((d.abs() - 0.020).max(p.z.abs() - 0.040)).max(0.0)
            - Vec2::new(d, p.z).abs().max_element()
    })
    .lumpy(0.05, 0.003, 4);
    let straps = join(
        [-0.36f32, 0.02, 0.38].map(|y| {
            let w = if y > 0.24 { 0.255 } else { 0.262 + y * 0.12 };
            block(v(0.0, y, 0.028), v(w, 0.026, 0.012), 0.004)
        }),
        0.0,
    )
    .lumpy(0.05, 0.004, 8);
    let nails = join(
        [-0.36f32, 0.02, 0.38]
            .into_iter()
            .flat_map(|y| [-0.2f32, -0.1, 0.1, 0.2].map(|x| egg(v(x, y, 0.041), v(0.013, 0.013, 0.009)))),
        0.0,
    );
    let cross = block(v(0.0, 0.06, 0.046), v(0.020, 0.31, 0.014), 0.004)
        .and(&block(v(0.0, 0.19, 0.046), v(0.115, 0.020, 0.014), 0.004), 0.004)
        .lumpy(0.04, 0.004, 5);
    Model::prop("CoffinLid")
        .with(boards, TIMBER, 0.010, 2400)
        .with(edge, IRON, 0.010, 1300)
        .with(straps, IRON, 0.009, 800)
        .with(cross, BRASS, 0.008, 700)
        .with(nails, IRON, 0.007, 500)
        .with(skull().sized(0.95).stretched(v(1.0, 1.0, 0.75)).moved(v(0.0, 0.09, 0.035)), BONE, 0.006, 1700)
}

fn censer() -> Model {
    let stick = chain(
        &[
            (v(0.0, -0.95, 0.0), 0.014),
            (v(0.012, -0.40, 0.008), 0.020),
            (v(-0.006, 0.10, -0.004), 0.022),
            (v(0.010, 0.62, 0.0), 0.024),
            (v(-0.018, 0.94, 0.0), 0.030),
        ],
        0.03,
    )
    .and(
        &chain(
            &[
                (v(-0.018, 0.92, 0.0), 0.026),
                (v(-0.135, 1.05, 0.02), 0.020),
                (v(-0.150, 1.26, 0.03), 0.014),
                (v(-0.055, 1.42, 0.02), 0.004),
            ],
            0.02,
        ),
        0.03,
    )
    .and(
        &chain(
            &[
                (v(-0.012, 0.92, 0.0), 0.025),
                (v(0.115, 1.03, -0.02), 0.019),
                (v(0.150, 1.22, -0.02), 0.013),
                (v(0.105, 1.37, 0.0), 0.003),
            ],
            0.02,
        ),
        0.03,
    )
    .and(
        &chain(
            &[(v(0.0, 0.92, 0.0), 0.022), (v(0.0, 1.03, -0.12), 0.016), (v(0.01, 1.22, -0.14), 0.004)],
            0.02,
        ),
        0.03,
    )
    .worn(0.008, |p| rough(p * 26.0, 6) * 0.006 + noise(v(p.x * 60.0, p.y * 7.0, p.z * 60.0), 2) * 0.003);
    let burn = skull().sized(1.12).moved(v(0.0, 1.035, 0.012));
    let inside = egg(v(0.0, 1.175, 0.0), v(0.066, 0.075, 0.085))
        .and(&egg(v(0.032, 1.160, 0.072), v(0.020, 0.018, 0.018)).both(), 0.01);
    let bars = join(
        (0..6).map(|i| {
            let a = i as f32 / 6.0 * PI * 2.0 + 0.5;
            let d = v(a.sin(), 0.0, a.cos());
            chain(
                &[
                    (v(0.0, 0.985, 0.0) + d * 0.05, 0.0075),
                    (v(0.0, 1.14, 0.0) + d * 0.142, 0.0075),
                    (v(0.0, 1.31, 0.0) + d * 0.075, 0.0075),
                ],
                0.01,
            )
        }),
        0.004,
    )
    .and(&hoop(v(0.0, 1.14, 0.0), 0.142, Vec2::splat(0.008)), 0.004)
    .and(&hoop(v(0.0, 1.30, 0.0), 0.080, Vec2::splat(0.008)), 0.004);
    let charred = Paint::new(Matter::Wood, [0.155, 0.125, 0.11], [0.085, 0.075, 0.072], 0.9)
        .edge([0.36, 0.30, 0.26], 0.6);
    let sooty = Paint { stain: [0.05, 0.04, 0.04], stained: 0.6, ..BONE };
    Model::prop("Censer")
        .with(stick, charred, 0.009, 2600)
        .with(burn, sooty, 0.006, 2000)
        .with(inside, ember([1.0, 0.36, 0.05]), 0.010, 400)
        .with(bars, IRON, 0.006, 1500)
        .with(wrap(-0.12, 0.16, 0.0275), LEATHER, 0.006, 600)
        .with(links(&[v(-0.15, 1.24, 0.03), v(-0.155, 1.02, 0.05)], 0.018), IRON, 0.004, 500)
        .with(skull().sized(0.42).moved(v(-0.155, 0.945, 0.045)), BONE, 0.0045, 700)
}

fn arbalest(name: &str, crude: bool) -> Model {
    let stock = join(
        [
            block(v(0.0, 0.055, 0.42), v(0.026, 0.030, 0.42), 0.010),
            limb(v(0.0, 0.03, 0.05), v(0.0, -0.045, -0.24), 0.030, 0.046),
            limb(v(0.0, 0.03, 0.02), v(0.0, -0.075, 0.0), 0.020, 0.018),
        ],
        0.03,
    )
    .cut(&block(v(0.0, 0.092, 0.45), v(0.007, 0.012, 0.45), 0.002), 0.002)
    .worn(0.005, |p| noise(v(p.x * 60.0, p.y * 60.0, p.z * 7.0), 2) * 0.004);
    let arm = |r: f32| {
        chain(
            &[
                (v(0.0, 0.055, 0.80), r),
                (v(0.20, 0.060, 0.775), r * 0.9),
                (v(0.40, 0.065, 0.66), r * 0.7),
                (v(0.50, 0.065, 0.54), r * 0.5),
            ],
            0.02,
        )
        .both()
    };
    let cord = limb(v(0.0, 0.090, 0.22), v(0.498, 0.068, 0.545), 0.0048, 0.0048).both();
    let mut m = Model::prop(name).with(stock, TIMBER, 0.009, 1700);
    if crude {
        // Two shins and a lot of twine.
        let shins = bone(v(0.0, 0.055, 0.79), v(0.47, 0.065, 0.58), 0.026).both();
        m = m.with(shins, BONE, 0.008, 1100).with(
            wrap(-0.05, 0.05, 0.047).rx(PI * 0.5).moved(v(0.0, 0.055, 0.79)),
            LEATHER,
            0.007,
            500,
        );
    } else {
        let jawbone = skull().sized(0.72).moved(v(0.0, 0.020, 0.845));
        m = m
            .with(arm(0.026).lumpy(0.03, 0.003, 3), IRON, 0.008, 1300)
            .with(jawbone, BONE, 0.0055, 1200)
            .with(
                block(v(0.0, 0.055, 0.62), v(0.034, 0.038, 0.030), 0.006)
                    .and(&block(v(0.0, 0.055, 0.28), v(0.034, 0.038, 0.022), 0.006), 0.0)
                    .and(
                        &chain(
                            &[
                                (v(0.034, 0.05, 0.16), 0.009),
                                (v(0.095, 0.03, 0.12), 0.008),
                                (v(0.105, -0.05, 0.08), 0.008),
                            ],
                            0.01,
                        ),
                        0.005,
                    ),
                BRASS,
                0.007,
                700,
            );
    }
    m.with(cord, LEATHER, 0.005, 400)
        .with(limb(v(0.0, 0.098, 0.24), v(0.0, 0.098, 0.93), 0.0065, 0.0065), TIMBER, 0.006, 200)
        .with(limb(v(0.0, 0.098, 0.91), v(0.0, 0.098, 1.02), 0.017, 0.001), STEEL, 0.005, 200)
}

fn falchion() -> Model {
    let edge = blade(Vec2::new(-0.13, 0.07), Vec2::new(0.09, 0.98), 0.014, 0.05, 17, |p| {
        let t = ((p.y - 0.08) / 0.88).clamp(0.0, 1.0);
        let back = p.x - 0.022 - t * 0.024;
        let front = -p.x - 0.026 - (t * t) * 0.085 + (t - 0.86).max(0.0) * 0.72;
        back.max(front).max(0.08 - p.y).max(p.y - 0.96)
    });
    let crust = edge
        .swell(0.009)
        .within(&Form::new(v(-0.2, 0.0, -0.1), v(0.2, 1.0, 0.1), |p| 0.03 - rough(p * 9.0, 40) * 0.08));
    let guard = chain(
        &[(v(-0.105, 0.035, 0.0), 0.012), (v(0.0, 0.065, 0.0), 0.018), (v(0.105, 0.095, 0.0), 0.012)],
        0.01,
    );
    Model::prop("Falchion")
        .with(edge, Paint { stain: [0.30, 0.13, 0.055], stained: 0.6, ..STEEL }, 0.007, 1400)
        .with(
            crust.lumpy(0.02, 0.006, 3),
            Paint { stained: 0.7, stain: [0.13, 0.16, 0.08], ..BONE },
            0.007,
            700,
        )
        .with(guard.and(&ball(v(0.0, -0.15, 0.0), 0.027), 0.0), IRON, 0.007, 500)
        .with(wrap(-0.13, 0.05, 0.018), LEATHER, 0.005, 500)
}

fn round_shield() -> Model {
    let bite = poly(vec![
        Vec2::new(0.10, 0.50),
        Vec2::new(0.02, 0.22),
        Vec2::new(0.16, 0.10),
        Vec2::new(0.24, 0.16),
        Vec2::new(0.55, 0.05),
        Vec2::new(0.55, 0.55),
    ]);
    let gone = bite.clone();
    let boards = plate(Vec2::splat(-0.42), Vec2::splat(0.42), 0.0, 0.020, 0.006, move |p| {
        (p.length() - 0.40).max(-bite(p) + noise(v(p.x * 30.0, p.y * 30.0, 0.0), 3) * 0.02)
    })
    .worn(0.014, |p| {
        let plank = ((p.x + 0.42) / 0.12).fract();
        (1.0 - (plank.min(1.0 - plank) * 15.0).min(1.0)) * -0.011
            + noise(v(p.x * 70.0, p.y * 5.0, 2.0), 5) * 0.004
    });
    let rim = hoop(Vec3::ZERO, 0.405, Vec2::new(0.018, 0.028)).rx(PI * 0.5);
    let rim = Form::new(rim.lo, rim.hi, move |p| rim.at(p).max(0.03 - gone(Vec2::new(p.x, p.y))))
        .lumpy(0.05, 0.006, 7);
    let boss = egg(v(0.0, 0.0, 0.02), v(0.095, 0.095, 0.070))
        .and(&limb(v(0.0, 0.0, 0.07), v(0.0, 0.0, 0.17), 0.022, 0.002), 0.02);
    let rusted = Paint { stain: [0.30, 0.13, 0.055], stained: 0.62, ..IRON };
    Model::prop("RoundShield")
        .with(boards, Paint { stain: [0.10, 0.13, 0.05], stained: 0.5, ..TIMBER }, 0.010, 1600)
        .with(rim, rusted, 0.009, 1200)
        .with(boss, rusted, 0.009, 600)
}

fn funeral_staff() -> Model {
    let pole = limb(v(0.0, -0.95, 0.0), v(0.0, 1.02, 0.0), 0.017, 0.017)
        .worn(0.006, |p| ((p.y * 42.0) + p.x.atan2(p.z) * 2.0).cos() * 0.003)
        .and(&join([-0.4f32, 0.3, 0.8].map(|y| egg(v(0.0, y, 0.0), v(0.032, 0.022, 0.032))), 0.0), 0.01);
    let cross = [(-0.24f32, 1.24f32), (-0.12, 1.32), (0.0, 1.38), (0.12, 1.32), (0.24, 1.24)];
    let branches = join(
        cross.map(|(x, y)| {
            chain(
                &[
                    (v(0.0, 0.98, 0.0), 0.015),
                    (v(x * 0.9, 1.03 + (0.24 - x.abs()) * 0.1, 0.0), 0.012),
                    (v(x, y - 0.10, 0.0), 0.011),
                ],
                0.02,
            )
            .and(&drum(v(x, y - 0.09, 0.0), 0.008, 0.024, 0.034, 0.003), 0.006)
        }),
        0.01,
    );
    let wax = join(
        cross.map(|(x, y)| {
            limb(v(x, y - 0.08, 0.0), v(x, y - 0.01, 0.0), 0.018, 0.015)
                .and(&limb(v(x + 0.013, y - 0.05, 0.008), v(x + 0.018, y - 0.15, 0.010), 0.008, 0.003), 0.012)
                .and(&limb(v(x - 0.012, y - 0.05, 0.006), v(x - 0.018, y - 0.12, 0.010), 0.007, 0.003), 0.012)
        }),
        0.0,
    );
    let flames = join(cross.map(|(x, y)| egg(v(x, y + 0.024, 0.0), v(0.0095, 0.026, 0.0095))), 0.0);
    let bell = drum(v(0.0, 0.86, 0.075), 0.045, 0.052, 0.022, 0.008)
        .cut(&drum(v(0.0, 0.84, 0.075), 0.045, 0.042, 0.014, 0.0), 0.0);
    Model::prop("FuneralStaff")
        .with(pole, BRASS, 0.008, 1300)
        .with(branches, BRASS, 0.007, 1700)
        .with(wax, Paint::new(Matter::Flesh, [0.50, 0.45, 0.35], [0.42, 0.37, 0.28], 0.4), 0.006, 1300)
        .with(flames, ember([0.35, 1.0, 0.62]), 0.005, 400)
        .with(bell, IRON, 0.006, 500)
}

fn tomb_sword() -> Model {
    let edge = blade(Vec2::new(-0.145, 0.14), Vec2::new(0.145, 2.02), 0.030, 0.075, 23, |p| {
        let t = (p.y - 0.15) / 1.85;
        let half = 0.128 - t * 0.026;
        let tip = (p.x.abs() * 0.55 + p.y - 2.0) * 0.85;
        (p.x.abs() - half).max(0.15 - p.y).max(tip)
    })
    .worn(0.010, |p| {
        // Letters down the middle that nobody reads any more.
        let c = v((p.x * 38.0).floor(), (p.y * 24.0).floor(), 0.0);
        let f = Vec2::new((p.x * 38.0).fract() - 0.5, (p.y * 24.0).fract() - 0.5);
        let on = noise(c * 1.37, 8) > -0.1 && p.x.abs() < 0.053 && p.y < 1.55 && p.y > 0.3;
        if on && f.x.abs() < 0.24 && f.y.abs() < 0.36 { -0.008 } else { 0.0 }
    });
    let guard = chain(
        &[
            (v(0.0, 0.11, 0.0), 0.040),
            (v(0.17, 0.14, 0.0), 0.028),
            (v(0.27, 0.23, 0.0), 0.018),
            (v(0.25, 0.31, 0.0), 0.003),
        ],
        0.03,
    )
    .both();
    Model::prop("TombSword")
        .with(edge, Paint { base: [0.27, 0.26, 0.265], stain: BLOOD, stained: 0.44, ..STEEL }, 0.010, 4200)
        .with(guard, IRON, 0.009, 1200)
        .with(skull().sized(0.70).moved(v(0.0, 0.085, 0.0)), BONE, 0.006, 1000)
        .with(skull().flipped().rx(PI).sized(0.55).moved(v(0.0, -0.36, 0.0)), IRON, 0.007, 700)
        .with(wrap(-0.37, 0.08, 0.026), LEATHER, 0.007, 900)
}

fn king_axe() -> Model {
    let edge = blade(Vec2::new(-0.42, 0.66), Vec2::new(0.42, 1.52), 0.030, 0.12, 29, |p| {
        let q = Vec2::new(p.x.abs(), p.y - 1.08);
        let big = q.distance(Vec2::new(0.02, 0.0)) - 0.39;
        let top = q.distance(Vec2::new(0.06, 0.50)) - 0.30;
        let low = q.distance(Vec2::new(0.06, -0.50)) - 0.30;
        big.max(-top).max(-low)
    });
    let shaft = join(
        (0..12).map(|i| {
            let y = -0.52 + i as f32 * 0.155;
            egg(v(0.0, y, 0.0), v(0.034, 0.088, 0.032))
                .and(&limb(v(0.0, y, 0.0), v(0.0, y + 0.02, -0.055), 0.013, 0.004), 0.012)
        }),
        0.022,
    );
    let regal =
        Paint { base: [0.60, 0.42, 0.16], alt: [0.34, 0.26, 0.13], edge: [0.95, 0.76, 0.38], ..BRASS };
    let blue = join([v(0.034, 1.23, 0.075), v(-0.034, 1.23, 0.075)].map(|p| ball(p, 0.015)), 0.0);
    Model::prop("KingAxe")
        .with(edge, BLOODY, 0.010, 3400)
        .with(shaft, BONE, 0.008, 2400)
        .with(skull().sized(1.2).moved(v(0.0, 1.098, 0.0)), BONE, 0.0065, 2200)
        .with(blue, ember([0.30, 0.85, 1.0]), 0.006, 120)
        .with(
            hoop(v(0.0, 0.90, 0.0), 0.046, Vec2::new(0.012, 0.026))
                .and(&hoop(v(0.0, -0.30, 0.0), 0.046, Vec2::new(0.012, 0.026)), 0.0),
            regal,
            0.007,
            900,
        )
        .with(limb(v(0.0, 1.38, 0.0), v(0.0, 1.76, 0.0), 0.030, 0.001), IRON, 0.008, 300)
}

fn bolt() -> Model {
    let vane = |a: f32| {
        plate(Vec2::new(0.0, -0.30), Vec2::new(0.055, -0.14), 0.0, 0.003, 0.001, |p| {
            (p.x - 0.045 + (p.y + 0.22).abs() * 0.3).max(-p.x).max(p.y + 0.15).max(-0.29 - p.y)
        })
        .ry(a)
    };
    Model::prop("Bolt")
        .with(limb(v(0.0, -0.30, 0.0), v(0.0, 0.26, 0.0), 0.010, 0.010).rx(PI * 0.5), TIMBER, 0.008, 160)
        .with(limb(v(0.0, 0.24, 0.0), v(0.0, 0.40, 0.0), 0.028, 0.001).rx(PI * 0.5), STEEL, 0.008, 160)
        .with(join([vane(0.0), vane(2.1), vane(4.2)], 0.0).rx(PI * 0.5), LEATHER, 0.004, 240)
}
