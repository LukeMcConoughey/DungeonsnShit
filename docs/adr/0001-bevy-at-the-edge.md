# 1. Bevy for the client, only its ECS for the simulation

Status: accepted, 28 December 2026

**Context.** We want an engine's renderer, but server, bots and tests must run without a window, and
Bevy changes its interfaces several times a year.

**Decision.** `das_client` uses Bevy. `das_sim` uses only `bevy_ecs`, privately, behind `Simulation`. Rules,
generation and networking do not depend on the engine.

**Consequences.** Engine upgrades touch one crate and a few ECS calls. The price is a translation layer: the
client maps snapshots to entities itself. We consider that a feature, because it is the same layer that networking needs.
