# 3. Authoritative server, predicted hero, delta snapshots

Status: accepted, 28 December 2026

**Context.** Action combat needs instant response. Loot needs trust. Lockstep would stall everyone on the slowest player,
and deterministic rollback would mean rerunning a hundred monsters several times a frame.

**Decision.** The server simulates everything. Each client predicts only its own movement and swing timing, using the same
`HeroMotor` as the server, one step per input. Damage, statuses and other actors are never predicted.
Identity is a secret token from the client; other players see only a small public number.

Netcode's secure mode needs a trusted service to issue connection keys. We have none, so 0.1 uses its unsecure
mode: traffic is unencrypted and a token could be read by someone on the same network. That is acceptable for
friends and testing, and blocks a public release.

**Consequences.** Your own hero feels local at any ping. Enemy hits on you appear up to one round trip late, which is why
dodges are judged at the moment the server applies them and telegraphs are long. Lag compensation for
ranged attacks is not needed while projectiles are slow; revisit it if we add instant-hit weapons.
