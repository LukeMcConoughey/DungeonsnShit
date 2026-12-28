//! Sculpts every hero, monster and prop out of primitives.
//!
//! A rig is a handful of parts around joints. Each part has up to three
//! meshes: painted, metal, and glowing. To give a new monster a look, add a
//! [`Figure`] to the content and a function here.

use crate::{art::Sculpt, palette};
use bevy::prelude::*;
use das_rules::{content::Figure, effects::DamageKind};
use std::f32::consts::{FRAC_PI_2, PI};

/// Joint order. `HEAD` and arms hang from the torso, everything else from the root.
pub const TORSO: usize = 0;
pub const HEAD: usize = 1;
pub const ARM_R: usize = 2;
pub const ARM_L: usize = 3;
pub const LEG_R: usize = 4;
pub const LEG_L: usize = 5;
pub const JOINTS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Melee,
    Bow,
    Caster,
    /// Hunched, claws first.
    Beast,
    Bulk,
}

#[derive(Default)]
pub struct Part {
    pub at: Vec3,
    pub painted: Sculpt,
    pub metal: Sculpt,
    pub glow: Sculpt,
}

pub struct Sketch {
    pub parts: [Part; JOINTS],
    pub style: Style,
    pub height: f32,
    /// How far the torso leans forward at rest.
    pub stoop: f32,
}

fn ball(r: f32) -> Mesh {
    Sphere::new(r).mesh().uv(12, 8)
}
fn bone(r: f32, length: f32) -> Mesh {
    Capsule3d::new(r, length).mesh().longitudes(8).latitudes(6).build()
}
fn slab(x: f32, y: f32, z: f32) -> Mesh {
    Cuboid::new(x, y, z).into()
}
fn tube(r: f32, h: f32) -> Mesh {
    Cylinder::new(r, h).mesh().resolution(10).build()
}
fn taper(top: f32, bottom: f32, h: f32) -> Mesh {
    ConicalFrustum { radius_top: top, radius_bottom: bottom, height: h }.mesh().resolution(10).build()
}
fn spike(r: f32, h: f32) -> Mesh {
    Cone { radius: r, height: h }.mesh().resolution(7).build()
}
fn hoop(inner: f32, outer: f32) -> Mesh {
    Torus::new(inner, outer).mesh().major_resolution(18).minor_resolution(6).build()
}

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}
trait Turn {
    fn rx(self, a: f32) -> Self;
    fn ry(self, a: f32) -> Self;
    fn rz(self, a: f32) -> Self;
    fn sized(self, x: f32, y: f32, z: f32) -> Self;
}
impl Turn for Transform {
    fn rx(mut self, a: f32) -> Self {
        self.rotate_local_x(a);
        self
    }
    fn ry(mut self, a: f32) -> Self {
        self.rotate_local_y(a);
        self
    }
    fn rz(mut self, a: f32) -> Self {
        self.rotate_local_z(a);
        self
    }
    fn sized(self, x: f32, y: f32, z: f32) -> Self {
        self.with_scale(Vec3::new(x, y, z))
    }
}

fn shade(c: Color, k: f32) -> Color {
    let l = c.to_linear();
    Color::linear_rgb(l.red * k, l.green * k, l.blue * k)
}
fn light(r: f32, g: f32, b: f32) -> Color {
    Color::linear_rgb(r, g, b)
}

const LEATHER: Color = Color::srgb(0.27, 0.18, 0.12);
const DARK: Color = Color::srgb(0.12, 0.11, 0.13);
const WOOD: Color = Color::srgb(0.36, 0.24, 0.14);
const STEEL: Color = Color::srgb(0.62, 0.66, 0.74);
const RUST: Color = Color::srgb(0.46, 0.33, 0.25);
const GOLD: Color = Color::srgb(0.95, 0.72, 0.30);
const SKIN: Color = Color::srgb(0.80, 0.60, 0.48);

impl Sketch {
    fn new(style: Style) -> Self {
        let part = |x, y, z| Part { at: Vec3::new(x, y, z), ..default() };
        Self {
            parts: [
                part(0.0, 0.86, 0.0),
                part(0.0, 0.64, 0.02),
                part(-0.31, 0.50, 0.0),
                part(0.31, 0.50, 0.0),
                part(-0.13, 0.86, 0.0),
                part(0.13, 0.86, 0.0),
            ],
            style,
            height: 1.8,
            stoop: 0.0,
        }
    }

    fn paint(&mut self, joint: usize, shape: Mesh, t: Transform, c: Color) -> &mut Self {
        let p = &mut self.parts[joint].painted;
        *p = std::mem::take(p).add(shape, t, c);
        self
    }

    fn metal(&mut self, joint: usize, shape: Mesh, t: Transform, c: Color) -> &mut Self {
        let p = &mut self.parts[joint].metal;
        *p = std::mem::take(p).add(shape, t, c);
        self
    }

    fn glow(&mut self, joint: usize, shape: Mesh, t: Transform, c: Color) -> &mut Self {
        let p = &mut self.parts[joint].glow;
        *p = std::mem::take(p).add(shape, t, c);
        self
    }

    fn eyes(&mut self, c: Color, spread: f32, y: f32, z: f32, r: f32) {
        for s in [-1.0, 1.0] {
            self.glow(HEAD, ball(r), at(s * spread, y, z), c);
        }
    }

    fn legs(&mut self, thigh: Color, boot: Color, r: f32) {
        for j in [LEG_R, LEG_L] {
            self.paint(j, bone(r, 0.32), at(0.0, -0.22, 0.0), thigh)
                .paint(j, bone(r * 0.92, 0.26), at(0.0, -0.58, -0.01), boot)
                .paint(j, slab(r * 2.0, 0.1, 0.3), at(0.0, -0.80, 0.06), shade(boot, 0.7));
        }
    }

    fn arms(&mut self, sleeve: Color, hand: Color, r: f32) {
        for j in [ARM_R, ARM_L] {
            self.paint(j, bone(r, 0.2), at(0.0, -0.13, 0.0), sleeve)
                .paint(j, bone(r * 0.85, 0.2), at(0.0, -0.38, 0.02), shade(sleeve, 0.8))
                .paint(j, ball(r * 1.05), at(0.0, -0.54, 0.03), hand);
        }
    }

    /// A tattered bell of cloth, darker towards the hem.
    fn skirt(&mut self, top: f32, bottom: f32, y: f32, length: f32, c: Color) {
        self.paint(TORSO, taper(top, (top + bottom) * 0.5, length * 0.5), at(0.0, y - length * 0.25, 0.0), c)
            .paint(
                TORSO,
                taper((top + bottom) * 0.5, bottom, length * 0.5),
                at(0.0, y - length * 0.75, 0.0),
                shade(c, 0.6),
            );
        for i in 0..9 {
            let a = i as f32 / 9.0 * PI * 2.0;
            let t = at(a.sin() * bottom * 0.9, y - length - 0.05, a.cos() * bottom * 0.9).rx(PI);
            self.paint(TORSO, spike(0.1, 0.18), t, shade(c, 0.45));
        }
    }

    fn cloak(&mut self, c: Color, length: f32) {
        self.paint(
            TORSO,
            taper(0.24, 0.40, length),
            at(0.0, 0.56 - length * 0.5, -0.17).rx(0.12).sized(1.0, 1.0, 0.42),
            c,
        )
        .paint(TORSO, taper(0.16, 0.30, 0.2), at(0.0, 0.56, -0.05), shade(c, 1.2));
    }

    /// Held so that it faces along the arm, ready when the arm comes up.
    fn bow(&mut self, joint: usize, c: Color, size: f32) {
        let hand = Vec3::new(0.0, -0.56, 0.03);
        for s in [-1.0f32, 1.0] {
            let limb = |x: f32, y: f32, slope: f32| {
                Transform::from_translation(hand + Vec3::new(s * x, y, 0.0) * size)
                    .rz(-s * (FRAC_PI_2 - slope))
            };
            self.paint(joint, bone(0.028, 0.34 * size), limb(0.19, 0.03, 0.2), c).paint(
                joint,
                bone(0.02, 0.34 * size),
                limb(0.51, 0.17, 0.62),
                shade(c, 1.3),
            );
        }
        let string = Transform::from_translation(hand + Vec3::Y * 0.28 * size).rz(FRAC_PI_2);
        self.paint(joint, tube(0.007, 1.3 * size), string, Color::srgb(0.85, 0.82, 0.7));
    }

    fn quiver(&mut self) {
        let t = at(0.12, 0.32, -0.22).rz(0.5);
        self.paint(TORSO, tube(0.085, 0.5), t, LEATHER);
        for i in 0..4 {
            let x = -0.04 + i as f32 * 0.026;
            self.paint(
                TORSO,
                slab(0.03, 0.14, 0.03),
                t * at(x, 0.30, (i % 2) as f32 * 0.05 - 0.02),
                Color::srgb(0.75, 0.70, 0.6),
            );
        }
    }

    fn ribs(&mut self, c: Color) {
        self.paint(TORSO, bone(0.05, 0.5), at(0.0, 0.22, -0.06), c)
            .paint(TORSO, slab(0.3, 0.13, 0.18), at(0.0, 0.0, 0.0), shade(c, 0.85))
            .paint(TORSO, bone(0.045, 0.5), at(0.0, 0.52, 0.0).rz(FRAC_PI_2), c);
        for i in 0..4 {
            let y = 0.18 + i as f32 * 0.085;
            let w = 0.21 - (1.5 - i as f32).abs() * 0.018;
            self.paint(TORSO, hoop(w - 0.03, w), at(0.0, y, 0.0).sized(1.0, 1.3, 0.72), c);
        }
        self.paint(TORSO, ball(0.13), at(0.0, 0.3, 0.0), Color::srgb(0.06, 0.05, 0.05));
    }

    fn skull(&mut self, c: Color) {
        self.paint(HEAD, ball(0.16), at(0.0, 0.17, 0.0).sized(0.92, 1.0, 1.08), c)
            .paint(HEAD, slab(0.15, 0.1, 0.13), at(0.0, 0.05, 0.07), shade(c, 0.9))
            .paint(HEAD, slab(0.12, 0.025, 0.02), at(0.0, 0.045, 0.14), DARK);
        for s in [-1.0, 1.0] {
            self.paint(HEAD, ball(0.047), at(s * 0.062, 0.17, 0.135), Color::srgb(0.03, 0.02, 0.02));
        }
    }

    fn bony_limbs(&mut self, c: Color) {
        for j in [ARM_R, ARM_L] {
            self.paint(j, ball(0.065), at(0.0, 0.0, 0.0), c)
                .paint(j, bone(0.035, 0.2), at(0.0, -0.14, 0.0), c)
                .paint(j, ball(0.045), at(0.0, -0.27, 0.0), c)
                .paint(j, bone(0.03, 0.2), at(0.0, -0.4, 0.02), c)
                .paint(j, ball(0.055), at(0.0, -0.54, 0.03), shade(c, 0.9));
        }
        for j in [LEG_R, LEG_L] {
            self.paint(j, bone(0.045, 0.3), at(0.0, -0.2, 0.0), c)
                .paint(j, ball(0.055), at(0.0, -0.42, 0.01), c)
                .paint(j, bone(0.036, 0.3), at(0.0, -0.61, 0.0), c)
                .paint(j, slab(0.09, 0.06, 0.24), at(0.0, -0.82, 0.05), shade(c, 0.85));
        }
    }
}

pub fn hero(class: u8, tint: [f32; 3]) -> Sketch {
    let color = Color::srgb(tint[0], tint[1], tint[2]);
    match class {
        0 => warden(color),
        1 => ashcaller(color),
        _ => gravestalker(color),
    }
}

fn warden(color: Color) -> Sketch {
    let mut s = Sketch::new(Style::Melee);
    let cloth = Color::srgb(0.12, 0.20, 0.48);
    s.legs(DARK, STEEL, 0.095);
    s.arms(DARK, LEATHER, 0.085);
    s.paint(TORSO, taper(0.3, 0.21, 0.5), at(0.0, 0.27, 0.0).sized(1.0, 1.0, 0.72), DARK)
        .metal(TORSO, taper(0.33, 0.25, 0.36), at(0.0, 0.36, 0.015).sized(1.0, 1.0, 0.76), STEEL)
        .metal(TORSO, slab(0.05, 0.34, 0.04), at(0.0, 0.37, 0.24), GOLD)
        .paint(TORSO, tube(0.24, 0.09), at(0.0, 0.06, 0.0).sized(1.0, 1.0, 0.78), LEATHER)
        .metal(TORSO, slab(0.1, 0.09, 0.04), at(0.0, 0.06, 0.19), GOLD);
    // Tabard front and a heavy cape behind.
    s.paint(TORSO, slab(0.2, 0.46, 0.03), at(0.0, -0.18, 0.19).rx(-0.1), cloth);
    s.cloak(Color::srgb(0.10, 0.17, 0.42), 1.0);
    for j in [ARM_R, ARM_L] {
        let out = if j == ARM_R { -1.0 } else { 1.0 };
        s.metal(j, ball(0.16), at(out * 0.05, 0.02, 0.0).sized(1.05, 0.85, 1.0), STEEL)
            .metal(j, hoop(0.12, 0.17), at(out * 0.05, -0.03, 0.0), GOLD)
            .metal(j, taper(0.09, 0.075, 0.2), at(0.0, -0.38, 0.02), STEEL);
    }
    for j in [LEG_R, LEG_L] {
        s.metal(j, taper(0.1, 0.085, 0.3), at(0.0, -0.58, 0.01), STEEL).metal(
            j,
            ball(0.1),
            at(0.0, -0.4, 0.04),
            STEEL,
        );
    }
    s.metal(HEAD, taper(0.15, 0.17, 0.26), at(0.0, 0.14, 0.0), STEEL)
        .metal(HEAD, ball(0.15), at(0.0, 0.26, 0.0).sized(1.0, 0.75, 1.0), STEEL)
        .paint(HEAD, slab(0.24, 0.035, 0.05), at(0.0, 0.17, 0.145), Color::BLACK)
        .metal(HEAD, slab(0.035, 0.3, 0.05), at(0.0, 0.18, 0.155), GOLD);
    // A plume, so the hero stands out from above.
    for i in 0..5 {
        let k = i as f32;
        s.paint(
            HEAD,
            ball(0.075),
            at(0.0, 0.39 - k * k * 0.012, 0.06 - k * 0.075).sized(0.6, 1.15, 1.0),
            shade(color, 0.9 - k * 0.1),
        );
    }
    // Warhammer.
    let shaft = at(0.0, -0.54, 0.34).rx(FRAC_PI_2);
    s.paint(ARM_R, tube(0.028, 1.15), shaft, WOOD)
        .metal(ARM_R, slab(0.17, 0.19, 0.36), at(0.0, -0.54, 0.84).ry(FRAC_PI_2), STEEL)
        .metal(ARM_R, slab(0.19, 0.21, 0.05), at(-0.19, -0.54, 0.84).ry(FRAC_PI_2), GOLD)
        .metal(ARM_R, slab(0.19, 0.21, 0.05), at(0.19, -0.54, 0.84).ry(FRAC_PI_2), GOLD);
    // Tower shield, carried on the forearm.
    s.metal(ARM_L, slab(0.07, 0.72, 0.5), at(0.12, -0.36, 0.1), shade(STEEL, 0.7))
        .paint(ARM_L, slab(0.03, 0.62, 0.4), at(0.16, -0.36, 0.1), cloth)
        .metal(ARM_L, ball(0.1), at(0.17, -0.36, 0.1).sized(0.6, 1.0, 1.0), GOLD);
    s
}

fn ashcaller(color: Color) -> Sketch {
    let mut s = Sketch::new(Style::Caster);
    let robe = Color::srgb(0.32, 0.09, 0.07);
    s.legs(DARK, LEATHER, 0.07);
    s.arms(robe, SKIN, 0.07);
    s.paint(TORSO, taper(0.24, 0.17, 0.5), at(0.0, 0.28, 0.0).sized(1.0, 1.0, 0.75), robe)
        .paint(TORSO, tube(0.2, 0.08), at(0.0, 0.05, 0.0).sized(1.0, 1.0, 0.8), LEATHER)
        .paint(TORSO, taper(0.15, 0.29, 0.16), at(0.0, 0.52, 0.0), shade(robe, 0.7));
    s.skirt(0.19, 0.42, 0.06, 0.72, robe);
    // Glowing seams: the coat is never quite out.
    for i in 0..5 {
        let y = 0.44 - i as f32 * 0.12;
        s.glow(TORSO, slab(0.02, 0.07, 0.02), at(0.0, y, 0.19 + i as f32 * 0.02), light(5.0, 1.3, 0.15));
    }
    for j in [ARM_R, ARM_L] {
        s.paint(j, taper(0.07, 0.15, 0.24), at(0.0, -0.4, 0.02), shade(robe, 1.25));
    }
    // Hood.
    s.paint(HEAD, ball(0.19), at(0.0, 0.17, -0.02).sized(1.0, 1.08, 1.05), shade(robe, 1.1))
        .paint(HEAD, spike(0.13, 0.3), at(0.0, 0.3, -0.17).rx(-1.0), shade(robe, 0.9))
        .paint(HEAD, ball(0.135), at(0.0, 0.14, 0.09), Color::srgb(0.05, 0.03, 0.03));
    s.eyes(light(9.0, 3.0, 0.4), 0.05, 0.16, 0.21, 0.022);
    // Staff with a caged ember. It points along +Z, upright once the arm is raised.
    let y = -0.54;
    s.paint(ARM_R, bone(0.026, 1.5), at(0.0, y, 0.3).rx(FRAC_PI_2), WOOD);
    for i in 0..4 {
        let a = i as f32 / 4.0 * PI * 2.0;
        s.metal(ARM_R, bone(0.014, 0.2), at(a.cos() * 0.08, y + a.sin() * 0.08, 1.14).rx(FRAC_PI_2), GOLD);
    }
    s.glow(ARM_R, ball(0.075), at(0.0, y, 1.15), light(9.0, 2.6, 0.35));
    s.metal(TORSO, hoop(0.07, 0.1), at(-0.14, -0.05, 0.16).rx(FRAC_PI_2), GOLD);
    s.paint(TORSO, slab(0.13, 0.17, 0.06), at(0.17, -0.06, 0.15), shade(color, 0.3));
    s
}

fn gravestalker(color: Color) -> Sketch {
    let mut s = Sketch::new(Style::Bow);
    let cloth = shade(color, 0.28);
    s.legs(shade(LEATHER, 0.7), LEATHER, 0.075);
    s.arms(shade(cloth, 0.8), LEATHER, 0.066);
    s.paint(TORSO, taper(0.24, 0.17, 0.5), at(0.0, 0.27, 0.0).sized(1.0, 1.0, 0.72), LEATHER)
        .paint(TORSO, slab(0.07, 0.6, 0.03), at(0.0, 0.29, 0.17).rz(0.7), shade(LEATHER, 0.5))
        .paint(TORSO, tube(0.19, 0.07), at(0.0, 0.05, 0.0).sized(1.0, 1.0, 0.8), DARK)
        .metal(TORSO, slab(0.07, 0.07, 0.03), at(0.0, 0.05, 0.16), STEEL);
    s.cloak(cloth, 0.95);
    s.quiver();
    s.paint(HEAD, ball(0.18), at(0.0, 0.16, -0.02).sized(1.0, 1.05, 1.05), shade(cloth, 1.3))
        .paint(HEAD, spike(0.12, 0.28), at(0.0, 0.26, -0.17).rx(-1.2), shade(cloth, 1.1))
        .paint(HEAD, ball(0.13), at(0.0, 0.13, 0.08), Color::srgb(0.04, 0.05, 0.04))
        .paint(HEAD, slab(0.18, 0.08, 0.05), at(0.0, 0.08, 0.18), shade(LEATHER, 0.6));
    s.eyes(light(0.8, 5.0, 1.6), 0.05, 0.155, 0.205, 0.02);
    s.bow(ARM_L, WOOD, 1.0);
    for z in [-0.1, 0.1] {
        s.metal(LEG_R, slab(0.02, 0.22, 0.035), at(-0.09, -0.2, z), STEEL);
    }
    s
}

pub fn monster(figure: Figure, tint: [f32; 3]) -> Sketch {
    let c = Color::srgb(tint[0], tint[1], tint[2]);
    match figure {
        Figure::Skeleton => skeleton(c),
        Figure::Archer => archer(c),
        Figure::Ghoul => ghoul(c),
        Figure::Necromancer => necromancer(c),
        Figure::Bloater => bloater(c),
        Figure::Knight => knight(c),
        Figure::King => king(c),
    }
}

fn skeleton(c: Color) -> Sketch {
    let mut s = Sketch::new(Style::Melee);
    s.stoop = 0.12;
    s.ribs(c);
    s.skull(c);
    s.bony_limbs(c);
    s.eyes(light(0.3, 2.6, 4.2), 0.062, 0.17, 0.165, 0.024);
    s.metal(HEAD, ball(0.175), at(0.0, 0.22, -0.01).sized(1.0, 0.75, 1.05), RUST)
        .metal(HEAD, hoop(0.15, 0.2), at(0.0, 0.2, 0.0), shade(RUST, 0.7))
        .metal(ARM_L, ball(0.17), at(0.02, 0.0, 0.0).sized(0.9, 0.7, 1.0), RUST);
    s.paint(
        TORSO,
        taper(0.16, 0.24, 0.34),
        at(0.0, -0.17, 0.0).sized(1.0, 1.0, 0.7),
        Color::srgb(0.16, 0.19, 0.20),
    );
    // Notched sword and a rotten round shield.
    s.metal(ARM_R, slab(0.02, 0.085, 0.8), at(0.0, -0.54, 0.5), shade(STEEL, 0.6)).metal(
        ARM_R,
        slab(0.24, 0.05, 0.05),
        at(0.0, -0.54, 0.1),
        RUST,
    );
    s.paint(ARM_L, tube(0.27, 0.05), at(0.08, -0.4, 0.05).rz(FRAC_PI_2), WOOD).metal(
        ARM_L,
        ball(0.08),
        at(0.11, -0.4, 0.05),
        RUST,
    );
    s
}

fn archer(c: Color) -> Sketch {
    let mut s = Sketch::new(Style::Bow);
    s.stoop = 0.08;
    s.ribs(c);
    s.skull(c);
    s.bony_limbs(c);
    s.eyes(light(4.5, 2.2, 0.3), 0.062, 0.17, 0.165, 0.022);
    let rag = Color::srgb(0.30, 0.20, 0.13);
    s.paint(HEAD, ball(0.19), at(0.0, 0.2, -0.04).sized(1.0, 0.95, 0.95), rag)
        .paint(HEAD, spike(0.1, 0.24), at(0.0, 0.25, -0.2).rx(-1.4), rag)
        .paint(TORSO, taper(0.16, 0.28, 0.4), at(0.0, -0.2, 0.0).sized(1.0, 1.0, 0.7), shade(rag, 0.8));
    s.quiver();
    s.bow(ARM_L, Color::srgb(0.55, 0.50, 0.40), 1.1);
    s
}

fn ghoul(c: Color) -> Sketch {
    let mut s = Sketch::new(Style::Beast);
    s.stoop = 0.85;
    s.height = 1.4;
    s.parts[TORSO].at.y = 0.74;
    s.parts[LEG_R].at.y = 0.76;
    s.parts[LEG_L].at.y = 0.76;
    let pale = shade(c, 1.3);
    s.paint(TORSO, bone(0.17, 0.3), at(0.0, 0.24, 0.0), c)
        .paint(TORSO, ball(0.21), at(0.0, 0.42, -0.02).sized(1.2, 0.95, 0.9), pale)
        .paint(TORSO, slab(0.26, 0.2, 0.2), at(0.0, 0.0, 0.0), Color::srgb(0.18, 0.13, 0.10));
    for i in 0..5 {
        s.paint(TORSO, spike(0.045, 0.15), at(0.0, 0.08 + i as f32 * 0.1, -0.2).rx(-1.3), shade(c, 0.5));
    }
    s.parts[HEAD].at = Vec3::new(0.0, 0.62, 0.05);
    s.paint(HEAD, ball(0.16), at(0.0, 0.05, 0.05).sized(0.9, 0.9, 1.15), pale)
        .paint(HEAD, slab(0.17, 0.05, 0.15), at(0.0, -0.06, 0.13).rx(0.35), shade(c, 0.7))
        .paint(HEAD, slab(0.13, 0.06, 0.06), at(0.0, -0.02, 0.19), Color::srgb(0.25, 0.02, 0.02));
    for x in [-1.0, 1.0] {
        s.paint(HEAD, spike(0.045, 0.2), at(x * 0.15, 0.12, -0.02).rz(x * -1.1), c);
        for t in 0..2 {
            s.paint(
                HEAD,
                spike(0.014, 0.06),
                at(x * (0.02 + t as f32 * 0.03), -0.02, 0.22).rx(PI),
                Color::srgb(0.9, 0.85, 0.7),
            );
        }
    }
    s.eyes(light(6.0, 0.5, 0.2), 0.062, 0.08, 0.2, 0.024);
    for j in [ARM_R, ARM_L] {
        s.paint(j, bone(0.06, 0.28), at(0.0, -0.17, 0.0), c)
            .paint(j, bone(0.05, 0.32), at(0.0, -0.5, 0.04), pale)
            .paint(j, ball(0.075), at(0.0, -0.7, 0.05), pale);
        for i in 0..3 {
            s.paint(
                j,
                spike(0.02, 0.2),
                at((i as f32 - 1.0) * 0.05, -0.83, 0.09).rx(PI - 0.3),
                Color::srgb(0.75, 0.7, 0.55),
            );
        }
    }
    for j in [LEG_R, LEG_L] {
        s.paint(j, bone(0.075, 0.24), at(0.0, -0.17, 0.05).rx(-0.5), c)
            .paint(j, bone(0.05, 0.28), at(0.0, -0.48, 0.02).rx(0.4), pale)
            .paint(j, slab(0.11, 0.05, 0.26), at(0.0, -0.72, 0.05), shade(c, 0.6));
    }
    s
}

fn necromancer(c: Color) -> Sketch {
    let mut s = Sketch::new(Style::Caster);
    s.stoop = 0.15;
    s.height = 2.0;
    let robe = shade(c, 0.35);
    s.arms(robe, Color::srgb(0.55, 0.62, 0.62), 0.06);
    s.paint(TORSO, taper(0.23, 0.17, 0.55), at(0.0, 0.28, 0.0).sized(1.0, 1.0, 0.75), robe);
    s.skirt(0.19, 0.46, 0.06, 0.78, robe);
    // A stole with drowned-gold trim.
    for x in [-0.09, 0.09] {
        s.paint(TORSO, slab(0.07, 0.78, 0.02), at(x, 0.04, 0.24).rx(-0.12), Color::srgb(0.55, 0.52, 0.42));
    }
    for j in [ARM_R, ARM_L] {
        s.paint(j, taper(0.06, 0.17, 0.3), at(0.0, -0.38, 0.0), shade(robe, 1.4));
    }
    s.skull(Color::srgb(0.72, 0.76, 0.72));
    s.eyes(light(0.3, 2.4, 6.0), 0.062, 0.17, 0.165, 0.028);
    // Mitre.
    s.paint(HEAD, taper(0.05, 0.17, 0.4), at(0.0, 0.46, -0.02).sized(1.0, 1.0, 0.55), shade(c, 0.6))
        .metal(HEAD, hoop(0.14, 0.18), at(0.0, 0.27, -0.01), GOLD)
        .glow(HEAD, ball(0.03), at(0.0, 0.42, 0.075), light(0.4, 2.4, 6.0));
    let y = -0.54;
    s.paint(ARM_R, bone(0.024, 1.6), at(0.0, y, 0.3).rx(FRAC_PI_2), DARK)
        .paint(ARM_R, hoop(0.13, 0.18), at(0.0, y, 1.26), Color::srgb(0.7, 0.68, 0.56))
        .glow(ARM_R, ball(0.095), at(0.0, y, 1.26), light(0.5, 3.0, 8.0));
    s
}

fn bloater(c: Color) -> Sketch {
    let mut s = Sketch::new(Style::Bulk);
    s.height = 1.9;
    s.legs(shade(c, 0.6), shade(c, 0.5), 0.13);
    s.parts[LEG_R].at.x = -0.2;
    s.parts[LEG_L].at.x = 0.2;
    s.parts[ARM_R].at = Vec3::new(-0.46, 0.55, 0.05);
    s.parts[ARM_L].at = Vec3::new(0.46, 0.55, 0.05);
    s.arms(c, shade(c, 0.8), 0.1);
    s.paint(TORSO, ball(0.5), at(0.0, 0.18, 0.08).sized(1.05, 1.0, 1.0), c)
        .paint(TORSO, ball(0.36), at(0.0, 0.52, 0.0), shade(c, 1.15))
        .paint(TORSO, tube(0.44, 0.1), at(0.0, -0.16, 0.05), Color::srgb(0.2, 0.15, 0.1));
    // Boils that say plainly: do not pop this next to you.
    for i in 0..13 {
        let a = i as f32 * 2.4;
        let y = -0.75 + (i as f32 / 12.0) * 1.5;
        let r = (1.0 - y * y).max(0.05).sqrt();
        let d = Vec3::new(a.sin() * r, y, a.cos() * r);
        let p = Vec3::new(0.0, 0.18, 0.08) + d * 0.47;
        let size = 0.05 + (i % 3) as f32 * 0.025;
        s.glow(TORSO, ball(size), Transform::from_translation(p), light(0.7, 1.7, 0.1));
        s.paint(TORSO, ball(size * 1.25), Transform::from_translation(p - d * 0.03), shade(c, 0.5));
    }
    s.parts[HEAD].at = Vec3::new(0.0, 0.8, 0.1);
    s.paint(HEAD, ball(0.17), at(0.0, 0.05, 0.05), shade(c, 1.2)).paint(
        HEAD,
        slab(0.18, 0.09, 0.06),
        at(0.0, -0.02, 0.18),
        Color::srgb(0.12, 0.03, 0.02),
    );
    s.eyes(light(2.5, 4.0, 0.3), 0.06, 0.09, 0.2, 0.022);
    s
}

fn knight(c: Color) -> Sketch {
    let mut s = Sketch::new(Style::Melee);
    s.height = 1.95;
    let plate = shade(c, 1.1);
    s.legs(DARK, DARK, 0.11);
    s.arms(DARK, plate, 0.095);
    s.parts[ARM_R].at.x = -0.38;
    s.parts[ARM_L].at.x = 0.38;
    s.metal(TORSO, taper(0.38, 0.26, 0.5), at(0.0, 0.32, 0.0).sized(1.0, 1.0, 0.75), plate)
        .metal(TORSO, taper(0.22, 0.34, 0.28), at(0.0, -0.03, 0.0).sized(1.0, 1.0, 0.8), shade(plate, 0.7))
        .glow(TORSO, slab(0.03, 0.22, 0.02), at(0.0, 0.36, 0.285), light(0.3, 1.8, 4.5));
    s.cloak(Color::srgb(0.10, 0.13, 0.19), 1.15);
    for j in [ARM_R, ARM_L] {
        let out = if j == ARM_R { -1.0 } else { 1.0 };
        s.metal(j, ball(0.21), at(out * 0.05, 0.04, 0.0).sized(1.0, 0.85, 1.0), plate)
            .metal(j, spike(0.06, 0.26), at(out * 0.12, 0.2, 0.0).rz(-out * 0.5), shade(plate, 0.7))
            .metal(j, taper(0.12, 0.085, 0.24), at(0.0, -0.38, 0.02), plate);
    }
    for j in [LEG_R, LEG_L] {
        s.metal(j, taper(0.13, 0.1, 0.34), at(0.0, -0.58, 0.01), plate).metal(
            j,
            ball(0.12),
            at(0.0, -0.38, 0.04),
            plate,
        );
    }
    s.metal(HEAD, taper(0.13, 0.19, 0.34), at(0.0, 0.17, 0.0), plate).paint(
        HEAD,
        slab(0.25, 0.05, 0.06),
        at(0.0, 0.18, 0.135),
        Color::BLACK,
    );
    for x in [-1.0, 1.0] {
        s.metal(HEAD, spike(0.05, 0.38), at(x * 0.2, 0.36, 0.0).rz(-x * 0.7), shade(plate, 0.6));
    }
    s.eyes(light(0.3, 2.4, 6.0), 0.055, 0.18, 0.165, 0.026);
    s.metal(ARM_R, slab(0.03, 0.2, 1.25), at(0.0, -0.54, 0.86), shade(STEEL, 0.75))
        .metal(ARM_R, slab(0.4, 0.07, 0.07), at(0.0, -0.54, 0.2), GOLD)
        .paint(ARM_R, tube(0.035, 0.4), at(0.0, -0.54, 0.0).rx(FRAC_PI_2), LEATHER)
        .glow(ARM_R, slab(0.034, 0.035, 0.9), at(0.0, -0.54, 0.8), light(0.2, 1.1, 2.6));
    s
}

fn king(c: Color) -> Sketch {
    let mut s = Sketch::new(Style::Melee);
    s.stoop = 0.12;
    s.height = 2.1;
    s.ribs(c);
    s.skull(c);
    s.bony_limbs(c);
    s.eyes(light(1.0, 5.0, 9.0), 0.062, 0.17, 0.165, 0.034);
    // A drowned heart still burning behind the ribs.
    s.glow(TORSO, ball(0.1), at(0.0, 0.32, 0.03), light(0.4, 2.6, 6.0));
    let velvet = Color::srgb(0.25, 0.04, 0.09);
    s.cloak(velvet, 1.25);
    s.paint(TORSO, taper(0.18, 0.36, 0.66), at(0.0, -0.3, 0.0).sized(1.0, 1.0, 0.75), shade(velvet, 0.6))
        .metal(TORSO, hoop(0.15, 0.21), at(0.0, 0.0, 0.0).sized(1.0, 1.2, 0.8), GOLD)
        .paint(
            TORSO,
            hoop(0.17, 0.33),
            at(0.0, 0.55, -0.02).sized(1.0, 1.1, 0.8),
            Color::srgb(0.75, 0.72, 0.66),
        );
    s.metal(HEAD, tube(0.17, 0.08), at(0.0, 0.3, 0.0), GOLD);
    for i in 0..8 {
        let a = i as f32 / 8.0 * PI * 2.0;
        let tall = if i % 2 == 0 { 0.3 } else { 0.18 };
        s.metal(HEAD, spike(0.042, tall), at(a.sin() * 0.155, 0.32 + tall * 0.5, a.cos() * 0.155), GOLD);
        if i % 2 == 0 {
            s.glow(HEAD, ball(0.022), at(a.sin() * 0.18, 0.31, a.cos() * 0.18), light(4.0, 0.3, 0.3));
        }
    }
    for j in [ARM_R, ARM_L] {
        let out = if j == ARM_R { -1.0 } else { 1.0 };
        s.metal(j, ball(0.17), at(out * 0.04, 0.02, 0.0).sized(1.0, 0.8, 1.0), shade(GOLD, 0.7));
        for i in 0..3 {
            s.paint(
                j,
                spike(0.03, 0.24),
                at(out * (0.04 + i as f32 * 0.05), 0.16, 0.0).rz(-out * (0.2 + i as f32 * 0.4)),
                c,
            );
        }
    }
    // Scythe.
    s.paint(ARM_R, bone(0.026, 1.7), at(0.0, -0.54, 0.35).rx(FRAC_PI_2), DARK);
    for i in 0..6 {
        let k = i as f32 / 5.0;
        let t = at(0.12 + k * 0.62, -0.54, 1.2 - k * k * 0.5).ry(0.25 + k * 0.75);
        s.metal(ARM_R, slab(0.22, 0.03, 0.19 - k * 0.14), t, STEEL).glow(
            ARM_R,
            slab(0.21, 0.034, 0.02),
            t * at(0.0, 0.0, -0.1 + k * 0.07),
            light(0.3, 1.8, 4.0),
        );
    }
    s
}

/// Something that does not walk.
#[derive(Default)]
pub struct Prop {
    pub painted: Sculpt,
    pub metal: Sculpt,
    pub glow: Sculpt,
}

impl Prop {
    fn paint(mut self, shape: Mesh, t: Transform, c: Color) -> Self {
        self.painted = self.painted.add(shape, t, c);
        self
    }
    fn metal(mut self, shape: Mesh, t: Transform, c: Color) -> Self {
        self.metal = self.metal.add(shape, t, c);
        self
    }
    fn glow(mut self, shape: Mesh, t: Transform, c: Color) -> Self {
        self.glow = self.glow.add(shape, t, c);
        self
    }
}

pub fn barrel(kind: DamageKind) -> Prop {
    if kind == DamageKind::Venom {
        let clay = Color::srgb(0.34, 0.38, 0.28);
        return Prop::default()
            .paint(taper(0.34, 0.2, 0.4), at(0.0, 0.2, 0.0), clay)
            .paint(taper(0.2, 0.34, 0.26), at(0.0, 0.53, 0.0), shade(clay, 1.15))
            .paint(hoop(0.15, 0.24), at(0.0, 0.68, 0.0), shade(clay, 0.7))
            .glow(tube(0.16, 0.02), at(0.0, 0.68, 0.0), light(0.8, 3.2, 0.2))
            .glow(hoop(0.325, 0.35), at(0.0, 0.4, 0.0), light(0.25, 0.9, 0.06));
    }
    let mut p = Prop::default()
        .paint(taper(0.34, 0.29, 0.42), at(0.0, 0.21, 0.0), WOOD)
        .paint(taper(0.29, 0.34, 0.42), at(0.0, 0.63, 0.0), shade(WOOD, 1.15))
        .paint(tube(0.27, 0.02), at(0.0, 0.85, 0.0), Color::srgb(0.02, 0.015, 0.01))
        // A smear of red paint: this one burns.
        .glow(slab(0.2, 0.16, 0.02), at(0.0, 0.42, 0.335), light(1.6, 0.22, 0.03));
    for y in [0.12, 0.42, 0.72] {
        p = p.metal(hoop(0.3, 0.355), at(0.0, y, 0.0), RUST);
    }
    p
}

pub fn trap() -> Prop {
    let mut p = Prop::default().metal(slab(1.5, 0.05, 1.5), at(0.0, 0.025, 0.0), shade(RUST, 0.6)).metal(
        slab(1.2, 0.05, 1.2),
        at(0.0, 0.05, 0.0),
        RUST,
    );
    for x in -1..=1 {
        for z in -1..=1 {
            let (x, z) = (x as f32 * 0.36, z as f32 * 0.36);
            p = p.paint(tube(0.07, 0.02), at(x, 0.075, z), Color::BLACK).metal(
                spike(0.045, 0.12),
                at(x, 0.1, z),
                STEEL,
            );
        }
    }
    p
}

pub fn spikes() -> Prop {
    let mut p = Prop::default();
    for x in -1..=1 {
        for z in -1..=1 {
            p = p.metal(spike(0.07, 1.1), at(x as f32 * 0.36, 0.5, z as f32 * 0.36), STEEL);
        }
    }
    p
}

pub fn chest() -> Prop {
    let mut p = Prop::default()
        .paint(slab(0.95, 0.42, 0.6), at(0.0, 0.21, 0.0), WOOD)
        .paint(tube(0.3, 0.95), at(0.0, 0.43, 0.0).rz(FRAC_PI_2), shade(WOOD, 1.2))
        .metal(slab(0.16, 0.2, 0.06), at(0.0, 0.42, 0.31), GOLD)
        .glow(slab(0.93, 0.025, 0.62), at(0.0, 0.43, 0.0), light(4.5, 2.6, 0.5));
    for x in [-0.4, 0.0, 0.4] {
        p = p.metal(tube(0.31, 0.07), at(x, 0.43, 0.0).rz(FRAC_PI_2), GOLD).metal(
            slab(0.07, 0.42, 0.63),
            at(x, 0.21, 0.0),
            GOLD,
        );
    }
    p
}

pub fn altar() -> Prop {
    let stone = Color::srgb(0.24, 0.22, 0.25);
    let mut p = Prop::default()
        .paint(slab(1.5, 0.16, 0.95), at(0.0, 0.08, 0.0), shade(stone, 0.8))
        .paint(slab(1.0, 0.6, 0.55), at(0.0, 0.45, 0.0), stone)
        .paint(slab(1.35, 0.14, 0.8), at(0.0, 0.8, 0.0), shade(stone, 1.3))
        .glow(tube(0.26, 0.02), at(0.0, 0.875, 0.0), light(4.0, 0.12, 0.1))
        .metal(hoop(0.26, 0.34), at(0.0, 0.88, 0.0), GOLD);
    for x in [-0.35, 0.35] {
        p = p.glow(slab(0.03, 0.4, 0.02), at(x * 0.6, 0.45, 0.28), light(2.6, 0.08, 0.05));
    }
    for (x, z) in [(-0.58, 0.28), (0.58, 0.28), (-0.58, -0.28), (0.58, -0.28)] {
        p = p.paint(tube(0.05, 0.16), at(x, 0.95, z), Color::srgb(0.85, 0.8, 0.68)).glow(
            ball(0.035),
            at(x, 1.07, z).sized(1.0, 1.7, 1.0),
            light(9.0, 4.0, 0.9),
        );
    }
    p
}

pub fn stairs() -> Prop {
    let stone = Color::srgb(0.30, 0.30, 0.35);
    let mut p = Prop::default().glow(slab(1.5, 0.02, 1.7), at(0.0, 0.03, 0.1), light(0.12, 0.5, 0.8));
    for i in 0..5 {
        let k = i as f32;
        p = p.paint(
            slab(1.5, 0.05, 0.3),
            at(0.0, 0.05 + 0.02 * (4.0 - k), 0.75 - k * 0.33),
            shade(stone, 1.2 - k * 0.22),
        );
    }
    for x in [-0.95, 0.95] {
        p = p
            .paint(slab(0.34, 2.1, 0.34), at(x, 1.05, -0.8), stone)
            .paint(slab(0.46, 0.2, 0.46), at(x, 0.1, -0.8), shade(stone, 0.7))
            .paint(slab(0.46, 0.18, 0.46), at(x, 2.1, -0.8), shade(stone, 1.2))
            .glow(slab(0.05, 1.2, 0.02), at(x, 1.1, -0.62), light(0.4, 2.2, 3.6));
    }
    for i in 0..7 {
        let a = PI * (i as f32 + 0.5) / 7.0;
        p = p.paint(
            slab(0.4, 0.32, 0.36),
            at(a.cos() * 0.95, 2.2 + a.sin() * 0.75, -0.8).rz(a - FRAC_PI_2),
            shade(stone, 0.9 + (i % 2) as f32 * 0.2),
        );
    }
    p.glow(ball(0.1), at(0.0, 2.95, -0.6), light(0.8, 4.5, 7.0))
}

pub fn inscription() -> Prop {
    let stone = Color::srgb(0.32, 0.31, 0.34);
    let mut p = Prop::default()
        .paint(slab(0.8, 0.14, 0.4), at(0.0, 0.07, 0.0), shade(stone, 0.7))
        .paint(slab(0.66, 0.95, 0.16), at(0.0, 0.55, 0.0).rx(-0.12), stone)
        .paint(tube(0.33, 0.16), at(0.0, 1.02, -0.055).rx(FRAC_PI_2 - 0.12), stone);
    for i in 0..5 {
        let w = [0.4, 0.46, 0.32, 0.44, 0.24][i];
        let y = 0.98 - i as f32 * 0.14;
        p = p.glow(
            slab(w, 0.035, 0.02),
            at(0.0, y, 0.085 - (y - 0.55) * 0.12).rx(-0.12),
            light(1.1, 1.6, 2.3),
        );
    }
    p
}

pub fn corpse(tint: [f32; 3]) -> Prop {
    let c = shade(Color::srgb(tint[0], tint[1], tint[2]), 0.55);
    let mut p = Prop::default().paint(ball(0.15), at(0.3, 0.12, 0.1), c).paint(
        ball(0.18),
        at(-0.05, 0.08, 0.0).sized(1.4, 0.6, 1.0),
        shade(c, 0.7),
    );
    for i in 0..7 {
        let a = i as f32 * 2.1;
        let r = 0.18 + (i % 3) as f32 * 0.13;
        p = p.paint(
            bone(0.032, 0.32),
            at(a.sin() * r, 0.05 + (i % 2) as f32 * 0.05, a.cos() * r).ry(a * 1.7).rz(FRAC_PI_2),
            c,
        );
    }
    p
}

pub fn loot(tint: Color) -> Prop {
    let l = tint.to_linear() * 1.6;
    Prop::default()
        .paint(slab(0.3, 0.24, 0.3), at(0.0, 0.0, 0.0).ry(0.6), LEATHER)
        .metal(slab(0.32, 0.06, 0.32), at(0.0, 0.0, 0.0).ry(0.6), GOLD)
        .glow(ball(0.1), at(0.0, 0.17, 0.0).sized(1.0, 1.4, 1.0), Color::LinearRgba(l))
}

pub fn embers() -> Prop {
    let mut p = Prop::default();
    for i in 0..5 {
        let a = i as f32 * 1.26;
        p = p.glow(
            ball(0.055),
            at(a.sin() * 0.14, (i % 2) as f32 * 0.09, a.cos() * 0.14),
            light(4.0, 1.9, 0.4),
        );
    }
    p
}

pub fn health_orb() -> Prop {
    Prop::default().glow(ball(0.16), Transform::default(), light(4.0, 0.15, 0.18))
}

pub fn projectile(id: &str, kind: DamageKind, radius: f32) -> Prop {
    let c = palette::damage(kind);
    if kind == DamageKind::Physical {
        if id.contains("bone") {
            return Prop::default()
                .glow(bone(radius * 0.35, 0.5), at(0.0, 0.0, 0.0).rx(FRAC_PI_2), light(1.7, 1.45, 1.0))
                .glow(ball(radius * 0.5), at(0.0, 0.0, 0.25), light(2.2, 1.7, 1.1));
        }
        return Prop::default()
            .paint(tube(0.02, 0.7), at(0.0, 0.0, 0.0).rx(FRAC_PI_2), WOOD)
            .glow(spike(0.05, 0.16), at(0.0, 0.0, 0.42).rx(FRAC_PI_2), light(2.0, 2.4, 2.0))
            .paint(slab(0.12, 0.01, 0.16), at(0.0, 0.0, -0.3), Color::srgb(0.7, 0.8, 0.6));
    }
    Prop::default().glow(ball(radius * 0.8), Transform::default(), Color::LinearRgba(c * 5.0))
}
