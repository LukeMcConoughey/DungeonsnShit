//! The client's half of a session.

use crate::{
    delta::{History, SnapshotPacket, apply},
    predict::Predictor,
    protocol::*,
};
use das_rules::{ContentDb, TICK_HZ};
use das_sim::{
    Command, EntitySnap, HeroSheet, InputFrame, PlayerId, RunSummary, SimEvent, Snapshot, motor::MotorEvent,
};
use das_worldgen::{Floor, Tile, generate};
use glam::{IVec2, Vec2};
use renet::RenetClient;
use renet_netcode::{ClientAuthentication, NetcodeClientTransport};
use std::{
    io,
    net::{SocketAddr, UdpSocket},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Interpolation delay, in ticks. Two snapshots plus a little slack locally.
const LOCAL_DELAY: f32 = 3.0;
/// Remote play tolerates one lost snapshot without a hitch.
const REMOTE_DELAY: f32 = 6.0;

#[derive(Debug, Clone, PartialEq)]
pub enum LinkState {
    Connecting,
    Playing,
    /// Ended, with a reason a person can read.
    Closed(String),
}

#[derive(Debug, Clone)]
pub enum ClientEvent {
    Welcomed { resumed: bool },
    FloorReady,
    SheetChanged,
    WallBroken(IVec2),
    RunOver(RunSummary),
    Game(SimEvent),
}

pub struct GameClient {
    db: Arc<ContentDb>,
    net: RenetClient,
    transport: Option<NetcodeClientTransport>,
    state: LinkState,
    greeted: bool,
    hello: ClientMessage,
    pub player: Option<PlayerId>,
    pub floor: Option<Floor>,
    pub sheet: Option<HeroSheet>,
    pub predictor: Predictor,
    snapshots: History,
    /// Estimated server clock, in ticks.
    server_time: f32,
    delay: f32,
    seq: u32,
    events: Vec<ClientEvent>,
}

impl GameClient {
    fn with_net(db: Arc<ContentDb>, net: RenetClient, token: u64, archetype: u16, delay: f32) -> Self {
        let hello = ClientMessage::Hello { token, content: db.fingerprint, archetype };
        Self {
            db,
            net,
            transport: None,
            state: LinkState::Connecting,
            greeted: false,
            hello,
            player: None,
            floor: None,
            sheet: None,
            predictor: Predictor::default(),
            snapshots: History::default(),
            server_time: 0.0,
            delay,
            seq: 0,
            events: Vec::new(),
        }
    }

    /// Wraps a client made by [`crate::GameServer::connect_local`].
    #[must_use]
    pub fn local(db: Arc<ContentDb>, net: RenetClient, token: u64, archetype: u16) -> Self {
        Self::with_net(db, net, token, archetype, LOCAL_DELAY)
    }

    /// A client whose packets the caller carries. For tests.
    #[must_use]
    pub fn detached(db: Arc<ContentDb>, token: u64, archetype: u16) -> Self {
        let mut net = RenetClient::new(connection_config());
        net.set_connected();
        Self::with_net(db, net, token, archetype, REMOTE_DELAY)
    }

    /// Connects over UDP. `token` identifies the player across reconnects.
    pub fn connect(db: Arc<ContentDb>, server: SocketAddr, token: u64, archetype: u16) -> io::Result<Self> {
        let bind = if server.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
        let socket = UdpSocket::bind(bind)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let authentication = ClientAuthentication::Unsecure {
            protocol_id: PROTOCOL_ID,
            // Fresh per connection, so a quick reconnect never collides with
            // the old one that has not timed out yet.
            client_id: now.as_nanos() as u64 ^ token.rotate_left(17),
            server_addr: server,
            user_data: None,
        };
        let transport = NetcodeClientTransport::new(now, authentication, socket)
            .map_err(|e| io::Error::other(e.to_string()))?;
        let mut client =
            Self::with_net(db, RenetClient::new(connection_config()), token, archetype, REMOTE_DELAY);
        client.transport = Some(transport);
        Ok(client)
    }

    #[must_use]
    pub fn db(&self) -> &ContentDb {
        &self.db
    }

    #[must_use]
    pub fn state(&self) -> &LinkState {
        &self.state
    }

    pub fn net_mut(&mut self) -> &mut RenetClient {
        &mut self.net
    }

    /// Round-trip time in milliseconds.
    #[must_use]
    pub fn ping(&self) -> f64 {
        self.net.rtt() * 1000.0
    }

    #[must_use]
    pub fn packet_loss(&self) -> f64 {
        self.net.packet_loss()
    }

    #[must_use]
    pub fn bytes_per_second(&self) -> f64 {
        self.net.bytes_received_per_sec()
    }

    /// Reads everything that has arrived and advances the clocks.
    pub fn receive(&mut self, dt: Duration) {
        self.net.update(dt);
        if let Some(t) = &mut self.transport
            && let Err(e) = t.update(dt, &mut self.net)
            && !matches!(self.state, LinkState::Closed(_))
        {
            self.state = LinkState::Closed(format!("Lost the connection: {e}"));
        }
        if self.net.is_disconnected() && !matches!(self.state, LinkState::Closed(_)) {
            self.state = LinkState::Closed("The server closed the connection.".into());
        }
        if self.net.is_connected() && !self.greeted {
            self.greeted = true;
            self.net.send_message(RELIABLE, encode(&self.hello));
        }
        self.server_time += dt.as_secs_f32() * TICK_HZ as f32;
        self.predictor.decay(dt.as_secs_f32());
        while let Some(bytes) = self.net.receive_message(RELIABLE) {
            match decode(&bytes) {
                Ok(message) => self.handle(message),
                Err(e) => {
                    self.state = LinkState::Closed(format!("The server sent something unreadable ({e})."))
                }
            }
        }
        while let Some(bytes) = self.net.receive_message(FAST) {
            if let Ok(packet) = decode::<SnapshotPacket>(&bytes) {
                self.accept_snapshot(packet);
            }
        }
    }

    fn handle(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::Welcome { player, resumed } => {
                self.player = Some(player);
                self.state = LinkState::Playing;
                self.events.push(ClientEvent::Welcomed { resumed });
            }
            ServerMessage::Refused(why) => {
                self.state = LinkState::Closed(format!("Could not join: {why}."));
                self.net.disconnect();
            }
            ServerMessage::Floor { seed, depth, checksum, broken } => {
                let mut floor = generate(&self.db.biomes[0], seed, depth);
                for tile in broken {
                    floor.map.set(tile, Tile::Floor);
                }
                if floor.checksum() != checksum {
                    self.state = LinkState::Closed("This version builds a different dungeon.".into());
                    return;
                }
                self.floor = Some(floor);
                self.predictor.reset();
                self.snapshots.clear();
                self.events.push(ClientEvent::FloorReady);
            }
            ServerMessage::Sheet(sheet) => {
                self.sheet = Some(*sheet);
                self.events.push(ClientEvent::SheetChanged);
            }
            ServerMessage::Events(events) => {
                for e in events {
                    if let SimEvent::WallBroken { tile } = e {
                        if let Some(f) = &mut self.floor {
                            f.map.set(tile, Tile::Floor);
                        }
                        self.events.push(ClientEvent::WallBroken(tile));
                    } else {
                        self.events.push(ClientEvent::Game(e));
                    }
                }
            }
            ServerMessage::RunOver(s) => self.events.push(ClientEvent::RunOver(s)),
        }
    }

    fn accept_snapshot(&mut self, packet: SnapshotPacket) {
        let Some(floor) = &self.floor else { return };
        // Late, repeated, or about a floor we are not on.
        if floor.depth != packet.depth || self.snapshots.latest().is_some_and(|s| s.tick >= packet.tick) {
            return;
        }
        let Some(snap) = apply(&self.snapshots, &packet) else { return };
        self.events.extend(packet.events.into_iter().map(ClientEvent::Game));
        if let Some(me) = &snap.me {
            self.predictor.reconcile(me, &self.db, &floor.map);
        }
        let error = snap.tick as f32 - self.server_time;
        if error.abs() > 20.0 {
            self.server_time = snap.tick as f32;
        } else {
            self.server_time += error * 0.1;
        }
        self.snapshots.push(snap);
    }

    /// Predicts one tick of input and queues it for the server.
    pub fn play(&mut self, movement: Vec2, aim: Vec2, buttons: u8) -> Vec<MotorEvent> {
        let mut out = Vec::new();
        let Some(floor) = &self.floor else { return out };
        if self.state != LinkState::Playing || !self.predictor.ready() {
            // Nothing to steer yet, but keep acknowledging snapshots.
            self.send_inputs();
            return out;
        }
        self.seq += 1;
        let input = InputFrame::new(self.seq, movement, aim, buttons);
        self.predictor.step(input, &self.db, &floor.map, &mut out);
        self.send_inputs();
        out
    }

    fn send_inputs(&mut self) {
        let mut inputs: Vec<InputFrame> =
            self.predictor.unconfirmed().rev().take(INPUT_REDUNDANCY).copied().collect();
        inputs.reverse();
        let packet = InputPacket { have: self.snapshots.latest().map(|s| s.tick), inputs };
        self.net.send_message(FAST, encode(&packet));
    }

    pub fn command(&mut self, command: Command) {
        self.net.send_message(RELIABLE, encode(&ClientMessage::Command(command)));
    }

    /// Pushes queued packets out of the socket.
    pub fn flush(&mut self) {
        if let Some(t) = &mut self.transport
            && self.net.is_connected()
            && let Err(e) = t.send_packets(&mut self.net)
        {
            self.state = LinkState::Closed(format!("Lost the connection: {e}"));
        }
    }

    pub fn disconnect(&mut self) {
        if let Some(t) = &mut self.transport {
            t.disconnect();
        }
        self.net.disconnect();
    }

    pub fn drain_events(&mut self) -> Vec<ClientEvent> {
        std::mem::take(&mut self.events)
    }

    #[must_use]
    pub fn latest(&self) -> Option<&Snapshot> {
        self.snapshots.latest()
    }

    /// Remote entities at the smooth, slightly delayed display time.
    pub fn interpolated(&self, mut each: impl FnMut(&EntitySnap, Vec2, Vec2)) {
        let time = self.server_time - self.delay;
        let mut after = None;
        let mut before = None;
        for s in self.snapshots.iter().rev() {
            if s.tick as f32 <= time {
                before = Some(s);
                break;
            }
            after = Some(s);
        }
        let Some(to) = after.or(before) else { return };
        let from = before.unwrap_or(to);
        let span = (to.tick - from.tick) as f32;
        let t = if span > 0.0 { ((time - from.tick as f32) / span).clamp(0.0, 1.0) } else { 1.0 };
        let mut i = 0;
        for e in &to.entities {
            while i < from.entities.len() && from.entities[i].id < e.id {
                i += 1;
            }
            let (mut pos, mut dir) = (e.pos(), e.direction());
            if let Some(old) = from.entities.get(i).filter(|o| o.id == e.id) {
                // A jump this large is a teleport, not motion.
                if old.pos().distance(pos) < 3.0 {
                    pos = old.pos().lerp(pos, t);
                }
                dir = old.direction().lerp(dir, t).normalize_or(dir);
            }
            each(e, pos, dir);
        }
    }
}
