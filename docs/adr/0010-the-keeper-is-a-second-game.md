# 10. The Keeper is a second game on the same art

**Decided:** 28 December 2026, after Luke played 0.3.1 and asked for something more like Dungeon Keeper.

## Context

Digging, claiming, wages and moods need a map made of blocks, dozens of minds that plan for minutes, and
a player who is a cursor. The hero game has walkable tiles, prediction and a player who is a body.

## Decision

- `das_keep` is its own crate with its own rules: 48 by 48 tiles, 20 steps a second, plain structs, no Bevy.
  It takes `Command`s and gives back `Event`s, like `das_sim`, and shares nothing with it but `das_rules`.
- `das_client::keeper` draws it with the figures, clips, stone and effects the hero game already has.
- `das_keep::auto` plays the Keeper by itself. Tests, balance runs and screenshots use it.
- The hero game stays, behind the same title screen.

## Consequences

- Either game can change its rules without breaking the other.
- The Keeper is not online yet. The command and event split is what that would be built on.
- Balance is checked by playing whole games in a second: an automatic Keeper who uses spells should win
  most of the time, and one who does not should lose.
