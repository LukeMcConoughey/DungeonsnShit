//! Whole sessions over a simulated network.

use das_net::{ClientEvent, GameClient, GameServer, LinkState};
use das_rules::{ContentDb, Pcg32, TICK_DT};
use das_sim::{
    EntityKind, RunConfig,
    bot::{Bot, BotSkill},
};
use glam::Vec2;
use std::{collections::VecDeque, sync::Arc, time::Duration};

const TICK: Duration = Duration::from_nanos(1_000_000_000 / 60);

fn db() -> Arc<ContentDb> {
    Arc::new(ContentDb::embedded().unwrap_or_else(|e| panic!("{e}")))
}

/// Delays, reorders and drops packets.
struct BadWire {
    rng: Pcg32,
    loss: f32,
    delay: u32,
    jitter: u32,
    queue: VecDeque<(u32, Vec<u8>)>,
}

impl BadWire {
    fn new(seed: u64, loss: f32, delay: u32, jitter: u32) -> Self {
        Self { rng: Pcg32::new(seed, 3), loss, delay, jitter, queue: VecDeque::new() }
    }

    fn send(&mut self, now: u32, packets: Vec<Vec<u8>>) {
        for p in packets {
            if !self.rng.chance(self.loss) {
                self.queue.push_back((now + self.delay + self.rng.below(self.jitter + 1), p));
            }
        }
    }

    fn arrivals(&mut self, now: u32) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        self.queue.retain(|(at, p)| {
            if *at <= now {
                out.push(p.clone());
            }
            *at > now
        });
        out
    }
}

struct Peer {
    id: u64,
    client: GameClient,
    up: BadWire,
    down: BadWire,
}

impl Peer {
    fn join(
        server: &mut GameServer,
        id: u64,
        token: u64,
        class: u16,
        loss: f32,
        delay: u32,
        jitter: u32,
    ) -> Self {
        server.net_mut().add_connection(id);
        Self {
            id,
            client: GameClient::detached(db(), token, class),
            up: BadWire::new(id, loss, delay, jitter),
            down: BadWire::new(id + 100, loss, delay, jitter),
        }
    }

    fn exchange(&mut self, server: &mut GameServer, now: u32) {
        self.up.send(now, self.client.net_mut().get_packets_to_send());
        for p in self.up.arrivals(now) {
            server.net_mut().process_packet_from(&p, self.id).expect("connected");
        }
        self.down.send(now, server.net_mut().get_packets_to_send(self.id).expect("connected"));
        for p in self.down.arrivals(now) {
            self.client.net_mut().process_packet(&p);
        }
        self.client.receive(TICK);
    }
}

#[test]
fn prediction_matches_the_server_on_a_bad_connection() {
    let mut server = GameServer::new(db(), RunConfig { seed: 11, difficulty: 0 });
    // 8% loss, about 130 ms round trip with 50 ms of jitter.
    let mut peer = Peer::join(&mut server, 1, 777, 0, 0.08, 3, 3);
    let mut travelled = 0.0;
    let mut last = None;
    for now in 0..60 * 12 {
        server.update(TICK);
        peer.exchange(&mut server, now);
        // Circles, with a dodge now and then. No enemies near the start.
        let dir = Vec2::from_angle(now as f32 * 0.05);
        let buttons = if now % 90 == 0 { das_sim::Buttons::DODGE } else { 0 };
        peer.client.play(dir, dir * 3.0, buttons);
        let pos = peer.client.predictor.motor.pos;
        travelled += last.map_or(0.0, |l: Vec2| l.distance(pos));
        last = Some(pos);
    }
    assert_eq!(*peer.client.state(), LinkState::Playing);
    assert!(travelled > 25.0, "only moved {travelled}");
    let p = &peer.client.predictor;
    // Same code, same inputs: the server agrees to within rounding.
    assert!(p.worst_correction < 0.05, "corrected by {} ({} times)", p.worst_correction, p.corrections);
}

#[test]
fn a_party_plays_together_through_packet_loss() {
    let db = db();
    let mut server = GameServer::new(db.clone(), RunConfig { seed: 5, difficulty: 0 });
    let mut peers: Vec<Peer> =
        (0..3).map(|i| Peer::join(&mut server, i + 1, 1000 + i, i as u16, 0.05, 2, 2)).collect();
    let mut bots: Vec<Bot> = (0..3).map(|i| Bot::new(BotSkill::EXPERT, i)).collect();
    let mut kills = 0;
    for now in 0..60 * 45 {
        server.update(TICK);
        for (peer, bot) in peers.iter_mut().zip(&mut bots) {
            peer.exchange(&mut server, now);
            for e in peer.client.drain_events() {
                if let ClientEvent::Game(das_sim::SimEvent::Died { .. }) = e {
                    kills += 1;
                }
            }
            let input = match (peer.client.latest(), &peer.client.floor) {
                (Some(snap), Some(floor)) => bot.think(&db, floor, snap),
                _ => Default::default(),
            };
            peer.client.play(input.movement(), input.aim(), input.buttons);
        }
    }
    assert!(kills > 10, "the party only killed {kills}");
    for p in &peers {
        assert_eq!(*p.client.state(), LinkState::Playing);
        let snap = p.client.latest().expect("has snapshots");
        let heroes = snap.entities.iter().filter(|e| matches!(e.kind, EntityKind::Hero { .. })).count();
        assert_eq!(heroes, 3, "everyone sees the whole party");
        let kbps = p.client.bytes_per_second() * 8.0 / 1000.0;
        assert!(kbps < 256.0, "{kbps:.0} kbit/s is over budget");
        println!("{kbps:.0} kbit/s down");
    }
}

#[test]
fn a_dropped_player_gets_their_hero_back() {
    let mut server = GameServer::new(db(), RunConfig { seed: 3, difficulty: 0 });
    let mut peer = Peer::join(&mut server, 1, 42, 0, 0.0, 1, 0);
    for now in 0..120 {
        server.update(TICK);
        peer.exchange(&mut server, now);
        peer.client.play(Vec2::X, Vec2::X, 0);
    }
    let first = peer.client.player;
    let place = server.sim.snapshot_for(first.expect("welcomed")).me.expect("hero").motor.pos;
    server.net_mut().remove_connection(1);
    for _ in 0..120 {
        server.update(TICK);
    }
    // A stranger gets a new hero. The right token gets the old one.
    let mut stranger = Peer::join(&mut server, 2, 43, 1, 0.0, 1, 0);
    let mut back = Peer::join(&mut server, 3, 42, 0, 0.0, 1, 0);
    let mut resumed = false;
    for now in 0..60 {
        server.update(TICK);
        stranger.exchange(&mut server, now);
        back.exchange(&mut server, now);
        resumed |=
            back.client.drain_events().iter().any(|e| matches!(e, ClientEvent::Welcomed { resumed: true }));
        stranger.client.play(Vec2::ZERO, Vec2::X, 0);
        back.client.play(Vec2::ZERO, Vec2::X, 0);
    }
    assert!(resumed);
    assert_eq!(back.client.player, first);
    assert_ne!(stranger.client.player, first);
    assert!(back.client.predictor.motor.pos.distance(place) < 0.5);
}

#[test]
fn joins_over_a_real_socket() {
    let db = db();
    let mut server = GameServer::new(db.clone(), RunConfig { seed: 9, difficulty: 0 });
    let addr = server.listen(0).expect("free port");
    let target = (std::net::Ipv4Addr::LOCALHOST, addr.port()).into();
    let mut client = GameClient::connect(db, target, 5, 1).expect("socket");
    for _ in 0..200 {
        server.update(TICK);
        client.receive(TICK);
        client.play(Vec2::X, Vec2::X, 0);
        client.flush();
        std::thread::sleep(Duration::from_millis(2));
        if client.latest().is_some_and(|s| s.me.is_some()) {
            return;
        }
    }
    panic!("never got a snapshot: {:?}", client.state());
}

#[test]
fn flooding_inputs_does_not_speed_anyone_up() {
    let mut server = GameServer::new(db(), RunConfig { seed: 3, difficulty: 0 });
    server.sim.add_player(9, 0);
    let start = server.sim.snapshot_for(9).me.expect("hero");
    let mut seq = 0;
    let ticks = 90;
    for _ in 0..ticks {
        for _ in 0..5 {
            seq += 1;
            server.sim.push_input(9, das_sim::InputFrame::new(seq, Vec2::X, Vec2::X, 0));
        }
        server.sim.step();
    }
    let end = server.sim.snapshot_for(9).me.expect("hero");
    let fair = start.params.speed * (ticks as f32 + 12.0) * TICK_DT;
    assert!(end.motor.pos.distance(start.motor.pos) <= fair + 0.1);
}
