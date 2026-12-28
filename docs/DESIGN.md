# Design

## The one-sentence game

Go down three floors with up to three friends, build something ridiculous out of what you find, and
kill a king who was buried with an army.

## Pillars

**1. Position beats arithmetic.** Your feet decide whether you are hit; the dice decide how well. Every
serious attack is painted on the floor before it lands, and a dodge passes clean through it.
*Why:* dice that make a well-aimed blow miss feel like the game cheating. Dice that never matter are
decoration.

**2. The room is a weapon.** Oil burns, water conducts, cold turns the soaked to ice, ice shatters.
Barrels, traps and pools do not care whose side they are on.
*Why:* it gives three heroes with different tools a reason to talk to each other, and gives a solo player
combinations to discover without a longer skill bar.

**3. Every drop is a question.** Fewer items, each worth a look. Legendaries change what a skill does, not
how big its number is.
*Why:* long inventories of near-identical items turn a reward into a chore.

**4. Death is fair and funny.** You know what killed you, you got a last roll of the dice, and you are back
in under ten seconds.

## Tabletop, without the waiting

An attack that connects rolls a d20 plus accuracy against defence.

| Result | Effect |
| --- | --- |
| Beats defence | Full damage |
| Does not | **Graze:** half damage. You hit them; they were wearing armour. |
| Natural 20, or lower with critical range | **Critical:** double dice |
| Target frozen, shocked or stunned | Rolled with advantage |
| Attacker poisoned | Rolled with disadvantage |

A lethal blow asks for a **death save**. Beat the number for your difficulty (5, 10 or 14) and you get
up with a shockwave around you. Once per floor.

Grazes, advantage, death saves, friendly fire and monster criticals are **rules modules**: switches in
`assets/content/tuning.ron`. Everyone in a session needs the same file.

## Builds

Three sources multiply each other. The class gives four skills. Boons, one of three at each level, bend
them. Gear supplies the numbers, and legendaries and sets supply the twist. All three are lists of the
same effects, so any item idea can become a boon and the other way round.

| Hero | Loop | Reaches for |
| --- | --- | --- |
| Warden | Frost ring twice, freeze, shatter with the hammer | Area, attack speed, thorns |
| Ashcaller | Oil, then anything that burns; storm on the wet | Area, focus, extra projectiles |
| Gravestalker | Poison cloud, dash through the bleeding, critical arrows | Critical range, projectiles, dodge effects |

## Risk you choose

Altars take a third of your health for a good item. Elites glow gold from across a room. Cracked walls
hide treasure behind an explosion. The stairs are always there, and never locked.

## The voice

Dry. The dungeon is bored of adventurers and has seen better. Jokes live in inscriptions, item text
and the way out, never in the middle of a fight.

## Accessibility

Danger is marked by shape and a filling edge as well as colour, and the colours have red-green and
blue-yellow alternatives. Every key can be changed, including to mouse buttons. The interface scales from
70% to 160%. Screen shake goes to zero. The easiest difficulty is described as sightseeing, not as
shame. Still missing: controller support, screen-reader labels, and captions for sound cues.

## The asymmetric mode

One player builds and runs the dungeon; the others break in. It is not in this version, but it shaped it:
teams are data, monsters act on orders from a replaceable brain, the server treats every player as
a source of intentions, and floors are built from placements that a person could make as well as a
generator. See [Extending](EXTENDING.md#a-dungeon-lord).
