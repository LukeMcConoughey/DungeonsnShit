//! Pictures for skills, boons and items: small still lifes of the things the game is
//! made of, arranged by hand, lit from one side and photographed.

use crate::{
    Model, arms,
    fiends::bone,
    form::{Form, all as join, ball, block, chain, drum, egg, limb, noise, rough, v},
    heroes::{claw, jaw, skull},
    keep, look, map,
    paint::{BONE, BRASS, CORPSE, IRON, LEATHER, Paint, STONE, ember},
    rites, spoils, things,
};
use das_art::{Matter, Picture, Shape};
use glam::{EulerRot, Mat4, Quat, Vec3};
use std::{collections::HashMap, f32::consts::PI};

pub const SIZE: usize = 112;
/// Painted this many times larger, then reduced.
const FINE: usize = 3;

const FIRE: [f32; 3] = [1.0, 0.26, 0.04];
const COLD: [f32; 3] = [0.34, 0.60, 0.72];
const STORM: [f32; 3] = [0.52, 0.46, 0.95];
const BILE: [f32; 3] = [0.44, 0.60, 0.08];
const BLOOD: [f32; 3] = [0.62, 0.035, 0.025];
const DUST: [f32; 3] = [0.48, 0.38, 0.27];

const GLASS: Paint = Paint::new(Matter::Iron, [0.16, 0.20, 0.13], [0.09, 0.12, 0.08], 0.12)
    .edge([0.46, 0.50, 0.36], 0.6)
    .stain([0.10, 0.07, 0.04], 0.4);

/// Things only ever seen in pictures.
fn subjects() -> Vec<Model> {
    let tongue = |x: f32, h: f32, lean: f32| {
        chain(
            &[
                (v(x, 0.05, 0.0), 0.12 * h),
                (v(x + lean * 0.3, 0.30 * h, 0.02), 0.15 * h),
                (v(x - lean * 0.2, 0.62 * h, 0.0), 0.085 * h),
                (v(x + lean, 1.0 * h, 0.0), 0.006),
            ],
            0.06,
        )
    };
    let fire = join([tongue(0.0, 1.0, 0.10), tongue(-0.17, 0.66, -0.12), tongue(0.18, 0.74, 0.13)], 0.04)
        .lumpy(0.16, 0.03, 5);
    let fork = {
        let mut p = v(0.10, 1.0, 0.0);
        let mut arms = Vec::new();
        for i in 0..7 {
            let side = if i % 2 == 0 { -1.0 } else { 0.75 };
            let q = p + v(side * 0.155, -0.145, noise(v(i as f32, 0.0, 0.0), 3) * 0.06);
            let r = 0.034 - i as f32 * 0.0035;
            arms.push(limb(p, q, r, r * 0.8));
            if i == 1 || i == 3 {
                let s = q + v(side * 0.20, -0.17, 0.0);
                arms.push(limb(q, s, r * 0.6, r * 0.4));
                arms.push(limb(s, s + v(-side * 0.07, -0.15, 0.0), r * 0.4, 0.003));
            }
            p = q;
        }
        join(arms, 0.0)
    };
    let boot = join(
        [
            limb(v(0.0, 0.10, -0.02), v(0.0, 0.42, -0.03), 0.062, 0.082),
            limb(v(0.0, 0.055, -0.03), v(0.0, 0.045, 0.17), 0.058, 0.046),
            block(v(0.0, 0.012, 0.065), v(0.055, 0.014, 0.155), 0.01),
            drum(v(0.0, 0.43, -0.03), 0.03, 0.095, 0.10, 0.012),
        ],
        0.03,
    )
    .cut(&drum(v(0.0, 0.46, -0.03), 0.06, 0.07, 0.078, 0.01), 0.01)
    .worn(0.012, |p| (p.y * 60.0 + noise(p * 14.0, 2) * 3.0).sin() * 0.004 + rough(p * 18.0, 7) * 0.007);
    let buckles = join(
        [0.12, 0.20, 0.30].map(|y| {
            drum(v(0.0, y, -0.022), 0.013, 0.076 + y * 0.03, 0.076 + y * 0.03, 0.005)
                .and(&block(v(0.045, y, 0.055), v(0.018, 0.018, 0.008), 0.004), 0.0)
        }),
        0.0,
    );
    let bottle = join(
        [
            egg(v(0.0, 0.14, 0.0), v(0.13, 0.14, 0.13)),
            limb(v(0.0, 0.24, 0.0), v(0.0, 0.40, 0.0), 0.042, 0.036),
            drum(v(0.0, 0.40, 0.0), 0.016, 0.052, 0.052, 0.01),
        ],
        0.03,
    )
    .lumpy(0.12, 0.012, 4);
    let cork = drum(v(0.0, 0.44, 0.0), 0.036, 0.030, 0.036, 0.008);
    let wrap =
        join([drum(v(0.0, 0.30, 0.0), 0.022, 0.050, 0.050, 0.01), ball(v(0.045, 0.30, 0.02), 0.02)], 0.01)
            .lumpy(0.03, 0.006, 2);
    let bell = drum(v(0.0, 0.18, 0.0), 0.19, 0.20, 0.10, 0.03)
        .and(&drum(v(0.0, 0.02, 0.0), 0.028, 0.245, 0.225, 0.015), 0.03)
        .and(&egg(v(0.0, 0.37, 0.0), v(0.10, 0.06, 0.10)), 0.03)
        .cut(&drum(v(0.0, 0.10, 0.0), 0.22, 0.17, 0.09, 0.02), 0.01)
        .and(
            &crate::form::hoop(v(0.0, 0.0, 0.0), 0.045, glam::Vec2::splat(0.014))
                .rx(PI * 0.5)
                .moved(v(0.0, 0.46, 0.0)),
            0.01,
        )
        .lumpy(0.10, 0.008, 6);
    let clapper =
        limb(v(0.0, 0.2, 0.0), v(0.03, -0.05, 0.0), 0.012, 0.03).and(&ball(v(0.03, -0.06, 0.0), 0.04), 0.02);
    let maul = block(v(0.0, 0.86, 0.0), v(0.21, 0.115, 0.115), 0.03)
        .worn(0.02, |p| rough(p * 13.0, 5) * 0.016)
        .and(&drum(v(0.0, 0.86, 0.0), 0.14, 0.05, 0.05, 0.01).rz(0.0), 0.0);
    let haft = limb(v(0.0, 0.0, 0.0), v(0.0, 1.02, 0.0), 0.030, 0.026).lumpy(0.10, 0.006, 3);
    let (flesh, horn) = claw(1.0, 0.03);
    let wrist = limb(v(0.62, 1.545, 0.0), v(0.80, 1.545, 0.0), 0.034, 0.030);
    let to = |f: Form| f.moved(v(-0.78, -1.545, 0.0)).rz(PI * 0.5);
    let rock = egg(Vec3::ZERO, v(0.30, 0.27, 0.28)).worn(0.09, |p| {
        let (near, second, _) = crate::form::cells(p * 5.0, 4);
        (near - second).max(-0.6) * 0.10 + rough(p * 6.0, 2) * 0.05
    });
    let gape =
        |open: f32| skull().and(&jaw().moved(v(0.0, -0.01, -0.02)).rx(open), 0.0).moved(v(0.0, 1.54, 0.0));
    vec![
        Model::prop("fire").with(fire, ember([1.0, 0.27, 0.035]), 0.016, 1500),
        Model::prop("coldfire").with(fork.clone(), ember([0.55, 0.52, 1.0]), 0.010, 1500),
        Model::prop("boot").with(boot, LEATHER, 0.009, 2200).with(buckles, IRON, 0.007, 900),
        Model::prop("bottle")
            .with(bottle, GLASS, 0.009, 2000)
            .with(cork, LEATHER, 0.007, 300)
            .with(wrap, LEATHER, 0.007, 500),
        Model::prop("bell").with(bell, BRASS, 0.011, 2400).with(clapper, IRON, 0.01, 400),
        Model::prop("maul").with(maul, STONE, 0.014, 1400).with(haft, LEATHER, 0.012, 700),
        Model::prop("hand").with(to(flesh.and(&wrist, 0.03)), CORPSE, 0.006, 2600).with(
            to(horn),
            BONE,
            0.004,
            500,
        ),
        Model::prop("rock").with(rock, STONE, 0.018, 1800),
        Model::prop("screamer").with(gape(0.42), BONE, 0.007, 3600),
        Model::prop("grin").with(gape(0.0), BONE, 0.007, 3600),
        Model::prop("block").with(
            drum(v(0.0, 0.16, 0.0), 0.16, 0.20, 0.18, 0.02).lumpy(0.08, 0.012, 4),
            crate::paint::TIMBER.stain(crate::paint::BLOOD, 0.5),
            0.012,
            1500,
        ),
        Model::prop("splint").with(bone(v(-0.2, 0.0, 0.0), v(0.2, 0.0, 0.0), 0.03), BONE, 0.008, 600),
    ]
}

/// One thing in a picture: its name, where it is, how it is turned, how big.
type Part = (&'static str, [f32; 3], [f32; 3], f32);

struct Still {
    name: &'static str,
    /// The light behind it.
    haze: [f32; 3],
    parts: Vec<Part>,
}

fn still(name: &'static str, haze: [f32; 3], parts: impl Into<Vec<Part>>) -> Still {
    Still { name, haze, parts: parts.into() }
}

fn one(prop: &'static str, turn: [f32; 3]) -> Vec<Part> {
    vec![(prop, [0.0; 3], turn, 1.0)]
}

/// Copies of a thing fanned about a point `out` below it.
fn fan(prop: &'static str, count: usize, spread: f32, out: f32, size: f32) -> Vec<Part> {
    (0..count)
        .map(|i| {
            let a = (i as f32 / (count.max(2) - 1) as f32 - 0.5) * spread;
            (prop, [-a.sin() * out, a.cos() * out, i as f32 * 0.03], [0.0, 0.0, a], size)
        })
        .collect()
}

fn stills() -> Vec<Still> {
    const UP: [f32; 3] = [0.0; 3];
    let bolts = |n: usize, spread: f32| {
        fan("Bolt", n, spread, 0.35, 1.0)
            .into_iter()
            .map(|(p, at, t, s)| (p, at, [-PI * 0.5, 0.0, t[2]], s))
            .collect::<Vec<Part>>()
    };
    let bolt = |x: f32, y: f32, z: f32, a: f32| -> Part { ("Bolt", [x, y, z], [-PI * 0.5, 0.0, a], 1.0) };
    vec![
        // The Warden.
        still("cleave", DUST, one("Headsman", [0.25, 0.4, -0.75])),
        still(
            "cyclone",
            DUST,
            (0..3).map(|i| ("Headsman", [0.0; 3], [0.0, 0.25, i as f32 * PI / 1.5], 1.0)).collect::<Vec<_>>(),
        ),
        still(
            "skullsplitter",
            BLOOD,
            [
                ("Headsman", [0.36, 0.02, 0.05], [0.0, 0.35, 0.42], 0.72),
                ("grin", [-0.02, -1.45, 0.0], [0.0, -0.3, 0.0], 1.0),
            ],
        ),
        still(
            "earthsplitter",
            DUST,
            [
                ("teeth_a", [-0.55, 0.0, 0.0], UP, 0.7),
                ("teeth_b", [0.0, 0.0, 0.1], [0.0, 0.7, 0.0], 1.1),
                ("teeth_a", [0.62, 0.0, 0.0], [0.0, 2.0, 0.0], 0.8),
            ],
        ),
        still("shield_rush", DUST, one("CoffinLid", [0.0, 0.5, -0.22])),
        still(
            "burning_vanguard",
            FIRE,
            [
                ("CoffinLid", [0.0, 0.0, 0.0], [0.0, 0.5, -0.22], 1.0),
                ("fire", [-0.30, 0.05, 0.12], [0.0, 0.0, 0.2], 0.7),
                ("fire", [0.26, -0.15, 0.2], [0.0, 1.0, -0.2], 0.6),
            ],
        ),
        still("winters_oath", COLD, one("rime_b", [0.0, 0.5, 0.0])),
        still(
            "avalanche",
            COLD,
            [
                ("rime_a", [-0.6, 0.0, 0.0], [0.0, 0.0, 0.35], 0.8),
                ("rime_b", [0.0, 0.0, 0.2], [0.0, 0.5, 0.0], 1.2),
                ("rime_a", [0.6, 0.0, 0.0], [0.0, 2.0, -0.35], 0.8),
            ],
        ),
        still(
            "long_sentence",
            BLOOD,
            [
                ("fetters", [-0.42, 0.0, 0.0], [0.0, 3.3, 0.24], 0.85),
                ("fetters", [0.0, 0.0, 0.2], [0.0, 0.2, 0.0], 1.0),
                ("fetters", [0.42, 0.0, 0.0], [0.0, 0.0, -0.24], 0.85),
            ],
        ),
        // The Ashcaller.
        still(
            "ember",
            FIRE,
            [("hand", [0.0, -0.20, 0.0], [0.5, 0.5, 0.0], 1.6), ("fire", [0.02, 0.10, 0.10], UP, 0.42)],
        ),
        still(
            "dragons_breath",
            FIRE,
            [
                ("screamer", [0.0, -1.55, 0.0], [0.0, 0.75, 0.0], 1.0),
                ("fire", [0.10, -0.02, 0.12], [0.3, 0.0, -1.75], 0.42),
                ("fire", [0.08, -0.05, 0.14], [0.0, 1.0, -1.45], 0.30),
            ],
        ),
        still(
            "fireball",
            FIRE,
            [
                ("screamer", [0.0, -1.62, 0.05], [0.0, 0.3, 0.0], 1.0),
                ("fire", [0.0, -0.10, -0.10], UP, 0.50),
                ("fire", [-0.10, -0.08, -0.06], [0.0, 1.0, 0.35], 0.36),
                ("fire", [0.11, -0.08, -0.06], [0.0, 2.0, -0.35], 0.36),
            ],
        ),
        still(
            "meteor",
            FIRE,
            [
                ("rock", [0.0, 0.0, 0.1], UP, 1.0),
                ("fire", [0.12, 0.14, -0.05], [0.0, 0.0, -0.75], 1.0),
                ("fire", [-0.08, 0.20, -0.1], [0.0, 1.0, -0.45], 0.8),
                ("fire", [0.22, -0.02, -0.1], [0.0, 2.0, -1.05], 0.8),
            ],
        ),
        still("oil_flask", [0.30, 0.20, 0.10], one("bottle", [0.25, 0.3, 0.45])),
        still(
            "hellmouth",
            FIRE,
            [
                ("brazier", [0.0, 0.0, 0.0], UP, 1.0),
                ("fire", [0.0, 0.62, 0.0], UP, 0.75),
                ("fire", [0.0, 0.62, 0.1], [0.0, 1.6, 0.1], 0.55),
            ],
        ),
        still("stormcall", STORM, one("coldfire", UP)),
        still(
            "tempest",
            STORM,
            [
                ("coldfire", [-0.42, 0.10, 0.0], [0.0, 0.0, 0.2], 0.8),
                ("coldfire", [0.0, 0.0, 0.1], UP, 1.0),
                ("coldfire", [0.42, 0.12, 0.0], [0.0, 3.0, -0.2], 0.8),
            ],
        ),
        still(
            "nine_pyres",
            FIRE,
            [
                ("stake", [-0.85, 0.0, -0.4], UP, 0.75),
                ("stake", [0.0, 0.0, 0.3], [0.0, 1.0, 0.0], 1.0),
                ("stake", [0.85, 0.0, -0.4], [0.0, 2.0, 0.0], 0.75),
                ("fire", [0.0, 0.05, 0.55], UP, 0.8),
                ("fire", [-0.85, 0.05, 0.0], UP, 0.6),
                ("fire", [0.85, 0.05, 0.0], [0.0, 1.0, 0.0], 0.6),
            ],
        ),
        // The Gravestalker.
        still("quickshot", DUST, one("Arbalest", [0.9, 0.0, 0.7])),
        still(
            "winter_quiver",
            COLD,
            [bolt(0.0, 0.25, 0.1, 0.6), ("rime_a", [0.05, -0.35, 0.0], [0.0, 0.0, 0.0], 0.55)],
        ),
        still("fan_of_thorns", BLOOD, bolts(5, 1.3)),
        still(
            "arrow_storm",
            DUST,
            (0..7)
                .map(|i| {
                    let x = (i as f32 - 3.0) * 0.12;
                    bolt(x, [0.0, 0.22, -0.12, 0.30, 0.05, -0.18, 0.16][i], 0.0, PI + 0.22)
                })
                .collect::<Vec<_>>(),
        ),
        still("shadow_step", STORM, one("crow_up", [0.55, 0.7, 0.0])),
        still(
            "nightfall",
            BILE,
            [
                ("crow_up", [-0.12, 0.12, 0.0], [0.5, 0.7, 0.2], 1.0),
                ("crow_down", [0.22, -0.16, 0.1], [0.7, -0.6, 0.0], 0.9),
            ],
        ),
        still("blight_trap", BILE, one("trap", [0.6, 0.4, 0.0])),
        still(
            "plague_garden",
            BILE,
            [
                ("briar_a", [-0.45, 0.0, 0.0], UP, 0.8),
                ("briar_b", [0.0, 0.0, 0.2], [0.0, 1.0, 0.0], 1.0),
                ("grin", [0.02, -1.50, 0.45], [0.0, 0.3, 0.0], 1.15),
                ("briar_a", [0.5, 0.0, 0.0], [0.0, 2.0, 0.0], 0.8),
            ],
        ),
        still(
            "crow_feast",
            BLOOD,
            [
                ("ribcage", [0.0, -0.16, 0.0], [0.3, 0.4, 0.0], 1.0),
                ("crow_up", [0.0, 0.42, 0.1], [0.4, 0.8, 0.0], 1.0),
                ("crow_down", [-0.42, 0.24, 0.0], [0.5, 1.7, 0.2], 0.9),
                ("crow_up", [0.44, 0.20, 0.0], [0.4, -1.1, -0.2], 0.9),
            ],
        ),
        // Boons for anybody.
        still("ironhide", DUST, one("RoundShield", [0.1, 0.45, 0.0])),
        still("keen_edge", DUST, one("Falchion", [0.0, 0.3, -0.75])),
        still(
            "executioner",
            BLOOD,
            [("block", [0.0, 0.0, 0.0], UP, 1.0), ("Headsman", [0.42, 0.20, 0.08], [0.0, 0.3, 0.72], 0.8)],
        ),
        still("bloodlust", BLOOD, one("heart", [0.0, 0.2, 0.0])),
        still(
            "brutality",
            BLOOD,
            [
                ("maul", [0.18, -0.45, 0.0], [0.0, 0.5, 0.55], 1.0),
                ("splint", [0.05, -0.38, 0.1], [0.0, 0.0, 0.5], 1.2),
            ],
        ),
        still(
            "clear_mind",
            FIRE,
            [
                ("grin", [0.0, -1.62, 0.0], [0.0, 0.35, 0.0], 1.0),
                ("candles_b", [-0.02, 0.105, -0.02], UP, 0.75),
            ],
        ),
        still("split_shot", DUST, bolts(3, 0.8)),
        still(
            "impaler",
            BLOOD,
            [("grin", [0.0, -1.60, 0.0], [0.0, 0.5, 0.0], 1.0), bolt(0.05, 0.02, 0.0, 1.15)],
        ),
        still("wide_arc", DUST, one("KingAxe", [0.0, 0.4, -0.6])),
        still(
            "pyre",
            FIRE,
            [
                ("grin", [0.0, -1.62, 0.05], [0.0, -0.4, 0.0], 1.0),
                ("fire", [0.0, -0.02, -0.04], UP, 0.42),
                ("fire", [0.07, -0.03, -0.02], [0.0, 1.0, -0.3], 0.30),
            ],
        ),
        still(
            "live_wire",
            STORM,
            [("hand", [0.0, -0.24, 0.0], [0.0, 0.3, 0.0], 1.5), ("coldfire", [0.03, 0.02, 0.08], UP, 0.42)],
        ),
        still(
            "cold_blood",
            COLD,
            [("heart", [0.0, 0.52, 0.12], [0.0, 0.2, 0.0], 1.6), ("rime_a", [0.0, 0.0, 0.0], UP, 0.8)],
        ),
        still(
            "cinder_heels",
            FIRE,
            [
                ("boot", [0.0, 0.0, 0.0], [0.15, 1.1, 0.0], 1.0),
                ("fire", [-0.12, -0.02, 0.05], [0.0, 0.0, 0.5], 0.34),
                ("fire", [0.0, -0.04, 0.08], [0.0, 1.0, 0.2], 0.24),
            ],
        ),
        still(
            "gravebloom",
            BILE,
            [("ribcage", [0.0, 0.16, 0.0], [0.2, 0.3, 0.0], 1.0), ("briar_b", [0.0, -0.22, 0.0], UP, 0.75)],
        ),
        still(
            "opportunist",
            BLOOD,
            [
                ("TombSword", [0.0, 0.0, 0.0], [0.0, 0.3, 2.5], 1.0),
                ("heart", [0.34, -0.50, 0.05], [0.0, 0.0, 0.4], 1.5),
            ],
        ),
        still(
            "reaper",
            BLOOD,
            [
                ("grin", [0.0, -1.60, 0.0], [0.0, 0.35, 0.0], 1.0),
                ("KingAxe", [0.42, -0.42, -0.10], [0.0, 0.4, 0.75], 0.55),
            ],
        ),
        still("fleet", DUST, one("boot", [0.2, 1.1, 0.15])),
        still(
            "lingering",
            BILE,
            [
                ("bottle", [0.0, 0.0, 0.0], [0.1, 0.3, -0.25], 1.0),
                ("grin", [-0.20, -1.555, 0.02], [0.0, 0.5, 0.0], 1.0),
            ],
        ),
        still(
            "counterstroke",
            DUST,
            [
                ("Falchion", [-0.22, -0.2, 0.05], [0.0, 0.3, -0.6], 1.0),
                ("TombSword", [0.25, -0.2, 0.0], [0.0, -0.3, 0.6], 0.72),
            ],
        ),
        still(
            "headsman",
            BLOOD,
            [
                ("Headsman", [0.32, -0.36, 0.0], [0.0, 0.4, 0.62], 0.8),
                ("heart", [-0.16, -0.05, 0.16], [0.0, 0.2, 0.2], 1.3),
            ],
        ),
        still(
            "deathknell",
            COLD,
            [("bell", [0.0, 0.30, 0.1], [0.12, 0.3, 0.22], 1.5), ("rime_a", [0.0, -0.05, 0.0], UP, 0.8)],
        ),
        still(
            "echoes",
            STORM,
            [
                ("screamer", [-0.12, -1.60, 0.10], [0.0, -0.3, 0.0], 1.0),
                ("screamer", [0.13, -1.55, -0.10], [0.0, 0.5, 0.0], 1.0),
            ],
        ),
        still("poisebreaker", DUST, one("maul", [0.0, 0.5, 0.6])),
        // The two that are not skills.
        still("dodge", DUST, one("boot", [0.35, 1.15, 0.3])),
        still("flask", BLOOD, one("bottle", [0.1, 0.3, 0.12])),
    ]
}

/// Things to wear and carry. Their names begin with `item/`.
fn goods() -> Vec<Still> {
    const UP: [f32; 3] = [0.0; 3];
    let both = |prop: &'static str| -> Vec<Part> {
        vec![
            (prop, [-0.12, 0.0, -0.10], [0.0, 0.35, 0.05], 1.0),
            (prop, [0.10, 0.0, 0.05], [0.0, 0.85, -0.06], 1.0),
        ]
    };
    vec![
        still("item/warhammer", DUST, one("Headsman", [0.25, 0.4, -0.75])),
        still("item/staff", FIRE, one("FuneralStaff", [0.15, 0.4, -0.62])),
        still("item/bow", DUST, one("Arbalest", [-0.95, 0.35, -0.55])),
        still("item/falchion", DUST, one("Falchion", [0.1, -0.35, -0.7])),
        still("item/helm", DUST, one("pot", [0.05, 0.45, 0.06])),
        still("item/hood", COLD, one("cowl", [0.05, 0.42, 0.0])),
        still("item/mail", DUST, one("mail", [0.0, 0.35, 0.0])),
        still("item/robe", DUST, one("robe", [0.0, 0.35, 0.0])),
        still("item/boots", DUST, both("shoe")),
        still("item/greaves", DUST, both("greave")),
        still("item/ring", DUST, one("knuckle", [0.1, 0.45, 0.10])),
        still("item/band", BLOOD, one("band", [0.45, 0.65, 0.12])),
        still("item/amulet", COLD, one("pendant", [0.0, 0.30, 0.0])),
        // The ones with names.
        still(
            "item/osrics_mistake",
            FIRE,
            [
                ("Falchion", [0.0; 3], [0.1, -0.35, -0.7], 1.0),
                ("fire", [0.05, -0.05, -0.12], [0.0, 0.0, -0.6], 0.55),
            ],
        ),
        still("item/the_choir", BILE, one("GallowsBow", [-0.95, 0.35, -0.55])),
        still(
            "item/winters_gavel",
            COLD,
            [
                ("maul", [0.0; 3], [0.1, 0.5, -0.6], 1.0),
                ("rime_a", [0.10, -0.30, -0.25], [0.0, 0.0, -0.3], 0.75),
            ],
        ),
        still(
            "item/conductors_rod",
            STORM,
            [
                ("FuneralStaff", [0.0; 3], [0.15, 0.4, -0.62], 1.0),
                ("coldfire", [0.25, 0.05, 0.15], [0.0, 0.0, 0.25], 0.85),
            ],
        ),
        still("item/drowned_crown", COLD, one("sunk_crown", [0.20, 0.3, 0.10])),
        still(
            "item/cinderwalkers",
            FIRE,
            both("shoe")
                .into_iter()
                .chain([
                    ("fire", [-0.10, 0.02, -0.16], UP, 0.42),
                    ("fire", [0.14, 0.0, -0.10], [0.0, 1.0, 0.0], 0.36),
                ])
                .collect::<Vec<_>>(),
        ),
        still(
            "item/gamblers_knuckle",
            BLOOD,
            [
                ("knuckle", [-0.05, 0.0, 0.0], [0.1, 0.45, 0.25], 1.0),
                ("band", [0.13, -0.05, -0.10], [0.4, -0.5, -0.4], 0.8),
            ],
        ),
        still(
            "item/earthshaker",
            DUST,
            [
                ("mail", [0.0, 0.10, 0.0], [0.0, 0.35, 0.0], 1.0),
                ("teeth_a", [-0.22, -0.42, 0.0], UP, 0.40),
                ("teeth_b", [0.24, -0.42, 0.05], UP, 0.42),
            ],
        ),
        still("item/plague_locket", BILE, one("locket", [0.0, 0.30, 0.0])),
    ]
}

/// Takes every photograph.
pub fn all() -> Vec<Picture> {
    let mut models = subjects();
    models.extend(arms::all());
    models.extend(rites::all());
    models.extend(things::all());
    models.extend(spoils::all());
    models.extend(keep::all());
    models.extend(crate::pomp::all());
    let mut wanted = stills();
    wanted.extend(goods());
    wanted.extend(works());
    models.retain(|m| {
        SCENERY.contains(&m.name.as_str())
            || matches!(m.name.as_str(), "plinth" | "floor_chequer")
            || wanted.iter().any(|s| s.parts.iter().any(|p| p.0 == m.name))
    });
    let props: HashMap<String, Shape> = crate::cast(models).into_iter().map(|(m, s)| (m.name, s)).collect();
    let mut all = map(&wanted, |s| compose(s, &props));
    all.extend(portraits());
    all.extend(vistas(&props));
    all
}

/// Everybody who can work for the Keeper, or against, from the chest up.
fn portraits() -> Vec<Picture> {
    let sitters = [
        ("Imp", "keep/imp", FIRE, "Unarmed_Idle", 0.56),
        ("Ghoul", "keep/ghoul", BLOOD, "Unarmed_Idle", 0.44),
        ("Soldier", "keep/skeleton", DUST, "Idle_Combat", 0.44),
        ("Hanged", "keep/archer", DUST, "Idle_Combat", 0.44),
        ("Bloater", "keep/bloater", BILE, "Unarmed_Idle", 0.52),
        ("Mourner", "keep/necromancer", COLD, "Idle", 0.46),
        ("TombKnight", "keep/knight", FIRE, "2H_Melee_Idle", 0.50),
        ("Warden", "keep/warden", COLD, "Idle", 0.46),
        ("Ashcaller", "keep/ashcaller", FIRE, "Idle", 0.46),
        ("Ashcaller", "keep/pilgrim", DUST, "Unarmed_Idle", 0.46),
        ("Gravestalker", "keep/gravestalker", BILE, "Idle", 0.46),
        ("King", "keep/lord", BLOOD, "2H_Melee_Idle", 0.50),
        // The Lords, land by land.
        ("Warden", "lord/0", DUST, "2H_Melee_Idle", 0.40),
        ("Mourner", "lord/1", STORM, "Spellcasting", 0.44),
        ("Ashcaller", "lord/2", FIRE, "Spellcasting", 0.42),
        ("Gravestalker", "lord/3", BILE, "Idle_Combat", 0.40),
        ("King", "lord/4", FIRE, "Spellcasting", 0.50),
        ("TombKnight", "lord/5", COLD, "Idle_Combat", 0.46),
    ];
    let mut models = crate::heroes::all();
    models.extend(crate::fiends::all());
    models.extend(keep::all());
    models.retain(|m| m.skinned && sitters.iter().any(|s| s.0 == m.name));
    let cast = crate::cast(models);
    map(&sitters, |(figure, name, haze, clip, share)| {
        let Some((_, shape)) = cast.iter().find(|(m, _)| m.name == *figure) else {
            panic!("{name} needs a {figure}")
        };
        let mut shape = shape.clone();
        look::pose(&mut shape, clip, 0.4);
        shape.transform(Mat4::from_rotation_y(0.45));
        let high = shape.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
        let span = high * share;
        develop(name, *haze, &shape, 0.10, Vec3::new(0.02, high - span * 0.46, 0.0), span)
    })
}

/// The Keeper's rooms, traps and spells. Rooms are seen from above, like the
/// real ones.
fn works() -> Vec<Still> {
    const UP: [f32; 3] = [0.0; 3];
    let turned = [0.0, 0.6, 0.0];
    vec![
        still(
            "keep/hoard",
            DUST,
            [("floor_vault", [0.0; 3], turned, 1.0), ("hoard_large", [0.0; 3], turned, 1.05)],
        ),
        still("keep/lair", DUST, [("floor_straw", [0.0; 3], turned, 1.0), ("nest", [0.0; 3], turned, 1.0)]),
        still(
            "keep/larder",
            BLOOD,
            [
                ("floor_planks", [0.0; 3], turned, 1.0),
                ("larder", [-0.35, 0.0, -0.35], turned, 1.25),
                ("rat", [0.35, 0.0, 0.35], [0.0, -0.5, 0.0], 1.7),
            ],
        ),
        still(
            "keep/training",
            FIRE,
            [("floor_sand", [0.0; 3], turned, 1.0), ("dummy", [0.0; 3], [0.0, 0.3, 0.0], 1.0)],
        ),
        still(
            "keep/library",
            COLD,
            [
                ("floor_chequer", [0.0; 3], turned, 1.0),
                ("bookcase", [-0.15, 0.0, -0.40], turned, 0.95),
                ("lectern", [0.45, 0.0, 0.45], [0.0, 0.4, 0.0], 0.75),
            ],
        ),
        still(
            "keep/graveyard",
            BILE,
            [("floor_grave", [0.0; 3], turned, 1.0), ("headstone", [-0.30, 0.0, -0.45], turned, 1.35)],
        ),
        still(
            "keep/torture",
            BLOOD,
            [("floor_drain", [0.0; 3], turned, 1.0), ("rack", [0.0; 3], turned, 1.0)],
        ),
        still(
            "keep/guard",
            FIRE,
            [("floor_guard", [0.0; 3], turned, 1.0), ("brazier", [0.0; 3], turned, 1.3)],
        ),
        still("keep/spikes", BLOOD, one("spikes", [0.35, 0.5, 0.0])),
        still("keep/vent", FIRE, [("vent", [0.0; 3], UP, 1.0), ("fire", [0.0, 0.15, 0.0], UP, 1.1)]),
        still("keep/boulder", DUST, one("boulder", [0.3, 0.5, 0.2])),
        still("keep/spell_imp", FIRE, one("Pickaxe", [0.1, 0.9, -0.7])),
        still("keep/spell_bolt", STORM, one("coldfire", [0.0, 0.0, 0.15])),
        still("keep/spell_mend", BLOOD, one("heart", [0.0, 0.3, 0.0])),
        still("keep/spell_frenzy", BLOOD, one("grin", [0.05, 0.5, 0.0])),
        still("keep/spell_rally", FIRE, one("war_banner", [0.0, 0.5, 0.0])),
        still(
            "keep/spell_cavein",
            DUST,
            [
                ("boulder", [-0.30, 0.35, 0.0], [0.4, 0.2, 0.3], 0.60),
                ("boulder", [0.38, -0.05, 0.15], [1.4, 1.2, 0.3], 0.45),
                ("boulder", [0.25, 0.72, -0.1], [2.4, 0.2, 1.3], 0.32),
            ],
        ),
        still("keep/spell_raise", COLD, one("hand_cast", [1.25, 0.0, 0.0])),
        still(
            "keep/spell_hellmouth",
            FIRE,
            [
                ("fire", [-0.30, 0.0, 0.0], UP, 0.8),
                ("fire", [0.0, 0.0, -0.1], [0.0, 1.0, 0.0], 1.25),
                ("fire", [0.32, 0.0, 0.1], [0.0, 2.0, 0.0], 0.75),
            ],
        ),
        still("keep/door", DUST, one("keep_door", [0.0, 0.45, 0.0])),
        still("craft/0", DUST, one("Pickaxe", [0.0, 1.0, 0.8])),
        still("craft/1", FIRE, one("great_gauntlet", [0.0, 0.9, 0.0])),
        still(
            "craft/2",
            BLOOD,
            [("larder", [0.0; 3], [0.0, 0.6, 0.0], 1.0), ("rat", [0.5, 0.0, 0.3], [0.0, 2.6, 0.0], 1.2)],
        ),
        still(
            "craft/3",
            BLOOD,
            [("spikes", [0.0; 3], [0.2, 0.2, 0.0], 1.0), ("boulder", [0.1, 0.9, -0.3], [0.4, 0.2, 0.3], 0.5)],
        ),
        still("craft/4", BLOOD, one("great_heart", [0.0, 0.2, 0.0])),
        still("craft/5", STORM, one("great_orrery", [0.0, 0.3, 0.0])),
        still("craft/6", DUST, one("great_idol", [0.0, 0.3, 0.0])),
        still("craft/7", COLD, one("great_maiden", [0.0, 0.35, 0.0])),
        still("keep/dig", DUST, one("gold_a", [0.0, 0.6, 0.0])),
        still("keep/sell", DUST, one("hoard_small", [0.0, 0.3, 0.0])),
    ]
}

/// One look at each land, for the map of the campaign.
fn vistas(props: &HashMap<String, Shape>) -> Vec<Picture> {
    const UP: [f32; 3] = [0.0; 3];
    let ground = |floor: &'static str, about: &[&'static str]| -> Vec<Part> {
        let mut all = Vec::new();
        for z in 0..3i32 {
            for x in -2..=2i32 {
                all.push((floor, [x as f32 * 2.0, 0.0, 2.0 - z as f32 * 2.0], UP, 1.0));
            }
        }
        for (i, x) in (-2..=2i32).enumerate() {
            all.push((about[i % about.len()], [x as f32 * 2.0, 0.0, -4.0], UP, 1.0));
        }
        for z in 0..2i32 {
            for s in [-1.0, 1.0] {
                all.push((
                    about[(z as usize + 1) % about.len()],
                    [s * 4.0, 0.0, -2.0 + z as f32 * 2.0],
                    UP,
                    1.0,
                ));
            }
        }
        all
    };
    let lands: [(&str, [f32; 3], Vec<Part>, Vec<Part>); 6] = [
        (
            "land/0",
            DUST,
            ground("dug_a", &["earth_a", "earth_b", "gold_a", "earth_c"]),
            vec![
                ("way_in", [0.0, 0.0, -2.2], UP, 1.3),
                ("war_banner", [-1.9, 0.0, -1.0], [0.0, 0.4, 0.0], 0.95),
                ("lord_standard", [1.9, 0.0, -1.0], [0.0, -0.4, 0.0], 0.9),
            ],
        ),
        (
            "land/1",
            STORM,
            ground("floor_grave", &["brick_a", "crag_a", "brick_b"]),
            vec![
                ("great_effigy", [0.0, 0.0, -1.0], UP, 1.7),
                ("headstone", [-2.3, 0.0, 0.3], [0.0, 0.5, 0.1], 1.5),
                ("headstone", [2.3, 0.0, 0.6], [0.0, -0.5, -0.12], 1.5),
            ],
        ),
        (
            "land/2",
            FIRE,
            ground("molten", &["crag_a", "crag_b"]),
            vec![
                ("maw", [0.0, 0.1, -0.6], UP, 1.7),
                ("hell_arm", [-2.0, 0.0, 0.4], [0.0, 0.7, 0.0], 1.6),
                ("hell_arm", [2.1, 0.0, -0.4], [0.0, -0.9, 0.0], 1.8),
            ],
        ),
        (
            "land/3",
            BILE,
            ground("dug_b", &["crag_b", "crag_a", "earth_b"]),
            vec![
                ("great_den", [0.0, 0.0, -1.0], UP, 1.6),
                ("great_gauntlet", [-2.4, 0.0, 0.2], [0.0, 0.5, 0.0], 1.0),
                ("great_cauldron", [2.3, 0.0, 0.3], UP, 0.95),
            ],
        ),
        (
            "land/4",
            FIRE,
            ground("floor_chequer", &["brick_c", "brick_a"]),
            vec![
                ("great_idol", [0.0, 0.0, -1.2], UP, 1.6),
                ("lord_standard", [-2.3, 0.0, -0.9], UP, 1.0),
                ("lord_standard", [2.3, 0.0, -0.9], UP, 1.0),
                ("great_drum", [-2.4, 0.0, 1.0], [0.0, 0.6, 0.0], 0.6),
            ],
        ),
        (
            "land/5",
            COLD,
            ground("claimed_a", &["crag_a", "crag_b"]),
            vec![("plinth", [0.0, 0.0, -0.8], UP, 0.85), ("great_heart", [0.0, 1.35, -0.8], UP, 0.9)],
        ),
    ];
    map(&lands, |(title, haze, floor, things)| {
        let mut scene = Shape::default();
        for (name, at, turn, size) in floor.iter().chain(things) {
            let Some(prop) = props.get(*name) else { panic!("a vista needs a {name}") };
            let mut prop = prop.clone();
            prop.transform(Mat4::from_scale_rotation_translation(
                Vec3::splat(*size),
                Quat::from_euler(EulerRot::ZXY, turn[2], turn[0], turn[1]),
                Vec3::from(*at),
            ));
            scene.append(&prop);
        }
        develop(title, *haze, &scene, 0.42, Vec3::new(0.0, 1.0, -0.5), 5.2)
    })
}

/// The props that only vistas ask for.
const SCENERY: [&str; 26] = [
    "dug_a",
    "dug_b",
    "earth_a",
    "earth_b",
    "earth_c",
    "gold_a",
    "way_in",
    "war_banner",
    "lord_standard",
    "floor_grave",
    "brick_a",
    "brick_b",
    "brick_c",
    "crag_a",
    "crag_b",
    "great_effigy",
    "headstone",
    "molten",
    "maw",
    "hell_arm",
    "great_den",
    "great_gauntlet",
    "great_cauldron",
    "great_idol",
    "great_drum",
    "claimed_a",
];

fn compose(s: &Still, props: &HashMap<String, Shape>) -> Picture {
    let mut scene = Shape::default();
    for (name, at, turn, size) in &s.parts {
        let Some(prop) = props.get(*name) else { panic!("{} needs a {name}", s.name) };
        let mut prop = prop.clone();
        prop.transform(Mat4::from_scale_rotation_translation(
            Vec3::splat(*size),
            Quat::from_euler(EulerRot::ZXY, turn[2], turn[0], turn[1]),
            Vec3::from(*at),
        ));
        scene.append(&prop);
    }
    let pitch = if s.parts.iter().any(|p| p.0.starts_with("floor_")) { 0.62 } else { 0.22 };
    let tilt = Mat4::from_rotation_x(pitch);
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for p in &scene.positions {
        let p = tilt.transform_point3(Vec3::from(*p));
        lo = lo.min(p);
        hi = hi.max(p);
    }
    // Fill the frame, and let long things run out of it a little.
    let wide = hi - lo;
    let span = wide.x.max(wide.y).min(wide.x.min(wide.y) * 1.9) * 1.10;
    let centre = tilt.inverse().transform_point3((lo + hi) * 0.5);
    develop(s.name, s.haze, &scene, pitch, centre, span)
}

/// Photographs a scene, and puts smoke behind it.
fn develop(name: &str, haze: [f32; 3], scene: &Shape, pitch: f32, centre: Vec3, span: f32) -> Picture {
    // Faces and places that are shown large are taken large.
    let side = if name.starts_with("land/") || name.starts_with("lord/") { SIZE * 3 } else { SIZE };
    let n = side * FINE;
    let (rgb, solid) = look::photograph(scene, 0.0, pitch, n, centre, span);
    let mut out = Vec::with_capacity(side * side * 3);
    for y in 0..side {
        for x in 0..side {
            let (mut c, mut a) = (Vec3::ZERO, 0.0);
            for k in 0..FINE * FINE {
                let i = (y * FINE + k / FINE) * n + x * FINE + k % FINE;
                if solid[i] {
                    c += rgb[i];
                    a += 1.0;
                }
            }
            let share = (FINE * FINE) as f32;
            (c, a) = (c / share, a / share);
            // Smoke behind, brightest behind the middle, black at the corners.
            let q = Vec3::new(x as f32, y as f32, 0.0) / side as f32 * 2.0 - Vec3::new(1.0, 1.0, 0.0);
            let smoke = rough(q * 1.6 + name.len() as f32, 21) * 0.5 + 0.5;
            let fade = (1.15 - q.length() * 0.85).clamp(0.0, 1.0);
            let back = Vec3::from(haze) * (0.015 + 0.22 * smoke * smoke * fade * fade);
            let scratch = 1.0 - 0.25 * (noise(q * Vec3::new(3.0, 40.0, 1.0), 5) - 0.35).max(0.0);
            let lit = (c + back * (1.0 - a)) * scratch * (0.35 + 0.65 * fade.sqrt());
            let lit = (lit / (lit + 0.62) * 1.30).powf(1.0 / 2.2);
            out.extend(lit.to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
    Picture { name: name.to_owned(), size: side as u16, rgb: out }
}
