//! Session handling around the authoritative simulation.

use crate::{
    delta::{History, diff},
    protocol::*,
};
use das_rules::{ContentDb, TICK_DT, TICK_HZ};
use das_sim::{PlayerId, RunConfig, RunPhase, SimEvent, Simulation, snapshot::SIGHT};
use renet::{ClientId, RenetClient, RenetServer, ServerEvent};
use renet_netcode::{NetcodeServerTransport, ServerAuthentication, ServerConfig};
use std::{
    collections::HashMap,
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// How long a dropped player's hero waits for them.
const RECONNECT_WINDOW: u32 = TICK_HZ * 120;
/// After a stall, catch up at most this many ticks and let the rest go.
const MAX_CATCH_UP: u32 = 8;

struct Client {
    player: PlayerId,
    history: History,
    /// Newest snapshot the client says it has.
    acked: Option<u32>,
    sheet_version: u32,
    /// Decorative events waiting for the next snapshot.
    pending_events: Vec<SimEvent>,
}

/// A player known to this session, connected or not.
struct Seat {
    token: u64,
    player: PlayerId,
    connection: Option<ClientId>,
    left_at: u32,
}

pub struct GameServer {
    pub sim: Simulation,
    net: RenetServer,
    transport: Option<NetcodeServerTransport>,
    clients: HashMap<ClientId, Client>,
    seats: Vec<Seat>,
    content: u64,
    accumulator: f32,
    next_player: PlayerId,
    announced_floor: (u64, u32),
    announced_end: bool,
    /// Single-player only. Ignored while more than one person is connected.
    pub paused: bool,
}

impl GameServer {
    #[must_use]
    pub fn new(db: Arc<ContentDb>, config: RunConfig) -> Self {
        let content = db.fingerprint;
        let sim = Simulation::new(db, config);
        Self {
            sim,
            net: RenetServer::new(connection_config()),
            transport: None,
            clients: HashMap::new(),
            seats: Vec::new(),
            content,
            accumulator: 0.0,
            next_player: 1,
            announced_floor: (config.seed, 1),
            announced_end: false,
            paused: false,
        }
    }

    /// Opens a UDP port for remote players.
    ///
    /// Connections are not encrypted or authenticated yet: anyone who can
    /// reach the port can join. ADR 0003 covers the move to signed tokens.
    pub fn listen(&mut self, port: u16) -> io::Result<SocketAddr> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        let addr = socket.local_addr()?;
        let config = ServerConfig {
            current_time: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default(),
            max_clients: MAX_PLAYERS * 2,
            protocol_id: PROTOCOL_ID,
            public_addresses: vec![addr],
            authentication: ServerAuthentication::Unsecure,
        };
        self.transport = Some(NetcodeServerTransport::new(config, socket)?);
        Ok(addr)
    }

    /// Creates a client joined through memory instead of a socket.
    pub fn connect_local(&mut self, id: ClientId) -> RenetClient {
        self.net.new_local_client(id)
    }

    /// Moves packets between the server and a local client.
    pub fn pump_local(&mut self, id: ClientId, client: &mut RenetClient) {
        // An unknown id means the client was refused; it will notice.
        let _ = self.net.process_local_client(id, client);
    }

    /// Raw access for tests that put a bad network in between.
    pub fn net_mut(&mut self) -> &mut RenetServer {
        &mut self.net
    }

    #[must_use]
    pub fn player_count(&self) -> usize {
        self.clients.len()
    }

    /// Receives, simulates and sends. Call as often as you like.
    pub fn update(&mut self, dt: Duration) {
        self.net.update(dt);
        if let Some(t) = &mut self.transport
            && let Err(e) = t.update(dt, &mut self.net)
        {
            eprintln!("network receive: {e}");
        }
        self.receive();
        self.accumulator += dt.as_secs_f32();
        if self.paused && self.clients.len() <= 1 {
            self.accumulator = 0.0;
        }
        let mut ticks = 0;
        while self.accumulator >= TICK_DT {
            self.accumulator -= TICK_DT;
            ticks += 1;
            if ticks > MAX_CATCH_UP {
                self.accumulator = 0.0;
                break;
            }
            self.tick();
        }
        if let Some(t) = &mut self.transport {
            t.send_packets(&mut self.net);
        }
    }

    /// Exactly one simulation step plus whatever it causes to be sent.
    pub fn tick(&mut self) {
        self.sim.step();
        self.expire_seats();
        self.announce();
        self.route_events();
        if self.sim.run().tick.is_multiple_of(SNAPSHOT_INTERVAL) {
            self.send_snapshots();
        }
    }

    pub fn receive(&mut self) {
        while let Some(event) = self.net.get_event() {
            if let ServerEvent::ClientDisconnected { client_id, .. } = event {
                self.drop_client(client_id);
            }
        }
        for id in self.net.clients_id() {
            while let Some(bytes) = self.net.receive_message(id, RELIABLE) {
                match decode(&bytes) {
                    Ok(ClientMessage::Hello { token, content, archetype }) => {
                        self.greet(id, token, content, archetype);
                    }
                    Ok(ClientMessage::Command(c)) => {
                        if let Some(client) = self.clients.get(&id) {
                            self.sim.command(client.player, c);
                        }
                    }
                    // Garbage on a reliable channel is a broken or hostile peer.
                    Err(_) => self.net.disconnect(id),
                }
            }
            while let Some(bytes) = self.net.receive_message(id, FAST) {
                let (Some(client), Ok(packet)) = (self.clients.get_mut(&id), decode::<InputPacket>(&bytes))
                else {
                    continue;
                };
                client.acked = client.acked.max(packet.have);
                for input in packet.inputs.into_iter().take(INPUT_REDUNDANCY) {
                    self.sim.push_input(client.player, input);
                }
            }
        }
    }

    fn greet(&mut self, id: ClientId, token: u64, content: u64, archetype: u16) {
        if self.clients.contains_key(&id) {
            return;
        }
        if content != self.content {
            return self.refuse(id, Refusal::ContentMismatch);
        }
        let seat = self.seats.iter().position(|s| s.token == token);
        if seat.is_none() && self.seats.len() >= MAX_PLAYERS {
            return self.refuse(id, Refusal::Full);
        }
        let (player, resumed) = if let Some(i) = seat {
            if let Some(old) = self.seats[i].connection.take() {
                self.clients.remove(&old);
                self.refuse(old, Refusal::Replaced);
            }
            self.seats[i].connection = Some(id);
            (self.seats[i].player, true)
        } else {
            let player = self.next_player;
            self.next_player += 1;
            self.seats.push(Seat { token, player, connection: Some(id), left_at: 0 });
            (player, false)
        };
        self.sim.add_player(player, archetype);
        self.clients.insert(
            id,
            Client {
                player,
                history: History::default(),
                acked: None,
                sheet_version: 0,
                pending_events: Vec::new(),
            },
        );
        self.send(id, &ServerMessage::Welcome { player, resumed });
        let floor = self.floor_message();
        self.send(id, &floor);
    }

    fn refuse(&mut self, id: ClientId, why: Refusal) {
        // The client leaves by itself on reading this. Cutting the line here
        // could drop the message that explains it.
        self.send(id, &ServerMessage::Refused(why));
    }

    fn drop_client(&mut self, id: ClientId) {
        let Some(client) = self.clients.remove(&id) else { return };
        self.sim.set_connected(client.player, false);
        let now = self.sim.run().tick;
        if let Some(s) = self.seats.iter_mut().find(|s| s.connection == Some(id)) {
            s.connection = None;
            s.left_at = now;
        }
    }

    fn expire_seats(&mut self) {
        let now = self.sim.run().tick;
        let sim = &mut self.sim;
        self.seats.retain(|s| {
            let keep = s.connection.is_some() || now - s.left_at < RECONNECT_WINDOW;
            if !keep {
                sim.remove_player(s.player);
            }
            keep
        });
    }

    fn floor_message(&self) -> ServerMessage {
        let run = self.sim.run();
        ServerMessage::Floor {
            seed: run.config.seed,
            depth: run.depth,
            checksum: self.sim.floor().checksum(),
            broken: self.sim.broken_walls().to_vec(),
        }
    }

    /// Tells everyone about a new floor or the end of the run, once.
    fn announce(&mut self) {
        let run = self.sim.run();
        let floor = (run.config.seed, run.depth);
        let over = run.phase != RunPhase::Delving;
        if floor != self.announced_floor {
            self.announced_floor = floor;
            let message = self.floor_message();
            for id in self.clients.keys().copied().collect::<Vec<_>>() {
                self.send(id, &message);
            }
        }
        if over && !self.announced_end {
            let players: Vec<_> = self.clients.iter().map(|(id, c)| (*id, c.player)).collect();
            for (id, player) in players {
                if let Some(s) = self.sim.summary_for(player) {
                    self.send(id, &ServerMessage::RunOver(s));
                }
            }
        }
        self.announced_end = over;
    }

    fn route_events(&mut self) {
        let events = self.sim.drain_events();
        let mut reliable: HashMap<ClientId, Vec<SimEvent>> = HashMap::new();
        for (id, client) in &mut self.clients {
            for e in &events {
                if e.audience().is_some_and(|p| p != client.player) {
                    continue;
                }
                if e.reliable() {
                    reliable.entry(*id).or_default().push(e.clone());
                } else if client.near(e) {
                    client.pending_events.push(e.clone());
                }
            }
        }
        for (id, events) in reliable {
            self.send(id, &ServerMessage::Events(events));
        }
        let ids: Vec<_> = self.clients.iter().map(|(id, c)| (*id, c.player, c.sheet_version)).collect();
        for (id, player, known) in ids {
            if self.sim.sheet_version(player).is_some_and(|v| v != known)
                && let Some((version, sheet)) = self.sim.sheet_for(player)
            {
                if let Some(c) = self.clients.get_mut(&id) {
                    c.sheet_version = version;
                }
                self.send(id, &ServerMessage::Sheet(Box::new(sheet)));
            }
        }
    }

    fn send_snapshots(&mut self) {
        for (id, client) in &mut self.clients {
            let snap = self.sim.snapshot_for(client.player);
            let base = client.acked.and_then(|t| client.history.get(t));
            let packet = diff(base, &snap, std::mem::take(&mut client.pending_events));
            client.history.push(snap);
            self.net.send_message(*id, FAST, encode(&packet));
        }
    }

    fn send(&mut self, id: ClientId, message: &ServerMessage) {
        self.net.send_message(id, RELIABLE, encode(message));
    }

    /// Says goodbye properly so clients do not have to time out.
    pub fn shut_down(&mut self) {
        if let Some(t) = &mut self.transport {
            t.disconnect_all(&mut self.net);
        }
    }
}

impl Client {
    fn near(&self, e: &SimEvent) -> bool {
        let me = self.history.latest().and_then(|s| s.me.as_ref());
        match (e.position(), me) {
            (Some(p), Some(m)) => p.distance(m.motor.pos) < SIGHT,
            _ => true,
        }
    }
}
