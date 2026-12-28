# First vertical slice

**The question it answers:** is ten minutes of this fun enough to start another ten? Everything here was
picked because leaving it out would make the answer meaningless.

## In

- **One biome, three floors.** The Drowned Ossuary: flooded crypts, torches, traps, oil, a secret room or
  two, and a throne at the bottom.
- **Three heroes,** four skills each, plus a dodge and a flask.
  Version 0.3 added a gift and a rite to each.
- **Seven monsters** that ask different questions: a wall, a sniper, a swarm, a summoner to reach, a
  bomb to pop at the right moment, an elite, and a three-stage boss.
- **Loot.** 13 bases, 18 affixes, 9 legendaries, 2 sets, salvage and reforging. 18 boons.
  Version 0.2 made that 35.
- **Co-op for four** with revives, personal loot, joining in progress and reconnecting.
- **The surroundings a tester needs:** hints, settings, key binding, map, sound, results, diary.

## Deliberately out

Town and persistent characters (would hide a weak core loop behind progress), more biomes (one good
one first), controller support, accounts and matchmaking, playing the Keeper against other people, authored music and
voice, and saving mid-run. Runs are meant to be short enough not to need it.

## Done when

| Test | State |
| --- | --- |
| Start to finish without a developer present | Bots finish. **Needs people.** |
| Every floor can be completed | 150 random floors checked in each test run |
| A stranger survives the first room and knows why they died if not | **Needs people** |
| At least two builds per hero feel different | Content is there. **Needs people** |
| 130 ms and 8% loss feels like single player | Prediction error stays under 5 cm in tests |
| 60 FPS on the target PC | **Needs a graphics card** |

## Next increments

Each ends in a build someone can play.

1. **First, listen.** Five to eight strangers, the questionnaire in [Iteration](ITERATION.md), and the
   first balance pass on human data. Real GPU numbers. Controller support.
2. **Next, a reason to return.** A small camp between runs, unlockable starting boons, a second biome
   with one new environmental rule, and 12 more legendaries.
3. **Then, both chairs at once.** The Keeper is playable alone since 0.4.0. Next, doors, possession of a single
   minion, and other players as the heroes, over the existing server.
4. **After that, safe in public.** Encrypted sessions, a lobby, relays so nobody forwards ports, replay audits.
