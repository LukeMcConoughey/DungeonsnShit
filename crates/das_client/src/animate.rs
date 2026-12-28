//! Turns what an actor is doing into a pose, sixty times a second.
//!
//! Attacks are driven by the simulation's own progress value, so the axe lands
//! on the exact frame the damage does. Everything else free-runs.

use crate::{library::Library, markers::Cue, outfits::Manner};
use bevy::prelude::*;
use das_art::pose::Pose as Bones;
use das_rules::effects::Status;
use das_sim::{EntityKind, Pose};
use std::f32::consts::{PI, TAU};

/// Joints that no clip moves: cloth, jaws, and whatever makes the dead restless.
#[derive(Debug, Clone, Default)]
pub struct Loose {
    cloak: [usize; 3],
    skirt_f: usize,
    skirt_b: usize,
    jaw: usize,
    hood: usize,
    head: usize,
    spine: usize,
    chest: usize,
    /// Hip and knee of each leg.
    legs: [(usize, usize); 2],
    arms: [usize; 2],
}

impl Loose {
    fn new(library: &Library) -> Self {
        let find = |n: &str| library.pack.joint(n).unwrap_or_default();
        Self {
            cloak: ["cloak.a", "cloak.b", "cloak.c"].map(find),
            skirt_f: find("skirt.f"),
            skirt_b: find("skirt.b"),
            jaw: find("jaw"),
            hood: find("hood"),
            head: find("head"),
            spine: find("spine"),
            chest: find("chest"),
            legs: [(find("upperleg.l"), find("lowerleg.l")), (find("upperleg.r"), find("lowerleg.r"))],
            arms: [find("lowerarm.l"), find("lowerarm.r")],
        }
    }
}

/// Something that swings after whatever it hangs from.
#[derive(Debug, Clone, Copy, Default)]
struct Swing {
    at: f32,
    speed: f32,
}

impl Swing {
    fn chase(&mut self, goal: f32, stiff: f32, dt: f32) -> f32 {
        // Short steps, or a slow frame would tear it off.
        for _ in 0..3 {
            let dt = dt / 3.0;
            self.speed += ((goal - self.at) * stiff - self.speed * stiff.sqrt() * 0.9) * dt;
            self.at += self.speed * dt;
        }
        self.at
    }
}

/// The clips of one outfit, looked up once.
#[derive(Debug, Clone)]
pub struct Moves {
    pub idle: usize,
    pub walk: usize,
    pub run: usize,
    pub back: usize,
    pub strafe_l: usize,
    pub strafe_r: usize,
    pub asleep: usize,
    pub death: usize,
    pub channel: usize,
    pub charge: usize,
    pub dodge: usize,
    pub hurt: usize,
    pub down: usize,
    pub stride: f32,
    pub stoop: f32,
    pub unrest: f32,
    pub loose: Loose,
    /// Clip, and the second it lands on. Two takes of each.
    pub attacks: Vec<[(usize, f32); 2]>,
    pub finish: Option<(usize, f32)>,
    /// Joints that keep running while the rest of the body attacks.
    pub legs: Vec<bool>,
    /// Joints that lead a flinch.
    pub trunk: Vec<bool>,
}

impl Moves {
    pub fn new(library: &mut Library, m: &Manner) -> Self {
        let attacks = m
            .attacks
            .iter()
            .map(|a| {
                let first = (library.clip(a.clip), a.lands);
                let second = a.alternate.map_or(first, |(clip, lands)| (library.clip(clip), lands));
                [first, second]
            })
            .collect();
        let joints = &library.pack.joints;
        let any = |names: &'static [&'static str]| -> Vec<bool> {
            joints.iter().map(|j| names.iter().any(|n| j.name.starts_with(n))).collect()
        };
        Self {
            legs: any(&["root", "hips", "upperleg", "lowerleg", "foot", "toes"]),
            trunk: any(&["spine", "chest", "head"]),
            idle: library.clip(m.idle),
            walk: library.clip(m.walk),
            run: library.clip(m.run),
            back: library.clip("Walking_Backwards"),
            strafe_l: library.clip("Running_Strafe_Left"),
            strafe_r: library.clip("Running_Strafe_Right"),
            asleep: library.clip(m.asleep),
            death: library.clip(m.death),
            channel: library.clip(m.channel),
            charge: library.clip(m.charge),
            dodge: library.clip("Dodge_Forward"),
            hurt: library.clip("Hit_A"),
            down: library.clip("Death_A_Pose"),
            stride: m.stride,
            stoop: m.stoop,
            unrest: m.unrest,
            loose: Loose::new(library),
            attacks,
            finish: m.finish.map(|a| (library.clip(a.clip), a.lands)),
        }
    }
}

/// Everything animation remembers about one actor between frames.
#[derive(Debug, Clone)]
pub struct Motion {
    shown: Bones,
    want: Bones,
    spare: Bones,
    pub last: Vec2,
    /// Smoothed velocity in metres per second.
    velocity: Vec2,
    pub yaw: f32,
    /// Position in the walk cycle, in clip seconds.
    cycle: f32,
    clock: f32,
    /// 1 when struck, falling to 0.
    pub flinch: f32,
    /// Seconds of hit-stop left. The whole figure hangs on the moment.
    pub hold: f32,
    lean: Vec2,
    swing: u32,
    attacking: bool,
    waking: f32,
    /// How badly it is reeling, 0 to 1.
    reel: f32,
    /// How visible the weapon trail is, 0 to 1.
    pub edge: f32,
    /// Added on top of the pose, joint by joint.
    extra: Vec<Quat>,
    cloak: [Swing; 3],
    roll: Swing,
    skirts: [Swing; 2],
    gape: Swing,
}

impl Motion {
    pub fn new(rest: &Bones, at: Vec2, yaw: f32, seed: u32) -> Self {
        Self {
            shown: rest.clone(),
            want: rest.clone(),
            spare: rest.clone(),
            last: at,
            velocity: Vec2::ZERO,
            yaw,
            cycle: seed as f32 * 0.37,
            clock: seed as f32 * 0.61,
            flinch: 0.0,
            hold: 0.0,
            lean: Vec2::ZERO,
            swing: seed,
            attacking: false,
            waking: 0.0,
            reel: 0.0,
            edge: 0.0,
            extra: vec![Quat::IDENTITY; rest.turns.len()],
            cloak: [Swing::default(); 3],
            roll: Swing::default(),
            skirts: [Swing::default(); 2],
            gape: Swing::default(),
        }
    }

    pub fn struck(&mut self, heavy: bool) {
        self.flinch = 1.0;
        self.hold = self.hold.max(if heavy { 0.11 } else { 0.045 });
    }
}

pub fn yaw_of(dir: Vec2) -> f32 {
    dir.x.atan2(dir.y)
}

/// Heroes' poses count combos in steps of this.
const HERO_SLOTS: usize = das_rules::content::SLOTS;

/// Moves the clip through its wind-up: draw back early, hang there where the
/// player can read it, then let go.
fn wind(t: f32, lands: f32, slow: bool) -> f32 {
    if !slow {
        return lands * t;
    }
    let apex = lands * 0.62;
    let drawn = 0.55;
    if t < drawn {
        let e = t / drawn;
        apex * (1.0 - (1.0 - e) * (1.0 - e))
    } else {
        let e = (t - drawn) / (1.0 - drawn);
        apex + (lands - apex) * e * e * e
    }
}

/// Works out this frame's pose and returns the root transform for it.
pub fn animate(
    m: &mut Motion,
    moves: &Moves,
    library: &Library,
    cue: &Cue,
    slow_windup: bool,
    size: f32,
    dt: f32,
) -> Transform {
    let snap = &cue.snap;
    let clips = &library.pack.clips;
    let moved = cue.pos - m.last;
    m.last = cue.pos;
    m.flinch = (m.flinch - dt * 5.0).max(0.0);
    m.hold = (m.hold - dt).max(0.0);
    let frozen = snap.has(Status::Frozen);
    // Time inside the figure stops for hit-stop and ice, but its place does not.
    let flow = if m.hold > 0.0 || frozen { 0.0 } else { dt };

    let velocity = if moved.length() > 2.0 { Vec2::ZERO } else { moved / dt.max(1e-4) };
    m.velocity = m.velocity.lerp(velocity, 1.0 - (-16.0 * dt).exp());
    let speed = m.velocity.length();
    m.clock += flow;
    if snap.pose != Pose::Asleep {
        m.waking = (m.waking - dt * 1.4).max(0.0);
    }

    // Legs: walk or run by speed, and know when they are going backwards.
    let heading = if speed > 0.3 { m.velocity / speed } else { cue.dir };
    let ahead = heading.dot(cue.dir);
    let side = heading.perp_dot(cue.dir);
    let pace = speed / (moves.stride * size);
    m.cycle += flow * pace.clamp(0.0, 2.2);
    let going = (speed / 1.1).clamp(0.0, 1.0);
    clips[moves.idle].sample(m.clock, true, &mut m.want);
    if going > 0.02 {
        let (clip, rate) = if ahead < -0.45 {
            (moves.back, 1.7)
        } else if side.abs() > 0.75 {
            (if side > 0.0 { moves.strafe_l } else { moves.strafe_r }, 1.0)
        } else if pace < 0.55 {
            (moves.walk, 2.0)
        } else {
            (moves.run, 1.0)
        };
        clips[clip].sample(m.cycle * rate, true, &mut m.spare);
        m.want.blend(&m.spare, |_| going);
    }

    let t = f32::from(snap.progress) / 255.0;
    let mut rate = 15.0;
    let mut pitch = 0.0;
    let mut edge = 0.0;
    let mut attacking = false;
    // An attack takes the whole body when standing and leaves the legs when not.
    let legs = |i: usize| if moves.legs[i] { 1.0 - going } else { 1.0 };
    let slots = if matches!(snap.kind, EntityKind::Hero { .. }) { HERO_SLOTS } else { usize::MAX };
    match snap.pose {
        Pose::Winding(which) | Pose::Recovering(which)
            if usize::from(which) % slots < moves.attacks.len() =>
        {
            attacking = true;
            if !m.attacking {
                m.swing = m.swing.wrapping_add(1);
            }
            let takes = moves.attacks[usize::from(which) % slots];
            // A hero's pose says which blow of the combo this is.
            let (clip, lands) = match usize::from(which) / slots {
                0 if slots == HERO_SLOTS => takes[0],
                0 => takes[(m.swing % 2) as usize],
                1 => takes[1],
                _ => moves.finish.unwrap_or(takes[0]),
            };
            let clip = &clips[clip];
            let at = if matches!(snap.pose, Pose::Winding(_)) {
                rate = 30.0;
                edge = ((t - 0.75) * 4.0).clamp(0.0, 1.0);
                wind(t, lands, slow_windup)
            } else {
                rate = 38.0;
                edge = (1.0 - t * 2.2).clamp(0.0, 1.0);
                let follow = (clip.seconds - lands).min(0.6);
                lands + follow * (1.0 - (1.0 - t) * (1.0 - t))
            };
            clip.sample(at, false, &mut m.spare);
            m.want.blend(&m.spare, legs);
        }
        Pose::Winding(_) | Pose::Recovering(_) | Pose::Raising => {
            clips[moves.channel].sample(m.clock, true, &mut m.spare);
            m.want.blend(&m.spare, legs);
        }
        Pose::Charging => {
            rate = 28.0;
            clips[moves.charge].sample(m.clock, true, &mut m.spare);
            m.want.blend(&m.spare, |_| 1.0);
            pitch = 0.3;
            edge = 1.0;
        }
        Pose::Dodging => {
            rate = 34.0;
            let clip = &clips[moves.dodge];
            clip.sample(t * clip.seconds, false, &mut m.want);
            pitch = 0.42 * (t * PI).sin();
        }
        Pose::Asleep => {
            m.waking = 1.0;
            clips[moves.asleep].sample(m.clock, true, &mut m.want);
        }
        Pose::Downed => {
            rate = 9.0;
            clips[moves.down].sample(0.0, false, &mut m.want);
        }
        _ => {}
    }
    m.attacking = attacking;
    let reeling = (snap.has(Status::Staggered) || snap.has(Status::Stunned)) && snap.pose != Pose::Asleep;
    m.reel += (f32::from(u8::from(reeling)) - m.reel) * (1.0 - (-14.0 * dt).exp());
    if m.reel > 0.01 {
        // Doubled over, swaying, not sure where the floor is.
        let sway = (m.clock * 3.1).sin();
        clips[moves.hurt].sample(0.26 + 0.06 * sway, false, &mut m.spare);
        let weight = m.reel;
        m.want.blend(&m.spare, |_| weight * 0.9);
        pitch += m.reel * (0.3 + 0.08 * sway);
    }
    if m.flinch > 0.0 {
        clips[moves.hurt].sample((1.0 - m.flinch) * 0.45 + 0.05, false, &mut m.spare);
        let weight = m.flinch * if attacking { 0.35 } else { 0.8 };
        m.want.blend(&m.spare, |i| if moves.trunk[i] { weight } else { weight * 0.35 });
    }
    if flow > 0.0 {
        rate *= 1.0 - m.waking * 0.72;
        let k = 1.0 - (-rate * dt).exp();
        let want = std::mem::take(&mut m.want);
        m.shown.blend(&want, |_| k);
        m.want = want;
    }
    m.edge = if m.hold > 0.0 { m.edge } else { edge };

    let goal = yaw_of(cue.dir);
    let turn = (goal - m.yaw + PI).rem_euclid(TAU) - PI;
    if !frozen {
        m.yaw += turn * (1.0 - (-19.0 * dt).exp());
    }
    // Weight: figures lean into acceleration and bank through turns.
    let push = (velocity - m.velocity).clamp_length_max(7.0) * 0.022 + m.velocity * 0.012;
    m.lean = m.lean.lerp(push, 1.0 - (-9.0 * dt).exp());
    let tilt = Vec3::new(m.lean.y, 0.0, -m.lean.x);
    let mut root = Transform::from_xyz(cue.pos.x, 0.0, cue.pos.y).with_scale(Vec3::splat(size));
    root.rotation =
        Quat::from_scaled_axis(tilt) * Quat::from_rotation_y(m.yaw) * Quat::from_rotation_x(pitch);
    dangle(m, moves, cue, turn, attacking, if frozen { 0.0 } else { dt });
    if m.hold > 0.0 && m.flinch > 0.0 {
        // The struck shiver in place while time stands still.
        let shiver = (m.hold * 210.0).sin() * 0.045;
        root.translation += root.rotation * Vec3::X * shiver;
    }
    root
}

/// Repeatable noise from a whole number, -1 to 1.
fn chance(n: f32) -> f32 {
    ((n * 127.1).sin() * 43_758.547).fract()
}

/// Everything the clips know nothing about.
fn dangle(m: &mut Motion, moves: &Moves, cue: &Cue, turn: f32, attacking: bool, dt: f32) {
    if dt == 0.0 {
        return;
    }
    let l = &moves.loose;
    let awake = cue.snap.pose != Pose::Asleep;
    let forward = m.velocity.dot(cue.dir);
    let speed = m.velocity.length();
    // Cloth streams out behind, each fold later than the one above.
    let mut goal = (forward * 0.115 + speed * 0.02 + m.flinch * 0.25).clamp(-0.05, 0.85);
    for i in 0..3 {
        let flutter = (m.clock * 7.3 - i as f32 * 1.5).sin() * (0.015 + speed * 0.014);
        goal = m.cloak[i].chase(goal + flutter, 70.0 - i as f32 * 16.0, dt);
    }
    let roll = m.roll.chase((-turn * 0.5).clamp(-0.5, 0.5), 45.0, dt);
    let share = [0.42, 0.36, 0.40];
    for i in 0..3 {
        m.extra[l.cloak[i]] =
            Quat::from_rotation_z(roll * share[i]) * Quat::from_rotation_x(m.cloak[i].at * share[i]);
    }
    // Skirts ride on whichever knee is out in front, and whichever is behind.
    let swing = l.legs.map(|(hip, knee)| {
        let d = m.shown.turns[hip] * m.shown.slides[knee];
        d.z.atan2(-d.y)
    });
    let front = m.skirts[0].chase(swing[0].max(swing[1]).clamp(0.0, 1.5), 160.0, dt);
    let back = m.skirts[1].chase(swing[0].min(swing[1]).clamp(-1.5, 0.0) - forward.max(0.0) * 0.03, 90.0, dt);
    m.extra[l.skirt_f] = Quat::from_rotation_x(-front * 0.78);
    m.extra[l.skirt_b] = Quat::from_rotation_x(-back * 0.78);
    m.extra[l.hood] = Quat::from_rotation_x((m.cloak[0].at * 0.25).clamp(-0.1, 0.2));

    // The dead do not keep still, and do not move like anyone who ever was.
    let restless = if awake { moves.unrest } else { 0.0 };
    let beat = m.clock * 1.45;
    let jerk = |salt: f32| {
        let n = chance(beat.floor() + salt);
        if n.abs() > 0.62 { n * (-(beat.fract() * 7.0)).exp() } else { 0.0 }
    };
    let drift = |rate: f32, salt: f32| {
        (m.clock * rate + salt).sin() * 0.6 + (m.clock * rate * 2.3 + salt).sin() * 0.4
    };
    let stoop = if awake { moves.stoop } else { 0.0 };
    m.extra[l.spine] =
        Quat::from_rotation_x(stoop * 0.6) * Quat::from_rotation_z(drift(0.7, 2.0) * 0.05 * restless);
    m.extra[l.chest] =
        Quat::from_rotation_x(stoop * 0.5) * Quat::from_rotation_y(jerk(3.0) * 0.30 * restless);
    m.extra[l.head] = Quat::from_rotation_x(-stoop * 0.95 + drift(0.9, 0.0) * 0.07 * restless)
        * Quat::from_rotation_z((drift(0.6, 1.0) * 0.12 + jerk(7.0) * 0.65) * restless);
    for (i, arm) in l.arms.into_iter().enumerate() {
        m.extra[arm] = Quat::from_rotation_y(jerk(11.0 + i as f32) * 0.35 * restless);
    }
    let gape = if attacking {
        0.62
    } else if awake {
        0.10 + 0.08 * drift(1.1, 4.0) + m.flinch * 0.4 + jerk(17.0).abs() * 0.4
    } else {
        0.30
    };
    m.extra[l.jaw] = Quat::from_rotation_x(m.gape.chase(gape.max(0.0), 120.0, dt));
}

/// A figure that no longer has anyone inside it.
pub fn sample_death(m: &mut Motion, moves: &Moves, library: &Library, age: f32, dt: f32) {
    // Whatever was holding it up lets go.
    let fade = 1.0 - (-6.0 * dt).exp();
    for (i, e) in m.extra.iter_mut().enumerate() {
        if i != moves.loose.jaw {
            *e = e.slerp(Quat::IDENTITY, fade);
        }
    }
    library.pack.clips[moves.death].sample(age, false, &mut m.want);
    let k = 1.0 - (-22.0 * dt).exp();
    let want = std::mem::take(&mut m.want);
    m.shown.blend(&want, |_| k);
    m.want = want;
}

/// Writes the pose to the skeleton.
pub fn apply<F: bevy::ecs::query::QueryFilter>(
    m: &Motion,
    joints: &[Entity],
    transforms: &mut Query<&mut Transform, F>,
) {
    for (i, e) in joints.iter().enumerate() {
        if let Ok(mut t) = transforms.get_mut(*e) {
            t.rotation = m.shown.turns[i] * m.extra[i];
            t.translation = m.shown.slides[i];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloth_settles_even_at_ten_frames_a_second() {
        let mut s = Swing::default();
        for _ in 0..60 {
            s.chase(0.8, 160.0, 0.05);
            assert!(s.at.abs() < 3.0);
        }
        assert!((s.at - 0.8).abs() < 0.02);
    }

    #[test]
    fn windups_hang_then_land_on_time() {
        assert_eq!(wind(0.0, 0.8, true), 0.0);
        assert!((wind(1.0, 0.8, true) - 0.8).abs() < 1e-6);
        // Most of the draw is over early, leaving time to react.
        assert!(wind(0.5, 0.8, true) > 0.45);
        assert!(wind(0.7, 0.8, true) < 0.55);
    }
}
