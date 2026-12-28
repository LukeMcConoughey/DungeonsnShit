//! What the dungeon sounds like when nothing is happening: a low, sour drone
//! with something singing in it, and now and then a noise from another room.
//!
//! All of it is synthesized, like everything in [`crate::sound`]. There is no
//! steady hiss anywhere in here on purpose: filtered noise that swells and
//! fades is what the sea sounds like.

use crate::{
    settings::Settings,
    sound::{Low, RATE, decay, hiss, stereo, tone},
};
use bevy::{
    audio::{PlaybackMode, Volume},
    prelude::*,
};
use das_rules::Pcg32;
use std::f32::consts::{PI, TAU};

/// Seconds before the drone repeats.
const LOOP: f32 = 48.0;

type Sample = Vec<f32>;

#[derive(Resource)]
struct Haunts {
    drone: Handle<AudioSource>,
    /// A noise, how often it comes up, and how loud it is.
    noises: Vec<(Handle<AudioSource>, u32, f32)>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(PreStartup, compose).add_systems(Startup, begin).add_systems(Update, (stir, heed));
}

fn compose(mut commands: Commands, mut store: ResMut<Assets<AudioSource>>) {
    // Several seconds of sound each, so make them side by side.
    let (drone, noises) = std::thread::scope(|s| {
        let drone = s.spawn(drone);
        let noises = NOISES.map(|(_, make, often, volume)| (s.spawn(make), often, volume));
        let join = |h: std::thread::ScopedJoinHandle<'_, AudioSource>| {
            h.join().unwrap_or_else(|_| stereo(&[0.0], &[0.0]))
        };
        (join(drone), noises.map(|(h, often, volume)| (join(h), often, volume)))
    });
    let noises = noises.into_iter().map(|(a, often, volume)| (store.add(a), often, volume)).collect();
    commands.insert_resource(Haunts { drone: store.add(drone), noises });
}

#[derive(Component)]
struct Drone;

/// Barely there. It is meant to be missed when it stops, not noticed while it plays.
const DRONE: f32 = 0.11;
/// Seconds for it to come up out of nothing and go away again.
const TIDE: f32 = 150.0;
/// How loud everything else in here is.
const NOISE: f32 = 0.55;

fn begin(mut commands: Commands, haunts: Res<Haunts>) {
    commands.spawn((
        Drone,
        AudioPlayer(haunts.drone.clone()),
        PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::Linear(0.0), ..default() },
    ));
}

/// The drone comes and goes, and for more than half the time is not there.
fn heed(time: Res<Time<Real>>, settings: Res<Settings>, mut drone: Query<&mut AudioSink, With<Drone>>) {
    let swell = (time.elapsed_secs() / TIDE * TAU - 1.2).sin().max(0.0);
    for mut sink in &mut drone {
        sink.set_volume(Volume::Linear(DRONE * swell * settings.volume * settings.ambience * 2.0));
    }
}

struct Unrest {
    dice: Pcg32,
    wait: f32,
    last: usize,
}

impl Default for Unrest {
    fn default() -> Self {
        Self { dice: Pcg32::new(13, 13), wait: 12.0, last: usize::MAX }
    }
}

/// Lets something make a noise, at no particular time.
fn stir(
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    haunts: Res<Haunts>,
    mut unrest: Local<Unrest>,
) {
    let u = &mut *unrest;
    u.wait -= time.delta_secs();
    if u.wait > 0.0 {
        return;
    }
    u.wait = u.dice.range_f32(16.0, 42.0);
    let total: u32 = haunts.noises.iter().map(|n| n.1).sum();
    let mut pick = u.dice.below(total);
    let mut which = 0;
    for (i, n) in haunts.noises.iter().enumerate() {
        which = i;
        if pick < n.1 {
            break;
        }
        pick -= n.1;
    }
    if which == u.last {
        which = (which + 1) % haunts.noises.len();
    }
    u.last = which;
    let (sound, _, volume) = &haunts.noises[which];
    commands.spawn((
        AudioPlayer(sound.clone()),
        PlaybackSettings {
            mode: PlaybackMode::Despawn,
            volume: Volume::Linear(volume * NOISE * settings.ambience * 2.0 * u.dice.range_f32(0.5, 1.0)),
            speed: u.dice.range_f32(0.84, 1.08),
            ..default()
        },
    ));
}

type Noise = (&'static str, fn() -> AudioSource, u32, f32);

const NOISES: [Noise; 8] = [
    ("drips", drips, 5, 0.42),
    ("chains", chains, 4, 0.40),
    ("moan", moan, 4, 0.62),
    ("whisper", whisper, 3, 0.36),
    ("stone", stone, 3, 0.55),
    ("knocks", knocks, 2, 0.70),
    ("wail", wail, 2, 0.42),
    ("music_box", music_box, 1, 0.34),
];

/// Lets one narrow range of pitches through.
#[derive(Default)]
struct Band {
    low: f32,
    mid: f32,
}

impl Band {
    fn pass(&mut self, v: f32, hz: f32, sharp: f32) -> f32 {
        let f = 2.0 * (PI * hz / RATE as f32).sin();
        self.low += f * self.mid;
        let high = v - self.low - self.mid / sharp;
        self.mid += f * high;
        self.mid / sharp
    }
}

/// A buzz at a pitch that may change, which is what a throat starts with.
#[derive(Default)]
struct Buzz(f32);

impl Buzz {
    fn next(&mut self, hz: f32) -> f32 {
        self.0 = (self.0 + hz / RATE as f32).fract();
        // Softened at the jump, so that it growls rather than fizzes.
        let x = self.0 * 2.0 - 1.0;
        x - x.powi(9)
    }
}

/// A mouth: three resonances, slid between vowels.
#[derive(Default)]
struct Mouth([Band; 3]);

const OO: [f32; 3] = [310.0, 720.0, 2250.0];
const OH: [f32; 3] = [430.0, 820.0, 2400.0];
const AH: [f32; 3] = [680.0, 1120.0, 2500.0];
const EE: [f32; 3] = [290.0, 2050.0, 2850.0];

impl Mouth {
    fn say(&mut self, v: f32, from: [f32; 3], to: [f32; 3], t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let mut out = 0.0;
        for (i, (band, loud)) in self.0.iter_mut().zip([1.0, 0.6, 0.16]).enumerate() {
            out += band.pass(v, from[i] + (to[i] - from[i]) * t, 7.0) * loud;
        }
        out
    }
}

/// Rises, holds and falls between two times.
fn swell(t: f32, from: f32, to: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    (x * PI).sin().powi(2)
}

fn render(seconds: f32, mut voice: impl FnMut(f32) -> f32) -> Sample {
    (0..(seconds * RATE as f32) as u32).map(|i| voice(i as f32 / RATE as f32)).collect()
}

/// A long stone room, heard from one ear. `spread` moves the walls a little, so
/// that two ears disagree. A sound that loops wraps its echoes round.
fn vault(dry: &[f32], wet: f32, spread: usize, loops: bool) -> Sample {
    const COMBS: [usize; 8] = [1213, 1291, 1387, 1471, 1543, 1621, 1693, 1759];
    const SMEARS: [usize; 3] = [419, 317, 163];
    let mut combs = COMBS.map(|n| (vec![0.0f32; n + spread], 0.0f32));
    let mut smears = SMEARS.map(|n| vec![0.0f32; n + spread / 2]);
    let tail = if loops { 0 } else { (RATE * 3) as usize };
    let total = dry.len() + tail;
    let mut out = Vec::with_capacity(total);
    for pass in 0..if loops { 2 } else { 1 } {
        for i in 0..total {
            let at = pass * total + i;
            let v = dry.get(i).copied().unwrap_or(0.0);
            let mut echo = 0.0;
            for (line, dull) in &mut combs {
                let n = line.len();
                let old = line[at % n];
                *dull = old * 0.62 + *dull * 0.38;
                line[at % n] = v * 0.14 + *dull * 0.90;
                echo += old;
            }
            for line in &mut smears {
                let n = line.len();
                let old = line[at % n];
                line[at % n] = echo + old * 0.5;
                echo = old - echo * 0.5;
            }
            if loops && pass == 0 {
                continue;
            }
            let end = if loops { 1.0 } else { ((total - i) as f32 / RATE as f32).min(1.0) };
            out.push((v * (1.0 - wet) + echo * wet) * end);
        }
    }
    out
}

/// Puts a sound in the room, `side` of the listener from -1 to 1.
fn placed(dry: &[f32], wet: f32, side: f32) -> AudioSource {
    let mut ears = [(0, 1.0 - side.max(0.0) * 0.7), (37, 1.0 + side.min(0.0) * 0.7)].map(|(spread, gain)| {
        let mut ear = vault(dry, wet, spread, false);
        ear.iter_mut().for_each(|v| *v *= gain);
        ear
    });
    // Every noise peaks at the same height, so that the volumes above mean something.
    let peak = ears.iter().flatten().fold(1e-6f32, |m, v| m.max(v.abs()));
    ears.iter_mut().flatten().for_each(|v| *v *= 0.8 / peak);
    stereo(&ears[0], &ears[1])
}

/// Two low strings a sour semitone apart, a dead choir that swells and sinks
/// a tritone above them, and bowed iron. Every part fits the loop a whole
/// number of times, so the seam cannot be heard.
fn drone() -> AudioSource {
    let fit = |hz: f32| (hz * LOOP).round() / LOOP;
    let cycle = |t: f32, n: f32, at: f32| ((t / LOOP * n + at) * TAU).sin();
    let strings = [41.2, 41.45, 43.7, 61.9].map(fit);
    let iron = [311.0, 467.0, 743.0, 1108.0].map(fit);
    // Pitch, when it sings, and how it wavers.
    let choir = [
        (110.0, 0.05, 0.42, 5.0),
        (116.5, 0.14, 0.50, 7.0),
        (155.6, 0.22, 0.60, 6.0),
        (103.8, 0.58, 0.95, 5.0),
        (146.8, 0.64, 0.98, 8.0),
    ];
    let mut throats: [(Buzz, Mouth); 5] = std::array::from_fn(|_| Default::default());
    let dry = render(LOOP, |t| {
        let [a, b, c, d] = strings;
        let low = tone(t, a) + tone(t, b) * 0.8 + tone(t, c) * (0.45 + 0.35 * cycle(t, 2.0, 0.1));
        // Driven hard, so that small speakers have something to play.
        let growl = ((low + tone(t, d) * (0.3 + 0.3 * cycle(t, 3.0, 0.6))) * 1.5).tanh();
        let mut sung = 0.0;
        for ((hz, from, to, shake), (buzz, mouth)) in choir.iter().zip(&mut throats) {
            let loud = swell(t / LOOP, *from, *to);
            // Never quite in tune, and slipping flat as the breath runs out.
            let bend = 1.0 + 0.006 * cycle(t, shake * 31.0, 0.0) - 0.035 * (t / LOOP - from).max(0.0);
            let v = buzz.next(hz * bend);
            sung += mouth.say(v, OO, AH, loud * 0.8) * loud;
        }
        let bowed: f32 = iron
            .iter()
            .enumerate()
            .map(|(i, hz)| {
                let i = i as f32;
                let loud = cycle(t, 2.0 + i, 0.17 * i).max(0.0).powi(4);
                tone(t, *hz) * loud * (0.7 + 0.3 * tone(t, fit(5.0 + i))) / (1.0 + i)
            })
            .sum();
        growl * 0.20 + sung * 1.1 + bowed * 0.06
    });
    // The low strings stay dry: in a long echo they would only be mud.
    stereo(&vault(&dry, 0.45, 0, true), &vault(&dry, 0.45, 53, true))
}

/// Water, a drop at a time, into something deep.
fn drips() -> AudioSource {
    let drops = [(0.1, 1.0, 830.0), (1.55, 0.6, 1010.0), (1.78, 0.35, 1290.0), (3.3, 0.9, 760.0)];
    let dry = render(4.0, |t| {
        drops
            .iter()
            .filter(|d| t >= d.0)
            .map(|(at, loud, hz)| {
                let t = t - at;
                // The bubble closes, so the note climbs.
                tone(t, hz * (1.0 + t * 3.2)) * decay(t, 26.0) * loud * (t * 900.0).min(1.0)
            })
            .sum()
    });
    placed(&dry, 0.62, 0.7)
}

/// Links dragged a short way, and then a stop.
fn chains() -> AudioSource {
    let mut rng = Pcg32::new(71, 3);
    let mut at = 0.05f32;
    let mut links = Vec::new();
    while at < 2.7 {
        links.push((at, rng.range_f32(0.25, 1.0), rng.range_f32(1300.0, 2700.0)));
        // Three pulls, each a scramble of links.
        at += if (at * 1.15).fract() < 0.62 { rng.range_f32(0.012, 0.07) } else { 0.09 };
        if (at * 1.15).fract() > 0.62 {
            at += 0.24;
        }
    }
    links.push((3.05, 2.2, 640.0));
    let dry = render(3.6, |t| {
        links
            .iter()
            .filter(|l| t >= l.0 && t < l.0 + 0.35)
            .map(|(at, loud, hz)| {
                let t = t - at;
                (tone(t, *hz) + tone(t, hz * 1.52) * 0.7 + tone(t, hz * 2.37) * 0.4) * decay(t, 24.0) * loud
            })
            .sum::<f32>()
    });
    placed(&dry, 0.55, -0.7)
}

/// Someone who has been down here a long time, several rooms away.
fn moan() -> AudioSource {
    let (mut buzz, mut under, mut mouth, mut wall) =
        (Buzz::default(), Buzz::default(), Mouth::default(), Low::default());
    let mut rng = Pcg32::new(19, 3);
    let mut shake = Low::default();
    let dry = render(4.4, |t| {
        let x = t / 4.4;
        let hz = 92.0 + 34.0 * swell(x, 0.0, 0.75) - 22.0 * x + shake.pass(hiss(&mut rng), 9.0) * 130.0;
        // A second throat an octave down is what makes a voice sound wrong.
        let v = buzz.next(hz) + under.next(hz * 0.5) * 0.7;
        let said = mouth.say(v, OO, AH, swell(x, 0.1, 0.9));
        wall.pass(said, 1100.0) * swell(x.powf(0.75), 0.0, 1.0)
    });
    placed(&dry, 0.72, 0.45)
}

/// Words, nearly. Close to one ear.
fn whisper() -> AudioSource {
    let mut rng = Pcg32::new(43, 3);
    // When each syllable starts, how long it is, and what the mouth does.
    let vowels = [OO, OH, AH, EE];
    let mut at = 0.1;
    let mut words = Vec::new();
    for i in 0..13 {
        let long = rng.range_f32(0.10, 0.24);
        let (from, to) = (vowels[rng.below(4) as usize], vowels[rng.below(4) as usize]);
        words.push((at, long, from, to, rng.unit() < 0.45));
        at += long + if i % 4 == 3 { 0.34 } else { rng.range_f32(0.01, 0.06) };
    }
    let (mut mouth, mut teeth) = (Mouth::default(), Band::default());
    let dry = render(at + 0.3, |t| {
        let n = hiss(&mut rng);
        let Some((start, long, from, to, hard)) = words.iter().rfind(|w| t >= w.0) else { return 0.0 };
        let x = (t - start) / long;
        let breath = mouth.say(n, *from, *to, x) * swell(x, -0.1, 1.05);
        let s = teeth.pass(n, 5400.0, 3.0) * swell(x, -0.15, 0.35);
        breath * 1.6 + if *hard { s * 0.35 } else { 0.0 }
    });
    placed(&dry, 0.22, -0.95)
}

/// A lid, or a door, that ought to have been too heavy.
fn stone() -> AudioSource {
    let mut rng = Pcg32::new(29, 3);
    let (mut body, mut grit) = (Band::default(), Band::default());
    let (mut next, mut kick) = (0.0, 0.0);
    let dry = render(3.6, |t| {
        // It sticks and slips, faster in the middle of the push.
        let push = swell(t, 0.0, 2.7);
        if t >= next && t < 2.7 {
            kick = rng.range_f32(0.4, 1.0) * push;
            next = t + rng.range_f32(0.010, 0.055) * (1.6 - push);
        }
        kick *= 0.996;
        let n = hiss(&mut rng) * kick;
        let shut = (t - 2.85).max(0.0);
        let thud = if t > 2.85 { tone(shut, 52.0 - shut * 20.0) * decay(shut, 7.0) * 1.5 } else { 0.0 };
        body.pass(n, 170.0, 2.5) * 3.0 + grit.pass(n, 940.0, 2.0) * 0.5 + thud
    });
    placed(&dry, 0.5, 0.6)
}

/// From underneath. Always three.
fn knocks() -> AudioSource {
    let dry = render(3.4, |t| {
        [0.05, 1.0, 1.95]
            .iter()
            .filter(|at| t >= **at)
            .map(|at| {
                let t = t - at;
                (tone(t, 58.0 - t * 30.0) * decay(t, 11.0)
                    + tone(t, 173.0) * decay(t, 34.0) * 0.6
                    + tone(t, 291.0) * decay(t, 52.0) * 0.35)
                    * (t * 700.0).min(1.0)
            })
            .sum()
    });
    placed(&dry, 0.5, -0.2)
}

/// Very far off, and not an animal.
fn wail() -> AudioSource {
    let (mut buzz, mut mouth, mut wall) = (Buzz::default(), Mouth::default(), Low::default());
    let mut rng = Pcg32::new(83, 3);
    let mut shake = Low::default();
    let dry = render(3.6, |t| {
        let x = t / 3.6;
        let climb = swell(x, -0.35, 1.0);
        let tremble = 1.0 + 0.022 * (t * 6.3 * TAU).sin() * x + shake.pass(hiss(&mut rng), 14.0) * 0.35;
        let v = buzz.next((270.0 + 260.0 * climb) * tremble);
        wall.pass(mouth.say(v, AH, OO, x), 1300.0) * swell(x.powf(0.6), 0.0, 1.0)
    });
    placed(&dry, 0.86, -0.5)
}

/// It was wound up a long time ago. It should have stopped by now.
fn music_box() -> AudioSource {
    // Each note is later than it ought to be, and the last never comes.
    let notes = [
        (0.0, 880.0),
        (0.46, 1046.5),
        (0.95, 987.8),
        (1.50, 830.6),
        (2.15, 880.0),
        (2.95, 698.5),
        (3.95, 622.3),
    ];
    let dry = render(5.4, |t| {
        notes
            .iter()
            .filter(|n| t >= n.0)
            .map(|(at, hz)| {
                let flat = 1.0 - at * 0.006;
                let t = t - at;
                (tone(t, hz * flat)
                    + tone(t, hz * flat * 1.007) * 0.6
                    + tone(t, hz * 5.4) * decay(t, 18.0) * 0.3)
                    * decay(t, 3.6)
                    * (t * 400.0).min(1.0)
            })
            .sum::<f32>()
    });
    placed(&dry, 0.66, 0.85)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(a: &AudioSource) -> Vec<f32> {
        a.bytes[44..].as_chunks::<2>().0.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0).collect()
    }

    fn all() -> Vec<(&'static str, AudioSource)> {
        let mut all = vec![("drone", drone())];
        all.extend(NOISES.iter().map(|(name, make, ..)| (*name, make())));
        all
    }

    #[test]
    fn every_noise_is_audible_and_none_is_broken() {
        for (name, a) in all() {
            let s = samples(&a);
            let loud = (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(loud > 0.01 && peak < 0.95, "{name}: loudness {loud}, peak {peak}");
        }
    }

    #[test]
    fn the_drone_loops_without_a_click() {
        let s = samples(&drone());
        let steps = |a: &[f32]| a.windows(3).map(|w| (w[2] - w[0]).abs()).fold(0.0f32, f32::max);
        let seam = [&s[s.len() - 4..], &s[..4]].concat();
        assert!(steps(&seam) <= steps(&s[..RATE as usize]) * 1.5);
    }

    /// `cargo test -p das_client write_haunts -- --ignored` to listen to them.
    #[test]
    #[ignore = "writes files"]
    fn write_haunts() {
        let dir = std::env::temp_dir().join("haunts");
        std::fs::create_dir_all(&dir).expect("a folder");
        for (name, a) in all() {
            std::fs::write(dir.join(format!("{name}.wav")), &a.bytes).expect("a file");
        }
    }
}
