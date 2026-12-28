# Extending the game

Run `das-tools check` after any content edit. It names the file, line and missing reference.
`dungeons --content assets/content` plays edited files without rebuilding; a `content` folder beside
`dungeons.exe` works the same way. Everyone in a session needs identical content.

## Content, no code

| To add | Edit | Notes |
| --- | --- | --- |
| Skill, spell, attack | `abilities.ron` | Shape (arc, projectile, nova, dash, zone, fissure), dice, statuses, wind-up. `chain` names the next blow of a combo. The telegraph, icon and sound follow from these. |
| Monster | `monsters.ron`, then a pack in `biomes.ron` | Pick a figure and a brain. Give it 0.5 s or more of wind-up. |
| Hero | `archetypes.ron` | Appears in the menu. Needs a figure (below). |
| Item, affix, legendary, set | `items.ron` | |
| Boon | `boons.ron` | |
| Status reaction | `statuses.ron` | "When X is hit by Y": amplify, become, or cast. |
| Elite power | `elites.ron` | A title, a colour and the same effects as items. |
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

Figures, props and icons come from `assets/art.pack`, which `das-tools forge-art assets/art.pack` writes in about
twenty seconds. `das_forge` describes each as solid shapes joined, cut and worn away, with a paint: see `arms.rs` for the
shortest examples. Dirt, edge wear and creases are worked out from the shape. A skill, boon or item needs a still
life in `stills.rs` with the same id (`item/` in front for items), and a test says so if it is missing.
`cargo run --release -p das_forge --example stills out.ppm` lays all the pictures on one sheet.

`outfits.rs` dresses a figure: body, weapons, colours. `animate.rs` picks its clips.
`masonry.rs` builds rooms from pieces. `spell.wesl` draws every effect from a `Style`.

To look at an effect without playing: `dungeons --autoplay --class 1 --floor 3 --slow 5 --shots out 30,31,32`.
Run with `RUST_LOG=error,bevy_shader=warn`, because a shader that fails to compile is otherwise only an absence.

## Interface

Panels are functions in `das_client/src/menus.rs`: add a `Panel`, an `Act` for each button, and a
builder. The HUD reads `Session` and nothing else.

## A biome

Add an entry to `biomes.ron`. The generator, renderer palette and music read from it. Choosing between
several is the one missing piece: `Simulation::enter_floor` and the client both use the first biome.
Carry a biome index in `Run` and in the floor message when the second one arrives.

## The Keeper's game

Rooms, traps, spells, creatures, waves, research and everything the voice says are in `assets/content/keep.ron`.
`cargo run --release -p das_keep --example tally 40` plays 40 games and says how they went.

To film a scene for a trailer, on any computer, let the bot play and give the camera a path:
`dungeons --keeper --autoplay --skip 700 --film shots frames=96,zoom=0.8/0.5,low=0.2/0.8,yaw=-0.3/0.2`. Two numbers
are where it starts and where it ends. `chase` follows the heroes, `free` leaves the camera to the game, `hud` keeps the
interface. The folder must exist. It gets one picture for every frame, a copy of every sound, and `sounds.txt`, which
says when each starts.

## A dungeon lord

The seams already in place, and what is left to do:

1. **Seat.** Add a role to `ClientMessage::Hello`, and a lord record beside `Hero`. Commands already flow
   per player and are validated on the server.
2. **Orders.** Let a lord's command set a rally point that `Brain` reads as its target. Monsters keep their own
   footwork.
3. **Building.** `Placement` is what the generator emits. Accept the same type from a player, checked by the
   completability test the generator already has to pass.
4. **Sight.** `snapshot::capture` decides what each player is told. Give the lord the view of their creatures.
