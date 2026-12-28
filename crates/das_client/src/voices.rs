//! Throats. Everybody in the dungeon has one, or something that rattles where
//! it was. A buzz or a breath goes through three resonances, which is all that
//! a voice is.

use crate::sound::{Low, RATE, decay, hiss, tone};
use das_keep::Kind;
use das_rules::Pcg32;
use std::f32::consts::TAU;

/// What somebody has to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Call {
    /// Hit.
    Grunt,
    /// Killed.
    Cry,
    /// Picked up, slapped, or just arrived.
    Remark,
}

impl Call {
    pub const ALL: [Self; 3] = [Self::Grunt, Self::Cry, Self::Remark];

    pub fn seconds(self) -> f32 {
        match self {
            Self::Grunt => 0.26,
            Self::Cry => 0.95,
            Self::Remark => 0.55,
        }
    }
}

/// A resonance: rings at one pitch when anything goes past it.
#[derive(Default)]
struct Ring(f32, f32);

impl Ring {
    fn pass(&mut self, v: f32, hz: f32, sharp: f32) -> f32 {
        let f = 2.0 * (std::f32::consts::PI * hz / RATE as f32).sin();
        self.0 += f * self.1;
        self.1 += f * (v - self.0 - self.1 / sharp);
        self.1
    }
}

struct Throat {
    hz: f32,
    /// How much of it is breath, and how much gravel.
    breath: f32,
    gravel: f32,
    /// Three resonances, for the start and the end of a word.
    from: [f32; 3],
    to: [f32; 3],
}

fn throat(k: Kind) -> Option<Throat> {
    let t = |hz, breath, gravel, from, to| Some(Throat { hz, breath, gravel, from, to });
    match k {
        // Nothing left to speak with.
        Kind::Skeleton | Kind::Archer => None,
        Kind::Imp => t(340.0, 0.12, 0.25, [620.0, 1900.0, 3100.0], [420.0, 2300.0, 3300.0]),
        Kind::Ghoul => t(98.0, 0.35, 0.85, [700.0, 1150.0, 2500.0], [420.0, 900.0, 2200.0]),
        Kind::Bloater => t(52.0, 0.20, 1.0, [320.0, 700.0, 1900.0], [240.0, 560.0, 1700.0]),
        Kind::Necromancer => t(104.0, 0.85, 0.15, [560.0, 1300.0, 2700.0], [380.0, 1700.0, 2800.0]),
        Kind::Knight => t(66.0, 0.25, 0.55, [380.0, 880.0, 1500.0], [300.0, 760.0, 1450.0]),
        Kind::Pilgrim => t(148.0, 0.22, 0.10, [720.0, 1240.0, 2600.0], [520.0, 1000.0, 2500.0]),
        Kind::Warden => t(108.0, 0.12, 0.25, [640.0, 1080.0, 2400.0], [460.0, 860.0, 2300.0]),
        Kind::Ashcaller => t(212.0, 0.25, 0.08, [780.0, 1500.0, 2900.0], [500.0, 1800.0, 3000.0]),
        Kind::Gravestalker => t(126.0, 0.55, 0.35, [600.0, 1150.0, 2500.0], [420.0, 940.0, 2400.0]),
        Kind::Lord => t(82.0, 0.10, 0.30, [660.0, 1020.0, 2400.0], [420.0, 800.0, 2200.0]),
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

pub fn call(k: Kind, c: Call) -> Vec<f32> {
    let long = c.seconds();
    let count = (long * RATE as f32) as usize;
    let mut rng = Pcg32::new(k as u64 * 7 + c as u64, 11);
    let Some(t) = throat(k) else { return rattle(c, count, &mut rng) };
    let mut rings = [Ring::default(), Ring::default(), Ring::default()];
    let mut soft = Low::default();
    let (mut phase, mut wander) = (0.0f32, 0.0f32);
    (0..count)
        .map(|i| {
            let at = i as f32 / RATE as f32;
            let part = at / long;
            // How the pitch goes: down when hit, up and a long way down when
            // killed, and with a question in it otherwise.
            let bend = match c {
                Call::Grunt => 1.25 - part * 0.5,
                Call::Cry => 1.0 + (part * 5.0).min(1.0) * 0.75 - part * 0.95,
                Call::Remark => 0.95 + (part * TAU * 0.8).sin() * 0.22,
            };
            wander += (hiss(&mut rng) - wander) * 0.004;
            let hz = t.hz * bend * (1.0 + wander * 0.8);
            phase = (phase + hz / RATE as f32).fract();
            // A buzz with a sharp edge, once each time the cords close.
            let buzz = (1.0 - phase).powi(3) * 2.0 - 0.5;
            let gravel = 1.0 - t.gravel * 0.6 * (0.5 + 0.5 * tone(at, hz * 0.27));
            let breath = soft.pass(hiss(&mut rng), 4200.0);
            let source = buzz * gravel * (1.0 - t.breath) + breath * (t.breath + 0.06);
            let open = (at * 60.0).min(1.0) * ((long - at) * 14.0).clamp(0.0, 1.0);
            let f = mix(t.from, t.to, part);
            let sum = rings[0].pass(source, f[0], 5.0)
                + rings[1].pass(source, f[1], 7.0) * 0.6
                + rings[2].pass(source, f[2], 9.0) * 0.28;
            sum * open * 0.42
        })
        .collect()
}

/// Bones, knocking against each other in place of a word.
fn rattle(c: Call, count: usize, rng: &mut Pcg32) -> Vec<f32> {
    let n = if c == Call::Cry { 15 } else { 6 };
    let long = count as f32 / RATE as f32;
    let knocks: Vec<(f32, f32)> =
        (0..n).map(|_| (rng.unit().powf(1.4) * long * 0.75, rng.range_f32(700.0, 2300.0))).collect();
    (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let sum: f32 = knocks
                .iter()
                .filter(|(at, _)| t >= *at)
                .map(|(at, hz)| (tone(t - at, *hz) + tone(t - at, hz * 1.71) * 0.5) * decay(t - at, 95.0))
                .sum();
            sum * 0.55
        })
        .collect()
}

/// Something under the floor, saying the line that is on screen. No words, only
/// the shape of them.
pub fn mumble(seed: u64) -> Vec<f32> {
    const LONG: f32 = 2.4;
    const VOWELS: [[f32; 3]; 5] = [
        [650.0, 1050.0, 2300.0],
        [420.0, 1700.0, 2300.0],
        [300.0, 760.0, 2100.0],
        [500.0, 900.0, 2200.0],
        [360.0, 1900.0, 2500.0],
    ];
    let mut rng = Pcg32::new(seed, 17);
    let mut words = Vec::new();
    let mut at = 0.05;
    while at < LONG - 0.35 {
        let long = rng.range_f32(0.11, 0.24);
        let vowels = [0, 1].map(|_| VOWELS[rng.below(5) as usize]);
        words.push((at, long, vowels, rng.range_f32(0.9, 1.14)));
        at += long + if rng.unit() < 0.25 { 0.16 } else { 0.025 };
    }
    let mut rings = [Ring::default(), Ring::default(), Ring::default()];
    let mut low = Low::default();
    let mut phase = 0.0f32;
    (0..(LONG * RATE as f32) as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let word = words.iter().rev().find(|w| t >= w.0).filter(|w| t < w.0 + w.1);
            let (loud, vowel, pitch) = word.map_or((0.0, VOWELS[2], 1.0), |(at, long, v, p)| {
                let part = (t - at) / long;
                ((part * std::f32::consts::PI).sin(), mix(v[0], v[1], part), *p)
            });
            let hz = 61.0 * pitch * (1.06 - 0.12 * t / LONG);
            phase = (phase + hz / RATE as f32).fract();
            let source = ((1.0 - phase).powi(3) * 2.0 - 0.5) * loud + hiss(&mut rng) * 0.10 * loud;
            let sum = rings[0].pass(source, vowel[0], 5.0)
                + rings[1].pass(source, vowel[1], 7.0) * 0.4
                + rings[2].pass(source, vowel[2], 8.0) * 0.12;
            low.pass(sum, 1900.0) * 0.55
        })
        .collect()
}

/// The first or the second half of a heartbeat.
pub fn thump(second: bool) -> Vec<f32> {
    let (hz, long) = if second { (52.0, 0.24) } else { (41.0, 0.34) };
    let mut rng = Pcg32::new(3, 3);
    let mut low = Low::default();
    (0..(long * RATE as f32) as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let body = tone(t, hz * (1.0 + 0.7 * decay(t, 30.0))) * decay(t, 13.0) * 1.5;
            (body + low.pass(hiss(&mut rng), 160.0) * decay(t, 20.0) * 3.0) * (t * 90.0).min(1.0)
        })
        .collect()
}

/// A drum as large as a bed, two floors away.
pub fn drum() -> Vec<f32> {
    let mut rng = Pcg32::new(8, 8);
    let mut low = Low::default();
    (0..(0.9 * RATE as f32) as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            tone(t, 63.0 + 34.0 * decay(t, 26.0)) * decay(t, 5.5) * 1.2
                + tone(t, 101.0) * decay(t, 11.0) * 0.4
                + low.pass(hiss(&mut rng), 900.0) * decay(t, 60.0) * 1.6
        })
        .collect()
}

/// Five notes for each Lord, on something between a horn and a choir that has
/// been told to be quiet. Going rather than coming, they sag.
pub fn motif(land: usize, going: bool) -> Vec<f32> {
    // Steps from the lowest note. Nobody down here gets a major third.
    let notes: [i32; 5] = match land {
        0 => [0, 7, 5, 3, 0],
        1 => [0, 1, 5, 3, 1],
        2 => [0, 6, 5, 1, 0],
        3 => [0, 3, 2, -2, 0],
        4 => [0, 7, 8, 5, -5],
        _ => [0, -1, 3, 2, -5],
    };
    let (beat, root) = if going { (0.84, 65.4) } else { (0.56, 73.4) };
    let total = beat * 5.0 + 2.4;
    let mut out = vec![0.0f32; (total * RATE as f32) as usize];
    let mut rng = Pcg32::new(land as u32 as u64 + 60, 3);
    for (n, step) in notes.into_iter().enumerate() {
        let start = beat * n as f32;
        let long = if n == 4 { beat + 2.2 } else { beat * 1.25 };
        let hz = root * 2f32.powf(step as f32 / 12.0);
        let first = (start * RATE as f32) as usize;
        let mut breath = Low::default();
        for i in 0..(long * RATE as f32) as usize {
            let Some(slot) = out.get_mut(first + i) else { break };
            let t = i as f32 / RATE as f32;
            let swell = (t / 0.09).min(1.0) * ((long - t) / (long * 0.55)).clamp(0.0, 1.0);
            let sag = if going { 1.0 - 0.035 * (t / long).powi(2) } else { 1.0 };
            let wave = 1.0 + 0.004 * (TAU * 4.6 * t).sin() * (t * 2.0).min(1.0);
            let f = hz * sag * wave;
            // Brass opens up as it is blown harder.
            let open = swell * if going { 0.45 } else { 0.75 };
            let mut v = 0.0;
            for h in 1..=9 {
                let h = h as f32;
                let loud = open.powf(h * 0.42) / h.powf(0.75);
                v += (tone(t, f * h) + 0.5 * tone(t, f * h * 1.004)) * loud;
            }
            // Somebody a fifth below, and an octave above, very far away.
            v += tone(t, f * 0.6674) * 0.55 + tone(t, f * 2.003) * 0.18 * swell;
            let air = breath.pass(hiss(&mut rng), 700.0) * 0.12;
            *slot += (v * 0.20 + air) * swell;
        }
    }
    // The room it is played in: a few late, dull copies.
    for (late, share) in [(0.113, 0.30), (0.197, 0.24), (0.331, 0.17), (0.487, 0.11)] {
        let d = (late * RATE as f32) as usize;
        let mut dull = Low::default();
        for i in d..out.len() {
            let v = dull.pass(out[i - d], 900.0) * share;
            out[i] += v;
        }
    }
    let top = out.iter().fold(0.01f32, |m, v| m.max(v.abs()));
    out.iter().map(|v| v / top * 0.85).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_can_be_heard_and_nobody_breaks_the_speakers() {
        let calls =
            Kind::ALL.into_iter().flat_map(|k| Call::ALL.map(|c| (format!("{k:?} {c:?}"), call(k, c))));
        let others =
            [("mumble", mumble(1)), ("thump", thump(false)), ("thump", thump(true)), ("drum", drum())];
        let motifs = (0..12).map(|i| (format!("motif {i}"), motif(i / 2, i % 2 == 1)));
        for (name, s) in motifs.chain(calls).chain(others.map(|(n, s)| (n.to_owned(), s))) {
            let top = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(s.iter().all(|v| v.is_finite()), "{name} is not a sound");
            assert!((0.15..3.5).contains(&top), "{name} peaks at {top}");
            assert!(s[s.len() - 40..].iter().all(|v| v.abs() < 0.08), "{name} ends with a click");
        }
    }
}
