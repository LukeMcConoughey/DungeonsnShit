# Architecture

## The stack, and why

| Choice | Why | What we gave up |
| --- | --- | --- |
| **Rust 2024** | No garbage collector pauses, data races are compile errors, one language from tools to shaders' host code. | Slower full builds. |
| **Bevy 0.20** (ECS, wgpu renderer, UI, audio) | A maintained pure-Rust engine with clustered lights, bloom, fog and shadows ready to use. wgpu runs on DirectX 12, Vulkan and Metal. | Breaking releases every few months. Only `das_client` sees the engine; the simulation uses just `bevy_ecs`. |
| **renet 2 + netcode** | Connection-oriented UDP with reliable and unreliable channels. Small enough to understand. | No built-in replication, which we want to own anyway. |
| **bitcode** | Bit-packed serde, so small packets without hand-written encoders. | Not self-describing. Client and server must match, and we check that at connect. |
| **RON** content | Rust-shaped enums that designers can read and comment. | Less tooling than JSON. |
| **proptest** | Generation and netcode have too many cases to list by hand. | Slightly slower tests. |

Reasoning in full is in the [decision records](adr/).

## Crates

```
das_rules     dice, stats, statuses, items, content files        no engine, no I/O beyond loading
das_worldgen  floors from a seed, collision, pathfinding         depends on rules
das_sim       the authoritative game: combat, AI, loot, runs     adds bevy_ecs
das_keep      the Keeper's game: digging, rooms, minions, waves   depends on rules, no engine
das_net       protocol, server, client, prediction               adds renet
das_art       models and animation clips, packed and posed         no engine
das_forge     sculpts every model and icon from distance fields  depends on art
das_client    window, rendering, input, interface, sound         adds Bevy
das_server    headless dedicated server
das_tools     art forge, balance bots, benchmarks, content check, telemetry reports
```

Dependencies only point upwards in this list. That is what lets the balance tool play hundreds of full
runs in minutes, the server run without a graphics driver, and the renderer be replaced without
touching a rule.

Three rules keep it that way:

1. **`das_sim` never knows where it is running.** Inputs go in; snapshots and events come out. It
   reads no clock, file or socket.
2. **The client never decides anything.** It draws snapshots and predicts its own hero.
3. **Content is data.** A monster, item, boon or spell is an entry in `assets/content`, built from a
   small vocabulary of shapes, statuses and effects.

## One tick

The simulation runs at a fixed 60 Hz on one thread, so the same seed and inputs always replay the
same game. Movement and swing timing (`HeroMotor`) is a pure function, shared by server and client.

```
inputs -> hero motors -> monster AI -> projectiles, zones, charges
       -> cast queue -> hits -> d20 -> damage, statuses, reactions -> more casts (bounded)
       -> deaths, loot, experience -> death saves and rescues -> profiles
```

Attacks go through two queues. A *cast* becomes geometry, geometry becomes *hits*, and a hit can
queue more casts. Chains carry a depth and stop at four, so a room full of oil barrels resolves in a
frame but can never loop forever.

## Networking

**Assumptions:** up to 4 players, one of whom may be the host; up to 200 ms round trip and 10% packet
loss should stay playable; players may be hostile but the server's owner is trusted.

| | |
| --- | --- |
| Client to server | One input a tick. Every packet repeats the last 12, so 200 ms of loss goes unnoticed. |
| Server to client | 30 snapshots a second, compressed against the last one that client acknowledged. |
| Own hero | Predicted immediately with the real motor, then replayed from each confirmed state. |
| Everyone else | Drawn 100 ms in the past, between two known positions. |
| The dungeon | Sent as a seed and a checksum, about 20 bytes. Generation is integer-only and identical everywhere. |
| Gear, boons, results | Reliable channel, only when they change. |
| Disconnects | The seat is held for two minutes. The same player gets the same hero back. |
| Single player | The same server, in process. There is no separate offline code path to rot. |

**Bandwidth budget:** 256 kbit/s per player at most. The tests enforce it.

**Anti-cheat foundations.** Clients send intentions, never results. Speed comes from a per-player
input budget, so flooding inputs buys nothing. Positions, cooldowns, hits, rolls and loot exist only
on the server. A client is told only about things within 24 metres, and about loot only if it is
theirs. Seats are reclaimed with a secret token that other players never see. Content is
fingerprinted at connect. Not yet done: replay auditing, rate-limiting of connections, and accounts.
Netcode currently runs in its unsecure mode, meaning traffic is not encrypted until a login service
exists to hand out keys ([ADR 3](adr/0003-networking.md)).

## Performance budgets

Target: 60 frames a second at 1080p on a mid-range PC, taken as a GTX 1660 or RX 5600 with a six-core
CPU.

| Budget per frame (16.7 ms) | Limit | Measured |
| --- | --- | --- |
| Simulation tick, 4 heroes and 52 awake monsters | 2 ms | 0.017 ms median, 0.045 ms p99 |
| Snapshot encoding, per player | 0.2 ms | 0.005 ms median |
| Client logic: prediction, animation, particles, interface | 4 ms | not yet measured on target hardware |
| GPU at High | 10 ms | **not yet measured on target hardware** |
| Traffic per player | 256 kbit/s | below it in the 3-player loss test |

Simulation figures come from `das-tools bench` on the 4-core build machine, which has no graphics
card. The renderer has therefore only been checked for correctness, with software Vulkan. Press F3 in
the game for a live frame rate; the first real GPU numbers belong in this table.

How the client stays cheap: a floor is a few dozen static chunks; actors share a few materials so the
GPU batches them; all particles are one mesh per blend mode; one light casts shadows. Low quality
drops shadows, bloom, ambient occlusion and two thirds of the particles. Until the player picks a quality, the
game steps it down by itself when frames average more than 20 ms.

## Errors

Bad content is a message naming the file, line and missing reference, at start-up. A dropped
connection returns to the menu with the reason. A damaged settings file is reported and replaced by
defaults. A malformed command disconnects its sender; a malformed input packet is dropped. `unwrap` is linted against
throughout, and `unsafe` is forbidden.
