//! The play diary: opt-in, local, and readable. One JSON object per line in
//! the player's own data folder. Nothing here touches the network.
//! `das-tools telemetry DIR` turns a folder of diaries into a balance report.

use crate::{
    Screen,
    session::{Content, GameEvent, Session},
    settings::{Settings, data_dir},
};
use bevy::prelude::*;
use das_sim::SimEvent;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Resource, Default)]
pub struct Diary {
    enabled: bool,
    file: Option<BufWriter<File>>,
}

impl Diary {
    /// Notes are written even when the diary is off: typing one is consent.
    pub fn feedback(&mut self, text: &str) {
        let text = text.trim();
        if !text.is_empty() {
            self.write("feedback", json!({ "text": text }));
        }
    }

    fn record(&mut self, event: &str, data: Value) {
        if self.enabled {
            self.write(event, data);
        }
    }

    fn write(&mut self, event: &str, mut data: Value) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        if self.file.is_none() {
            let dir = data_dir().join("telemetry");
            let path = dir.join(format!("{now}.jsonl"));
            match fs::create_dir_all(&dir).and_then(|()| File::create(&path)) {
                Ok(f) => self.file = Some(BufWriter::new(f)),
                Err(e) => {
                    warn!("could not open the play diary: {e}");
                    self.enabled = false;
                    return;
                }
            }
        }
        data["event"] = event.into();
        data["time"] = now.into();
        if let Some(f) = &mut self.file
            && let Err(e) = writeln!(f, "{data}").and_then(|()| f.flush())
        {
            warn!("could not write to the play diary: {e}");
            self.enabled = false;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Diary>().add_systems(
        Update,
        (
            |settings: Res<Settings>, mut diary: ResMut<Diary>| {
                if settings.is_changed() {
                    diary.enabled = settings.telemetry;
                }
            },
            (note, frame_times).run_if(in_state(Screen::Game).and_then(resource_exists::<Session>)),
        )
            .chain(),
    );
}

fn note(
    mut events: MessageReader<GameEvent>,
    mut diary: ResMut<Diary>,
    session: Res<Session>,
    content: Res<Content>,
    settings: Res<Settings>,
) {
    let me = session.client.player;
    for e in events.read() {
        match e {
            GameEvent::FloorReady => {
                let depth = session.floor().map_or(0, |f| f.depth);
                let class = session
                    .client
                    .sheet
                    .as_ref()
                    .map_or("", |s| &content.archetypes[s.archetype as usize].id);
                let event = if depth <= 1 { "run_start" } else { "floor" };
                diary.record(
                    event,
                    json!({ "depth": depth, "class": class, "difficulty": settings.difficulty }),
                );
            }
            GameEvent::RunOver(r) => {
                let result = format!("{:?}", r.phase).to_lowercase();
                diary.record(
                    "run_end",
                    json!({ "result": result, "depth": r.depth, "killer": r.killer, "seconds": r.seconds, "kills": r.kills, "level": r.level }),
                );
            }
            GameEvent::Sim(SimEvent::BoonChosen { player, boon }) if Some(*player) == me => {
                diary.record("boon", json!({ "name": content.boons[*boon as usize].name }));
            }
            GameEvent::Sim(SimEvent::Equipped { player, legendary: Some(l), .. }) if Some(*player) == me => {
                diary.record("legendary", json!({ "name": content.legendaries[*l as usize].name }));
            }
            _ => {}
        }
    }
}

/// The 95th percentile frame time every half minute.
fn frame_times(
    time: Res<Time<Real>>,
    mut diary: ResMut<Diary>,
    mut frames: Local<Vec<f32>>,
    mut since: Local<f32>,
) {
    if !diary.enabled {
        return;
    }
    frames.push(time.delta_secs() * 1000.0);
    *since += time.delta_secs();
    if *since > 30.0 {
        frames.sort_by(f32::total_cmp);
        let p95 = frames[frames.len() * 95 / 100];
        diary.record("performance", json!({ "frame_ms": p95 }));
        frames.clear();
        *since = 0.0;
    }
}
