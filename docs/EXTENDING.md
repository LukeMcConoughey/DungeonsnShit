# Extending the game

Run `das-tools check` after any content edit. It names the file, line and missing reference.
`dungeons --content assets/content` plays edited files without rebuilding; a `content` folder beside
`dungeons.exe` works the same way. Everyone in a session needs identical content.

## Content, no code

| To add | Edit | Notes |
| --- | --- | --- |
| Skill, spell, attack | `abilities.ron` | Shape (arc, projectile, nova, dash, zone), dice, statuses, wind-up. The telegraph, icon and sound follow from these. |
| Monster | `monsters.ron`, then a pack in `biomes.ron` | Pick a figure and a brain. Give it 0.5 s or more of wind-up. |
| Hero | `archetypes.ron` | Appears in the menu. Needs a figure (below). |
| Item, affix, legendary, set | `items.ron` | |
| Boon | `boons.ron` | |
| Status reaction | `statuses.ron` | "When X is hit by Y": amplify, become, or cast. |
| House rules, difficulty | `tuning.ron` | Rules modules are switches. |

A legendary that makes criticals call lightning:

```ron
(id: "stormglass", name: "Stormglass", base: "ring",
    text: "Critical hits discharge lightning.", flavour: "It hums before you do.",
    effects: [Proc(on: Crit, chance: 1.0, action: CastOnTarget("arc_spark"))]),
```

## A new kind of effect

Add a variant to `Effect` in `das_rules/src/effects.rs`. The compiler lists the places that must
handle it, chiefly `Fighter` in `das_sim/src/combat.rs`.

## Monster behaviour

`Brain` in `das_rules/src/content.rs` names a temperament; `think_and_move` in `das_sim/src/ai.rs`
gives each one a desired position and lets it choose an attack. Everything after that (wind-up, turning,
collision, separation, pathfinding) is shared. Flow fields are per hero, not per monster, so a hundred
more monsters cost almost nothing to path.

## Looks

`das_client/src/rigs.rs` builds figures from primitives on six joints. Add a `Figure`, write a function that
returns a `Sketch`, and animation comes free. To use real models instead, replace what
`actors::spawn_actor` spawns; the pose data it receives stays the same.

## Interface

Panels are functions in `das_client/src/menus.rs`: add a `Panel`, an `Act` for each button, and a
builder. The HUD reads `Session` and nothing else.

## A biome

Add an entry to `biomes.ron`. The generator, renderer palette and music read from it. Choosing between
several is the one missing piece: `Simulation::enter_floor` and the client both use the first biome.
Carry a biome index in `Run` and in the floor message when the second one arrives.

## A dungeon lord

The seams already in place, and what is left to do:

1. **Seat.** Add a role to `ClientMessage::Hello`, and a lord record beside `Hero`. Commands already flow
   per player and are validated on the server.
2. **Orders.** Let a lord's command set a rally point that `Brain` reads as its target. Monsters keep their own
   footwork.
3. **Building.** `Placement` is what the generator emits. Accept the same type from a player, checked by the
   completability test the generator already has to pass.
4. **Sight.** `snapshot::capture` decides what each player is told. Give the lord the view of their creatures.
