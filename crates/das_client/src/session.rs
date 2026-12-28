//! Owns the connection, and the server too when the game is local.

use crate::{Screen, input::Intent, options::Options, settings::Settings};
use bevy::prelude::*;
use das_net::{ClientEvent, DEFAULT_PORT, GameClient, GameServer, LinkState};
use das_rules::ContentDb;
use das_sim::{
    Command as GameCommand, HeroView, RunConfig, RunSummary, SimEvent,
    bot::{Bot, BotSkill},
    motor::MotorEvent,
};
use das_worldgen::Floor;
use std::{
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hasher},
    net::SocketAddr,
    sync::Arc,
};

const LOCAL_ID: u64 = 1;
const HOP: std::time::Duration = std::time::Duration::ZERO;

#[derive(Resource, Clone)]
pub struct Content(pub Arc<ContentDb>);

impl std::ops::Deref for Content {
    type Target = ContentDb;
    fn deref(&self) -> &ContentDb {
        &self.0
    }
}

/// How to start playing.
#[derive(Message, Debug, Clone)]
pub enum Start {
    Solo { class: u16 },
    Host { class: u16 },
    Join { class: u16, address: SocketAddr },
}

/// Leaves the game for the menu, with a reason to show if it was not by choice.
#[derive(Message, Debug, Clone)]
pub struct Leave(pub Option<String>);

/// Something for the presentation layer to react to.
#[derive(Message, Debug, Clone)]
pub enum GameEvent {
    Sim(SimEvent),
    /// The local hero did something, before the server has confirmed it.
    Predicted(MotorEvent),
    FloorReady,
    WallBroken(IVec2),
    SheetChanged,
    RunOver(RunSummary),
    Resumed,
}

#[derive(Resource)]
pub struct Session {
    pub client: GameClient,
    server: Option<GameServer>,
    pub hosting: bool,
    pub paused: bool,
    pub summary: Option<RunSummary>,
    bot: Option<Bot>,
}

impl Session {
    pub fn me(&self) -> Option<&HeroView> {
        self.client.latest()?.me.as_ref()
    }

    pub fn floor(&self) -> Option<&Floor> {
        self.client.floor.as_ref()
    }

    /// Where the local hero is drawn.
    pub fn hero_pos(&self) -> Vec2 {
        self.client.predictor.display_pos()
    }

    pub fn is_solo(&self) -> bool {
        self.server.is_some() && !self.hosting
    }

    pub fn command(&mut self, c: GameCommand) {
        self.client.command(c);
    }
}

pub fn plugin(app: &mut App) {
    app.add_message::<Start>()
        .add_message::<Leave>()
        .add_message::<GameEvent>()
        .add_systems(Startup, start_from_options)
        .add_systems(PreUpdate, pump.run_if(resource_exists::<Session>))
        .add_systems(FixedUpdate, play_tick.run_if(resource_exists::<Session>))
        .add_systems(PostUpdate, flush.run_if(resource_exists::<Session>))
        .add_systems(Update, (begin, leave).chain());
}

fn start_from_options(options: Res<Options>, mut start: MessageWriter<Start>) {
    if let Some(address) = options.connect {
        start.write(Start::Join { class: options.class, address });
    } else if options.autoplay && !options.keeper {
        start.write(Start::Solo { class: options.class });
    }
}

fn begin(
    mut commands: Commands,
    mut starts: MessageReader<Start>,
    mut leaves: MessageWriter<Leave>,
    mut next: ResMut<NextState<Screen>>,
    content: Res<Content>,
    settings: Res<Settings>,
    options: Res<Options>,
) {
    let Some(start) = starts.read().last() else { return };
    let db = content.0.clone();
    let seed = options.seed.unwrap_or_else(|| RandomState::new().build_hasher().finish());
    let config = RunConfig { seed, difficulty: settings.difficulty };
    // Sent to a particular floor, the bot makes for its end instead of exploring.
    let skill = BotSkill { thorough: options.floor.is_none(), ..BotSkill::EXPERT };
    let bot = options.autoplay.then(|| Bot::new(skill, seed));
    let local = |class: u16, open: bool| -> std::io::Result<Session> {
        let mut server = GameServer::new(db.clone(), config);
        if let Some(floor) = options.floor {
            server.sim.skip_to(floor);
        }
        if open {
            server.listen(DEFAULT_PORT)?;
        }
        let net = server.connect_local(LOCAL_ID);
        let client = GameClient::local(db.clone(), net, settings.token, class);
        Ok(Session { client, server: Some(server), hosting: open, paused: false, summary: None, bot: None })
    };
    let result = match start {
        Start::Solo { class } => local(*class, false),
        Start::Host { class } => local(*class, true),
        Start::Join { class, address } => GameClient::connect(db.clone(), *address, settings.token, *class)
            .map(|client| Session {
                client,
                server: None,
                hosting: false,
                paused: false,
                summary: None,
                bot: None,
            }),
    };
    match result {
        Ok(mut session) => {
            session.bot = bot;
            commands.insert_resource(session);
            next.set(Screen::Game);
        }
        Err(e) => {
            leaves.write(Leave(Some(format!("Could not start: {e}"))));
        }
    }
}

fn leave(
    mut commands: Commands,
    mut leaves: MessageReader<Leave>,
    session: Option<ResMut<Session>>,
    mut next: ResMut<NextState<Screen>>,
) {
    if leaves.read().last().is_none() {
        return;
    }
    if let Some(mut s) = session {
        s.client.disconnect();
        if let Some(server) = &mut s.server {
            server.shut_down();
        }
        commands.remove_resource::<Session>();
    }
    next.set(Screen::Menu);
}

/// Moves packets and turns what arrived into messages.
fn pump(
    time: Res<Time<Real>>,
    mut session: ResMut<Session>,
    mut events: MessageWriter<GameEvent>,
    mut leaves: MessageWriter<Leave>,
) {
    let s = &mut *session;
    let dt = time.delta();
    if let Some(server) = &mut s.server {
        server.paused = s.paused;
        server.update(dt);
        server.pump_local(LOCAL_ID, s.client.net_mut());
    }
    s.client.receive(if s.paused { HOP } else { dt });
    for e in s.client.drain_events() {
        events.write(match e {
            ClientEvent::Welcomed { resumed } => {
                if !resumed {
                    continue;
                }
                GameEvent::Resumed
            }
            ClientEvent::FloorReady => {
                s.summary = None;
                GameEvent::FloorReady
            }
            ClientEvent::SheetChanged => GameEvent::SheetChanged,
            ClientEvent::WallBroken(t) => GameEvent::WallBroken(t),
            ClientEvent::RunOver(r) => {
                s.summary = Some(r.clone());
                GameEvent::RunOver(r)
            }
            ClientEvent::Game(e) => GameEvent::Sim(e),
        });
    }
    if let LinkState::Closed(why) = s.client.state() {
        leaves.write(Leave(Some(why.clone())));
    }
}

/// One tick of play: sample input, predict, send.
fn play_tick(
    mut session: ResMut<Session>,
    mut intent: ResMut<Intent>,
    options: Res<Options>,
    content: Res<Content>,
    mut events: MessageWriter<GameEvent>,
    mut ticks: Local<u32>,
) {
    let s = &mut *session;
    if s.paused {
        return;
    }
    let mut input = intent.take();
    // When capturing a menu, its choices are left on the table.
    let manage = options.menu.is_none();
    if let Some(bot) = &mut s.bot
        && let (Some(snap), Some(floor)) = (s.client.latest(), s.client.floor.as_ref())
    {
        *ticks += 1;
        let f = bot.think(&content, floor, snap);
        input = (f.movement(), f.aim(), f.buttons);
        if manage
            && ticks.is_multiple_of(30)
            && let Some(sheet) = &s.client.sheet
            && let Some(c) = bot.manage(&content, snap, sheet)
        {
            s.client.command(c);
        }
    }
    for e in s.client.play(input.0, input.1, input.2) {
        events.write(GameEvent::Predicted(e));
    }
}

fn flush(mut session: ResMut<Session>) {
    let s = &mut *session;
    s.client.flush();
    if let Some(server) = &mut s.server {
        server.pump_local(LOCAL_ID, s.client.net_mut());
    }
}

impl Session {
    pub fn db_ability(&self, id: u16) -> das_rules::effects::Shape {
        self.client.db().ability(id).shape
    }
}
