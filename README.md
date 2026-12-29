# Dungeons and Shit

Two sides of one dungeon, in pure Rust. Be the Keeper: dig it, furnish it, fill it with monsters, and
wait for the heroes. Or be the heroes, alone or with up to three friends.

![The title screen](docs/images/title.jpg)

![Being the Keeper](docs/images/keeper.jpg)

![A Lord falls, and everybody makes room](docs/images/lord.jpg)

![Heroes meet the household](docs/images/siege.jpg)

![An Ashcaller calling lightning on the third floor](docs/images/combat.jpg)

![The Ossuary King, in a staged test fight](docs/images/king.jpg)

![The bag, in a staged test](docs/images/bag.jpg)

This is version 0.5.0. The Keeper has a campaign of five lands and five Lords and one land that never ends, eight
rooms, spells that charge while held, traps and doors, minions with names and tempers who come along to the next
land, and their own two feet when a minion is possessed. The heroes have one biome of three generated floors, three heroes with combos, executions and a rite each,
seven kinds of monster with seven elite powers, a three-stage boss, loot with affixes, sets and
legendaries, 35 boons, and online co-op for up to four.

## Play

**Windows:** unzip the build and run `dungeons.exe`.

**From source:** install [Rust](https://rustup.rs), then

```
cargo run --release -p das_client
```

On Linux you also need the ALSA, udev and Wayland or X11 development packages that Bevy lists.

**As the Keeper**

| Key | Does |
| --- | --- |
| Left mouse button | Drag over earth to mark it. Click a minion to pick it up, click again to drop everything you hold, or right click to drop one. Shift picks up more. |
| Left button with a card chosen | Drag to lay a room, click to lay a trap, click or hold to cast a spell |
| Right mouse button | Put the card away, drop what is held, or slap |
| W A S D, the screen's edge or the middle button, wheel, Q and E | Move, zoom in on the cursor, turn |
| 1 to 8, Tab | Choose a card, next set of cards |
| Space, comma and full stop | Stop time, slower, faster |
| F, F again | Possess the minion under the cursor, let go |
| X, H, V, F3 | Sell, look at the heart, look at the last alarm, frame rate |

**As a hero**

| Default key | Does |
| --- | --- |
| W A S D, mouse | Move, aim. Click-to-move is in the settings. |
| Left, right mouse button | Three-blow combo (builds focus, the last blow executes the staggered), heavy attack (spends it) |
| Q, E | Skills |
| C | Your rite, once killing has filled its seal with dread |
| Space | Dodge, untouchable while rolling. At the last moment it earns a certain critical. |
| R | Drink a flask. Kills refill them. |
| F | Use chests, altars and stairs |
| I, B | Inventory, choose a boon |
| Esc, F3, F8 | Pause, statistics, write a note in your play diary |

Every key can be changed, the Keeper's too. Red ground hurts; get off it before it fills.

**With friends:** one player picks *Host a party*. The others type that player's address and press
*Join*. Over the internet the host must forward UDP port 7777. For a server that stays up:

```
cargo run --release -p das_server -- --port 7777 --difficulty 1
```

## Read next

- [Architecture](docs/ARCHITECTURE.md): the stack, the crates, networking and performance budgets
- [Design](docs/DESIGN.md): what the game is trying to be, and why
- [Vertical slice](docs/VERTICAL_SLICE.md): what is in, what is out, what comes next
- [Extending](docs/EXTENDING.md): adding monsters, items, AI, interface and game modes
- [Research and iteration](docs/ITERATION.md): evidence, playtests, telemetry, balance cycles
- [Decisions](docs/adr/): why things are the way they are
- [Changelog](CHANGELOG.md)

## Work on it

```
cargo test --workspace             # rules, generation, combat scenarios, networking
cargo clippy --workspace --all-targets
cargo run --release -p das_tools -- check             # validate content files
cargo run --release -p das_tools -- balance 40        # bots play 40 seeds per class and skill
cargo run --release -p das_tools -- bench             # simulation cost per tick
cargo run --release -p das_tools -- forge-art assets/art.pack   # sculpt everything again
cargo run --release -p das_client -- --autoplay       # watch a bot play in the real client
cargo run --release -p das_client -- --content assets/content   # play your edited content
```

Every figure, weapon, room piece, texture, icon, effect and sound is made by the code in this repository. Two things
are not. Fonts are Cinzel and Alegreya Sans, under the SIL Open Font License (see `assets/fonts`). The skeleton's
movements began as clips by Kay Lousberg ([KayKit](https://kaylousberg.com)), given to everyone under CC0 and refitted here to
adult proportions (see `assets/ART-LICENCE.txt`).
