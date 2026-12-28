# Research and iteration

## What the evidence says so far

A light desk review, done on 28 December 2026. It is critics and store of record, not our own players, so
treat it as a source of hypotheses.

| Finding | Source | What we did about it |
| --- | --- | --- |
| Slower, dodge-based fights and a real threat of dying make the loot chase more exciting. The build system can overwhelm. | [PC Gamer on Path of Exile 2](https://pcgamer.com/games/rpg/path-of-exile-2-review) | Telegraphs and an untouchable dodge at the centre. Four skills and one-of-three boons in place of a tree. |
| Diablo 4 improved by fixing the problem behind a complaint rather than granting the request. Loot bloat was a core problem. | [PC Gamer on Diablo 4](https://www.pcgamer.com/games/rpg/diablo-4-reinvented-itself-by-listening-to-what-players-want-but-not-by-doing-everything-they-suggested) | About 28 items a run, a marker on anything better than what you wear, and one-click salvage. Playtest notes record the problem, not the suggestion. |
| War for the Overworld was marked down at launch for feeling unfinished, with bugs and a clumsy interface, though people wanted a Dungeon Keeper successor. | [Reviews on OpenCritic](https://opencritic.com/game/1178/war-for-the-overworld) | The asymmetric mode waits until the co-op game is solid. |

**Still open:** how long a run people want, whether personal loot weakens co-op, and whether grazes read as
armour or as bad luck. These need players.

## The loop

Two weeks, every time:

1. **Ask one question.** For example: "do people notice that oil burns?"
2. **Ship a build** with a version number and a changelog.
3. **Watch** three to five people play. Say nothing. Note the first confusion, first laugh and first quit.
4. **Measure** with diaries and bots.
5. **Decide:** keep, change or cut. Write a decision record if it would surprise a newcomer.

## Playtest questionnaire

Hand this over straight after play. Before any discussion.

1. What were you doing when you had the most fun?
2. What killed you? Could you have avoided it?
3. Describe your hero to a friend in one sentence. *(Tests whether a build has an identity.)*
4. Tell me about an item you were pleased to find.
5. When did you feel lost, or unsure what the game wanted?
6. Did the red ground give you enough warning? *Too little, right, too much.*
7. What does a grey damage number mean?
8. What did your teammate do that helped? *(Co-op only.)*
9. Would you start another run now? *No, maybe, yes, already did.*
10. What would you be annoyed to see us change?

Question 9 is the one that decides whether the slice worked. Aim for "yes" or better from four in five.

## Telemetry

**Off by default, local always.** With *Play diary* on, the game writes one readable line per event to
`%APPDATA%\DungeonsAndShit\telemetry`: runs started and ended, what killed you, boons taken,
legendaries worn, and frame times. No name, address, hardware ID or token is recorded, and there is no code
that sends it anywhere. Testers who want to share send the file themselves. F8 adds a written note.

`das-tools telemetry <folder>` summarises any number of diaries.

## Balance

Bots with limited awareness and slow reactions play full runs through the real rules at three skill levels. They catch
regressions and runaway numbers within minutes. They cannot tell us what is fun.

Baseline for 0.3 at Delver difficulty, 40 seeds each. Bots aim perfectly, so people will win less often.

| Runs won | Novice | Average | Expert |
| --- | --- | --- | --- |
| Warden | 60% | 85% | 82% |
| Ashcaller | 60% | 62% | 92% |
| Gravestalker | 52% | 70% | 85% |

Reading it: with 40 seeds a figure can be off by about 15 points, so the Warden's average and expert are the same.
Rites first pushed the average from 74% to 81%, and monsters were made tougher to answer. The King ends 86 of the 101 failed
runs, so the floors before him still ask too little.

**Every balance cycle:** run the bots before and after, change at most three numbers, compare with diaries,
and write the result in the changelog. Targets: no class more than 15 points from another at the same skill, no boon taken
in more than half of its offers, and no single killer above 40% of deaths.
