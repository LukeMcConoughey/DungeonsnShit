//! Every sound is synthesized at start-up: noise, tones and envelopes.
//!
//! To replace one with a recording, load it with the asset server and store
//! the handle in [`Sounds`]. Nothing else needs to change.

use crate::{
    Screen,
    keeper::{self, Happening, hand::Grasp},
    session::{Content, GameEvent, Session},
    widgets::Pressed,
};
use bevy::{
    audio::{PlaybackMode, Volume},
    prelude::*,
};
use das_keep::{Event, Outcome, Spell, world::Missile};
use das_rules::{
    Pcg32,
    effects::{DamageKind, Shape},
    items::Rarity,
};
use das_sim::{SimEvent, events::HitGrade, motor::MotorEvent};
use std::f32::consts::TAU;

pub const RATE: u32 = 32_000;
/// New sounds started per frame. More than this is mud, not music.
const VOICES: usize = 7;

#[derive(Resource)]
struct Sounds {
    swing: Handle<AudioSource>,
    bow: Handle<AudioSource>,
    cast: Handle<AudioSource>,
    dodge: Handle<AudioSource>,
    thud: Handle<AudioSource>,
    crack: Handle<AudioSource>,
    execute: Handle<AudioSource>,
    perfect: Handle<AudioSource>,
    hurt: Handle<AudioSource>,
    blast: Handle<AudioSource>,
    frost: Handle<AudioSource>,
    zap: Handle<AudioSource>,
    bones: Handle<AudioSource>,
    pickup: Handle<AudioSource>,
    treasure: Handle<AudioSource>,
    level: Handle<AudioSource>,
    heal: Handle<AudioSource>,
    death: Handle<AudioSource>,
    click: Handle<AudioSource>,
    pick: Handle<AudioSource>,
    crumble: Handle<AudioSource>,
    horn: Handle<AudioSource>,
    charge: Handle<AudioSource>,
    slap: Handle<AudioSource>,
}

/// Sample `t` seconds into the sound. The generator supplies noise.
type Voice<'a> = &'a mut dyn FnMut(f32, &mut Pcg32) -> f32;

fn wav(seconds: f32, voice: Voice) -> AudioSource {
    let count = (seconds * RATE as f32) as u32;
    let mut rng = Pcg32::new(u64::from(count), 3);
    encode(1, count, (0..count).map(|i| voice(i as f32 / RATE as f32, &mut rng)))
}

/// One sound for each ear.
pub fn stereo(left: &[f32], right: &[f32]) -> AudioSource {
    let frames = left.len().min(right.len()) as u32;
    encode(2, frames, left.iter().zip(right).flat_map(|(l, r)| [*l, *r]))
}

fn encode(channels: u16, frames: u32, samples: impl Iterator<Item = f32>) -> AudioSource {
    let frame = u32::from(channels) * 2;
    let size = frames * frame;
    let mut bytes = Vec::with_capacity(44 + size as usize);
    bytes.extend(b"RIFF");
    bytes.extend((36 + size).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(channels.to_le_bytes());
    bytes.extend(RATE.to_le_bytes());
    bytes.extend((RATE * frame).to_le_bytes());
    bytes.extend((frame as u16).to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(size.to_le_bytes());
    for v in samples {
        // Soft clipping keeps loud mixes warm instead of harsh.
        bytes.extend(((v.tanh() * 30_000.0) as i16).to_le_bytes());
    }
    AudioSource { bytes: bytes.into() }
}

pub fn hiss(rng: &mut Pcg32) -> f32 {
    rng.range_f32(-1.0, 1.0)
}

pub fn decay(t: f32, rate: f32) -> f32 {
    (-t * rate).exp()
}

pub fn tone(t: f32, hz: f32) -> f32 {
    (t * hz * TAU).sin()
}

/// One-pole low-pass state.
#[derive(Default)]
pub struct Low(f32);
impl Low {
    pub fn pass(&mut self, v: f32, hz: f32) -> f32 {
        let k = 1.0 - (-TAU * hz / RATE as f32).exp();
        self.0 += (v - self.0) * k;
        self.0
    }
}

/// Notes in sequence, each ringing over the next.
fn chime(t: f32, notes: &[f32], step: f32, rate: f32) -> f32 {
    notes
        .iter()
        .enumerate()
        .map(|(i, hz)| {
            let t = t - i as f32 * step;
            if t < 0.0 {
                0.0
            } else {
                (tone(t, *hz) + tone(t, hz * 2.01) * 0.35) * decay(t, rate) * (t * 200.0).min(1.0)
            }
        })
        .sum()
}

pub fn plugin(app: &mut App) {
    app.add_systems(PreStartup, compose).add_systems(
        Update,
        (
            clicks,
            keeping.run_if(keeper::reigning),
            play.run_if(in_state(Screen::Game).and_then(resource_exists::<Session>)),
        ),
    );
}

fn compose(mut commands: Commands, mut store: ResMut<Assets<AudioSource>>) {
    let mut make = |seconds: f32, voice: Voice| store.add(wav(seconds, voice));
    let mut low = Low::default();
    let mut deep = Low::default();
    let swing = make(0.22, &mut |t, r| {
        let e = (t / 0.22 * std::f32::consts::PI).sin().max(0.0);
        let n = low.pass(hiss(r), 900.0 + 2600.0 * e);
        (n - deep.pass(n, 400.0)) * e * 1.5
    });
    let mut low = Low::default();
    let bow = make(0.25, &mut |t, r| {
        tone(t, 210.0 - t * 300.0) * decay(t, 30.0) * 0.7
            + low.pass(hiss(r), 5000.0) * decay((t - 0.02).max(0.0), 26.0) * 0.45
    });
    let mut low = Low::default();
    let cast = make(0.4, &mut |t, r| {
        let n = low.pass(hiss(r), 700.0 + t * 4000.0);
        (n * 1.6 + tone(t, 170.0 + t * 260.0) * 0.25) * decay(t, 8.0) * (t * 40.0).min(1.0)
    });
    let mut low = Low::default();
    let dodge = make(0.26, &mut |t, r| {
        low.pass(hiss(r), 1500.0 - t * 4000.0) * (t / 0.26 * std::f32::consts::PI).sin().max(0.0) * 1.7
    });
    let mut low = Low::default();
    let thud = make(0.2, &mut |t, r| {
        tone(t, 120.0 - t * 260.0) * decay(t, 24.0) * 1.2 + low.pass(hiss(r), 2400.0) * decay(t, 55.0) * 1.5
    });
    let mut low = Low::default();
    let crack = make(0.42, &mut |t, r| {
        tone(t, 85.0 - t * 90.0) * decay(t, 12.0) * 1.6
            + hiss(r) * decay(t, 75.0) * 1.1
            + low.pass(hiss(r), 3000.0) * decay(t, 20.0)
            + (tone(t, 1240.0) + tone(t, 1873.0)) * decay(t, 14.0) * 0.16
    });
    let (mut low, mut deep) = (Low::default(), Low::default());
    let execute = make(1.0, &mut |t, r| {
        // Steel, then the weight behind it.
        let ring: f32 = [1480.0, 2217.0, 2960.0].iter().map(|hz| tone(t, *hz)).sum();
        ring * decay(t, 7.0) * 0.12
            + low.pass(hiss(r), 4200.0) * decay(t, 28.0) * 1.4
            + tone(t, 72.0 - t * 40.0) * decay(t, 5.0) * 1.5
            + deep.pass(hiss(r), 120.0) * decay(t, 6.0) * 5.0
    });
    let mut low = Low::default();
    let hurt = make(0.3, &mut |t, r| {
        tone(t, 95.0 - t * 100.0) * decay(t, 13.0) * 1.7 + low.pass(hiss(r), 800.0) * decay(t, 16.0) * 1.8
    });
    let (mut low, mut deep) = (Low::default(), Low::default());
    let blast = make(1.1, &mut |t, r| {
        let n = hiss(r);
        low.pass(n, 2600.0 * decay(t, 5.0) + 90.0) * decay(t, 4.0) * 2.4
            + deep.pass(n, 90.0) * decay(t, 3.0) * 7.0
            + tone(t, 58.0 - t * 22.0) * decay(t, 5.0)
    });
    let frost = make(0.8, &mut |t, r| {
        let shards: f32 = [2093.0, 2793.0, 3520.0, 4186.0].iter().map(|hz| tone(t, *hz)).sum();
        shards * decay(t, 9.0) * 0.13 + hiss(r) * decay(t, 30.0) * 0.7 + tone(t, 140.0) * decay(t, 14.0) * 0.6
    });
    let mut held = 0.0;
    let mut next = 0.0;
    let zap = make(0.5, &mut |t, r| {
        if t >= next {
            held = hiss(r);
            next = t + r.range_f32(0.0003, 0.004);
        }
        held * decay(t, 9.0) * 1.1 + tone(t, 60.0) * decay(t, 8.0) * 0.9
    });
    let mut knocks = Vec::new();
    let bones = make(0.6, &mut |t, r| {
        if knocks.is_empty() {
            knocks = (0..9).map(|_| (r.unit() * 0.36, r.range_f32(600.0, 1900.0))).collect();
        }
        let v: f32 = knocks
            .iter()
            .filter(|(at, _)| t >= *at)
            .map(|(at, hz)| tone(t - at, *hz) * decay(t - at, 70.0))
            .sum();
        v * 0.75
    });
    let mut low = Low::default();
    let pick = make(0.16, &mut |t, r| {
        // Iron on stone, and the grit after it.
        (tone(t, 2310.0) + tone(t, 3470.0) * 0.6) * decay(t, 60.0) * 0.20
            + low.pass(hiss(r), 3400.0) * decay(t, 42.0) * 1.1
    });
    let (mut low, mut deep) = (Low::default(), Low::default());
    let crumble = make(0.9, &mut |t, r| {
        let n = hiss(r);
        let grit = if r.unit() < 0.02 * decay(t, 3.0) { 3.0 } else { 0.0 };
        low.pass(n * 0.6 + grit * n, 1100.0) * decay(t, 5.0) * 2.0 + deep.pass(n, 110.0) * decay(t, 6.0) * 5.0
    });
    let mut low = Low::default();
    let horn = make(2.2, &mut |t, r| {
        // Somebody upstairs, who has been practising.
        let hz = if t < 0.7 { 146.8 } else { 220.0 } * (1.0 + (t * 31.0).sin() * 0.004);
        let brass: f32 = (1..7).map(|n| tone(t, hz * n as f32) / n as f32).sum();
        let swell = (t * 9.0).min(1.0) * ((2.2 - t) * 1.6).clamp(0.0, 1.0);
        low.pass(brass * 0.5 + hiss(r) * 0.05, 900.0) * swell * 0.8
    });
    let charge = make(1.7, &mut |t, _| {
        let hz = 60.0 + t * t * 46.0;
        (tone(t, hz) + tone(t, hz * 1.5) * 0.5 + tone(t, hz * 3.02) * 0.2)
            * (0.6 + 0.4 * tone(t, 6.0 + t * 8.0))
            * (t * 1.2).min(1.0)
            * ((1.7 - t) * 8.0).min(1.0)
            * 0.5
    });
    let slap =
        make(0.14, &mut |t, r| hiss(r) * decay(t, 60.0) * 1.3 + tone(t, 330.0 - t * 900.0) * decay(t, 45.0));
    let sounds = Sounds {
        pick,
        crumble,
        horn,
        charge,
        slap,
        swing,
        bow,
        cast,
        dodge,
        thud,
        crack,
        execute,
        perfect: make(1.1, &mut |t, _| chime(t, &[1174.7, 1760.0, 2349.3], 0.035, 5.5) * 0.34),
        hurt,
        blast,
        frost,
        zap,
        bones,
        pickup: make(0.3, &mut |t, _| chime(t, &[880.0, 1318.5], 0.06, 16.0) * 0.4),
        treasure: make(1.7, &mut |t, _| chime(t, &[523.3, 659.3, 784.0, 1046.5, 1318.5], 0.09, 4.0) * 0.32),
        level: make(2.0, &mut |t, _| {
            chime(t, &[392.0, 523.3, 659.3, 784.0], 0.12, 2.6) * 0.34
                + chime(t, &[98.0, 130.8], 0.24, 2.0) * 0.4
        }),
        heal: make(0.7, &mut |t, _| chime(t, &[440.0, 554.4, 659.3], 0.07, 7.0) * 0.32),
        death: make(3.0, &mut |t, _| {
            // A cracked bell.
            [(1.0, 1.0), (2.02, 0.5), (2.76, 0.35), (4.1, 0.2)]
                .iter()
                .map(|(m, v)| tone(t, 73.4 * m) * v * decay(t, 0.9 + m * 0.4))
                .sum::<f32>()
                * 0.8
        }),
        click: make(0.05, &mut |t, _| tone(t, 1100.0) * decay(t, 110.0) * 0.5),
    };
    commands.insert_resource(sounds);
}

fn once(commands: &mut Commands, sound: &Handle<AudioSource>, volume: f32, speed: f32) {
    commands.spawn((
        AudioPlayer(sound.clone()),
        PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed, ..default() },
    ));
}

fn clicks(mut commands: Commands, mut pressed: MessageReader<Pressed>, sounds: Res<Sounds>) {
    if pressed.read().count() > 0 {
        once(&mut commands, &sounds.click, 0.5, 1.0);
    }
}

fn play(
    mut commands: Commands,
    mut events: MessageReader<GameEvent>,
    session: Res<Session>,
    content: Res<Content>,
    sounds: Res<Sounds>,
    mut dice: Local<Option<Pcg32>>,
) {
    let rng = dice.get_or_insert_with(|| Pcg32::new(5, 5));
    let me = session.me().map_or(0, |m| m.id);
    let ear = session.hero_pos();
    let near = |p: Vec2| (1.0 - p.distance(ear) / 17.0).clamp(0.0, 1.0).powf(1.4);
    let player = session.client.player;
    let mut left = VOICES;
    let mut emit = |sound: &Handle<AudioSource>, volume: f32| {
        if left > 0 && volume > 0.03 {
            left -= 1;
            // Slight pitch changes stop repetition from grating.
            once(&mut commands, sound, volume, rng.range_f32(0.9, 1.11));
        }
    };
    let voice = |ability: u16| {
        let def = content.ability(ability);
        let kind = def.damage.map(|d| d.kind);
        match (def.shape, kind) {
            (Shape::Arc { .. }, _) => &sounds.swing,
            (Shape::Dash { .. }, _) => &sounds.dodge,
            (Shape::Projectile { .. }, Some(DamageKind::Physical)) => &sounds.bow,
            (Shape::Nova { .. } | Shape::Fissure { .. }, Some(k)) => burst(&sounds, k),
            _ => &sounds.cast,
        }
    };
    for e in events.read() {
        match e {
            GameEvent::Predicted(MotorEvent::Fired { ability, .. }) => {
                emit(voice(*ability), if content.ability(*ability).finisher { 0.8 } else { 0.5 });
            }
            GameEvent::Predicted(MotorEvent::Dodged) => emit(&sounds.dodge, 0.5),
            GameEvent::RunOver(r) if r.phase == das_sim::RunPhase::Victory => emit(&sounds.level, 0.9),
            GameEvent::RunOver(_) => emit(&sounds.death, 0.9),
            GameEvent::Sim(e) => match e {
                SimEvent::Cast { source, ability, pos, .. } if *source != me || me == 0 => {
                    emit(voice(*ability), 0.34 * near(*pos))
                }
                SimEvent::Impact { ability, pos, blast } if *blast > 0.0 => {
                    let kind = content.ability(*ability).damage.map_or(DamageKind::Physical, |d| d.kind);
                    emit(burst(&sounds, kind), 0.7 * near(*pos));
                }
                SimEvent::Hit { target, grade, pos, .. } if *grade != HitGrade::Tick => {
                    if *target == me {
                        emit(&sounds.hurt, 0.75);
                    } else if *grade == HitGrade::Critical {
                        emit(&sounds.crack, 0.7 * near(*pos));
                    } else {
                        emit(&sounds.thud, 0.45 * near(*pos));
                    }
                }
                SimEvent::Executed { pos, .. } => emit(&sounds.execute, 0.9 * near(*pos)),
                SimEvent::Perfect { pos, .. } => emit(&sounds.perfect, 0.8 * near(*pos)),
                SimEvent::Staggered { pos, .. } => emit(&sounds.crack, 0.8 * near(*pos)),
                SimEvent::Died { pos, .. } => emit(&sounds.bones, 0.6 * near(*pos)),
                SimEvent::Looted { rarity, .. } => {
                    emit(if *rarity >= Rarity::Rare { &sounds.treasure } else { &sounds.pickup }, 0.55);
                }
                SimEvent::Embers { .. } => emit(&sounds.pickup, 0.2),
                SimEvent::Opened { pos, .. } => emit(&sounds.treasure, 0.6 * near(*pos)),
                SimEvent::Healed { player: p, .. } if Some(*p) == player => emit(&sounds.heal, 0.4),
                SimEvent::LevelUp { player: p, .. } if Some(*p) == player => emit(&sounds.level, 0.6),
                SimEvent::DeathSave { .. } | SimEvent::BossStage { .. } => emit(&sounds.death, 0.8),
                _ => {}
            },
            _ => {}
        }
    }
}

/// The same for the Keeper, who hears whatever is in the middle of the screen.
fn keeping(
    mut commands: Commands,
    mut events: MessageReader<Happening>,
    grasp: Res<Grasp>,
    sounds: Res<Sounds>,
    time: Res<Time>,
    mut dice: Local<Option<Pcg32>>,
    mut charging: Local<bool>,
    mut quiet: Local<f32>,
) {
    let rng = dice.get_or_insert_with(|| Pcg32::new(5, 6));
    *quiet -= time.delta_secs();
    let near = |p: Vec2| (1.0 - p.distance(grasp.focus) / 13.0).clamp(0.0, 1.0).powf(1.3);
    let tile = |t: IVec2| t.as_vec2() + 0.5;
    let mut left = VOICES;
    let mut emit = |sound: &Handle<AudioSource>, volume: f32| {
        if left > 0 && volume > 0.03 {
            left -= 1;
            once(&mut commands, sound, volume, rng.range_f32(0.88, 1.13));
        }
    };
    if grasp.charge.is_some() != *charging {
        *charging = !*charging;
        if *charging {
            emit(&sounds.charge, 0.45);
        }
    }
    for Happening(e) in events.read() {
        match e {
            Event::Chipped(t) => emit(&sounds.pick, 0.16 * near(tile(*t))),
            Event::Opened(t, _) => emit(&sounds.crumble, 0.40 * near(tile(*t))),
            Event::Claimed(t) => emit(&sounds.thud, 0.22 * near(tile(*t))),
            Event::Built(..) => emit(&sounds.crumble, 0.45),
            Event::Struck { pos, heavy, .. } => {
                let sound = if *heavy { &sounds.crack } else { &sounds.thud };
                emit(sound, if *heavy { 0.45 } else { 0.28 } * near(*pos));
            }
            // Heard wherever one is looking, but not on every blow.
            Event::HeartStruck { .. } if *quiet <= 0.0 => {
                *quiet = 0.7;
                emit(&sounds.hurt, 0.7);
            }
            Event::Loosed { pos, kind, .. } => {
                let sound = if *kind == Missile::Bolt { &sounds.bow } else { &sounds.cast };
                emit(sound, 0.25 * near(*pos));
            }
            Event::Burst { pos, radius, .. } if *radius > 0.0 => emit(&sounds.blast, 0.5 * near(*pos)),
            Event::Slammed { pos, .. } => emit(&sounds.blast, 0.5 * near(*pos)),
            Event::Died { pos, .. } => emit(&sounds.bones, 0.5 * near(*pos)),
            Event::Cast { spell, level, .. } => {
                let volume = 0.45 + 0.15 * f32::from(*level);
                emit(
                    match spell {
                        Spell::Bolt => &sounds.zap,
                        Spell::Mend => &sounds.heal,
                        Spell::CaveIn => &sounds.crumble,
                        Spell::Rally => &sounds.horn,
                        Spell::Hellmouth => &sounds.blast,
                        Spell::Imp | Spell::Frenzy | Spell::Raise => &sounds.cast,
                    },
                    volume,
                );
                if *level == 3 {
                    emit(&sounds.execute, 0.7);
                }
            }
            Event::Sprung { at, .. } => emit(&sounds.execute, 0.6 * near(tile(*at))),
            Event::Rose { pos, .. } | Event::Arrived { pos, .. } => {
                emit(&sounds.cast, 0.2 + 0.3 * near(*pos))
            }
            Event::Grabbed(_) => emit(&sounds.swing, 0.4),
            Event::Dropped { pos, .. } => emit(&sounds.thud, 0.5 * near(*pos)),
            Event::Slapped { .. } => emit(&sounds.slap, 0.6),
            Event::Levelled { pos, .. } => emit(&sounds.perfect, 0.4 * near(*pos)),
            Event::Banked { pos, .. } => emit(&sounds.pickup, 0.3 * near(*pos)),
            Event::Learned(_) => emit(&sounds.treasure, 0.5),
            Event::Say("wave" | "lord", _) => emit(&sounds.horn, 0.6),
            Event::Say("no_gold" | "no_mana", _) => emit(&sounds.click, 0.5),
            Event::Ended(o) => {
                emit(if *o == Outcome::Won { &sounds.level } else { &sounds.death }, 0.9);
            }
            _ => {}
        }
    }
}

fn burst(s: &Sounds, kind: DamageKind) -> &Handle<AudioSource> {
    match kind {
        DamageKind::Cold => &s.frost,
        DamageKind::Storm => &s.zap,
        DamageKind::Fire | DamageKind::Physical | DamageKind::Venom => &s.blast,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_sounds_are_valid_wav_files() {
        let s = wav(0.1, &mut |t, _| tone(t, 440.0));
        assert_eq!(&s.bytes[..4], b"RIFF");
        assert_eq!(s.bytes.len(), 44 + 3200 * 2);
    }
}
