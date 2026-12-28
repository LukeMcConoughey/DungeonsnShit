# Design

## The one-sentence game

Go down three floors with up to three friends, build something ridiculous out of what you find, and
kill a king who was buried with an army.

## Pillars

**1. Position beats arithmetic.** Your feet decide whether you are hit; the dice decide how well. Every
serious attack is painted on the floor before it lands, and a dodge passes clean through it.
*Why:* dice that make a well-aimed blow miss feel like the game cheating. Dice that never matter are
decoration.

**Offence is a rhythm.** Three blows build focus and wear down poise. A staggered monster is open to an execution,
and a dodge at the last moment earns a certain critical. *Why:* it rewards going in, where backing away and
shooting was once the safe answer to everything.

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

## Combos, poise and executions

| | Rule |
| --- | --- |
| Combo | Hold the primary attack. The third blow is a different attack, with more reach and more force. |
| Poise | Every hit has force. When it adds up to a monster's poise the monster staggers and loses its attack. |
| Execution | The last blow of a combo, and the Warden's Skullsplitter, deal 2.2 times the damage to a staggered monster. |
| Perfect dodge | Avoid a blow in the first moments of a roll. For three seconds the next hit is a critical, 25% stronger. |

## Dread and rites

Killing builds dread, and killing well builds more: executions, perfect dodges and elites. Full dread buys one
rite. It carries between floors, so saving it for the King is a real choice.

| Hero | Gift | Rite |
| --- | --- | --- |
| Warden | Hits the stunned and staggered harder, heals on an execution | **The Long Sentence** drags everyone near into reach and holds them |
| Ashcaller | Hits the burning harder, kills return focus | **Nine Pyres** burn in lines around her |
| Gravestalker | Hits the bleeding and poisoned harder, criticals build dread | **The Crows' Feast** strips whatever stands beneath it |

## Builds

Three sources multiply each other. The class gives four skills, a rite and a gift. Boons, one of three at each level, bend
them. Gear supplies the numbers, and legendaries and sets supply the twist. All three are lists of the
same effects, so any item idea can become a boon and the other way round.

| Hero | Loop | Reaches for |
| --- | --- | --- |
| Warden | Frost ring twice, freeze, shatter with the axe | Area, attack speed, thorns |
| Ashcaller | Oil, then anything that burns; storm on the wet | Area, focus, extra projectiles |
| Gravestalker | Poison cloud, dash through the bleeding, critical arrows | Critical range, projectiles, dodge effects |

## Risk you choose

Altars take a third of your health for a good item. Elites glow gold from across a room. Cracked walls
hide treasure behind an explosion. The stairs are always there, and never locked.

## The look

Grimy, grungy and haunted. People have adult proportions and have been dead, burned or underground. Iron is rusted,
cloth is torn, and the only clean thing is a blade's edge. Light is scarce and comes from something burning. Bright
colour is kept for what can kill you or what you came to steal.

## The voice

Dry. The dungeon is bored of adventurers and has seen better. Jokes live in inscriptions, item text
and the way out, never in the middle of a fight.

## Accessibility

Danger is marked by shape and a filling edge as well as colour, and the colours have red-green and
blue-yellow alternatives. Every key can be changed, including to mouse buttons. The interface scales from
70% to 160%. Screen shake goes to zero. The easiest difficulty is described as sightseeing, not as
shame. Still missing: controller support, screen-reader labels, and captions for sound cues.

## The asymmetric mode

The building half is here: in Keeper mode you dig, furnish and staff a dungeon, and the game sends the
heroes. What pulls against what: rooms bring minions, minions want beds, food and wages, wages need gold, gold
needs digging, and digging opens ways in. Spells are strongest when held, so the Keeper is always choosing
between now and harder. See [decision 10](adr/0010-the-keeper-is-a-second-game.md).

Putting the two halves in one game, where other players are the heroes, is not in this version. It is shaped for it:
teams are data, monsters act on orders from a replaceable brain, the server treats every player as
a source of intentions, and floors are built from placements that a person could make as well as a
generator. See [Extending](EXTENDING.md#a-dungeon-lord).
