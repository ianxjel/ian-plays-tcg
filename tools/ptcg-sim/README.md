# ptcg-sim

A self-play simulator for testing matchups. The rules engine is
[ct-engine](https://github.com/chenxiao-guan/ct-engine), an MIT-licensed Rust
engine that knows the Standard card pool. A look-ahead pilot plays both decks.
The website doesn't use any of this. It's a separate tool.

## Setup

You need Rust (`cargo`) and `git`.

```sh
tools/ptcg-sim/setup.sh
```

The script clones ct-engine into `tools/ptcg-sim/ct-engine/` at the tested
commit (`2192f00`), applies `engine-fixes.patch`, then builds. The clone and
`target/` are git-ignored. The first build takes under a minute. Running the
script again is safe.

## Run one matchup

```sh
cd tools/ptcg-sim
./target/release/run decks/hydrapple-atlanta-ian.txt decks/meta/dragapult.txt 400 2 --samples 48
```

Arguments: deck A, deck B, number of games, number of threads. The decks swap
seats every game, and the coin flip decides who goes first. The output gives
deck A's win rate overall, going first and going second.

Options:

- `--samples N`: how many reshuffled worlds the pilot tries per option
  (default 12). More is stronger and slower. In mirror games, 24 beat 12 in
  71 of 100, and 48 beat 24 in 59 of 99.
- `--horizon N`: how many player-turns it looks ahead (default 4, two full
  rounds).
- `--b-samples N` and `--b-horizon N`: give deck B a different pilot, for
  testing pilots against each other.
- `--seed S`: sets the base seed, so a run can be repeated.
- `--log`: prints every move. `--trace` also prints each option's score, and
  `TRACE_ROLLOUT=1` adds the end board of every look-ahead.

At `--samples 48` a game takes about 2 seconds per core, so 400 games on two
cores take about 7 minutes.

## Run the whole meta

```sh
./target/release/gauntlet decks/hydrapple-atlanta-ian.txt decks/meta/order.txt 100 2 --samples 48 --out results/new-run.md
```

`decks/meta/order.txt` lists the top 20 decks with their share, and each id
points to `decks/meta/<id>.txt`. The gauntlet plays your deck against each one
and prints a table: win rate, going first, going second. It ends with a
share-weighted average. 100 games against each of the 20 took 28 minutes on
two cores.

## How the pilot plays

At every decision with more than one option, the pilot:

1. Groups identical options, such as two copies of the same card.
2. Tries each option in N resampled worlds. In each one, its own deck order
   and the opponent's hand, deck and prizes are reshuffled, so it never sees
   hidden cards (ct-engine's `determinize`).
3. Plays on to the horizon with a fast rule-based policy. That policy develops
   first (Abilities, Trainers, evolutions, Energy to Pokémon that need it,
   Basics), swaps in a stronger ready attacker, and then uses the attack that
   does the most.
4. Scores the board and picks the option with the best average.

The score counts:

- prizes,
- evolution stages in play,
- Energy toward each Pokémon's main attack, matched by type,
- ready attackers,
- hand size,
- a low deck,
- damage on each side. Damage counts more the closer it is to a Knock Out,
  and more on multi-prize Pokémon.

Nothing in the pilot is specific to a deck. That is why it plays decks built
on a combo or a lock worse than people do (see "Limits" below).

The pilot is in `src/lib.rs`. The runners are in `src/bin/`.

## Deck files

Decks are PTCGL exports. Lines starting with `#` are comments, and each meta
list starts with one naming its source. ct-engine spells some set codes its
own way: Chaos Rising is `CHR` (Limitless writes `CRI`) and 30th Celebration
is `30TH` (Limitless writes `30C`).

- **`decks/meta/`** holds the current top 20 from Limitless online (DLR),
  fetched December 19, 2026. Trainer Hill's top 8 for November 19 to
  December 19 are the same eight decks.
  - Eighteen lists come from the site's guides (`data/guides/<id>.md`).
  - Cynthia's Garchomp is Andrew Girdwood's 20th-place list from Las Vegas.
  - Lucario Hariyama is Julian Patz's 3rd-place list from Stuttgart.
- **`hydrapple-atlanta-ian.txt`** is `data/decks/hydrapple-atlanta-ian.json`
  with reprints swapped for prints ct-engine knows:
  - Boss's Orders LOR-TG 24 is MEG 114.
  - Judge PAF 228 is POR 76.
  - Night Stretcher SSP 251 is ASC 196.
  - Ultra Ball BRS 186 is MEG 131.
  - Lillie's Determination MEG 184 is MEG 119.
  - Teal Mask Ogerpon ex SVP 166 is TWM 25, because ct-engine's data for that
    promo has no Weakness.
- **`dragapult-owyn-laic.txt`** is the same list as `decks/meta/dragapult.txt`.
- **`dragapult-owyn-moltres.txt`** swaps one Risky Ruins for Moltres PFL 14.
  That cut is a guess, not a real list.

Run `./target/release/cards <deck.txt>` to see what the engine resolved.

## Engine fixes (`engine-fixes.patch`)

ct-engine's readme says every Standard card is implemented. Testing in play
found four cards that weren't working, and the patch fixes them:

- **Meganium (MEG 10) Wild Growth.** Each Basic Grass Energy provides two
  Grass. That counts for attack costs, retreat costs, Myriad Leaf Shower and
  Syrup Storm. Without it, Ogerpon Meganium Hydrapple does half its damage.
- **Rabsca (TEF 24) Spherical Shield.** Attacks put no damage or damage
  counters on its owner's Bench, so Phantom Dive can't place counters there.
- **Rare Candy.** It only worked for five hard-coded lines (Charizard,
  Pidgeot, Dusknoir, Dragapult, Gardevoir). Now it works for any real Basic
  to Stage 2 line, such as Alakazam and Garchomp.
- **Crustle (DRI 12) Mysterious Rock Inn.** Attacks from Pokémon ex do no
  damage to it.

`./target/release/check_mechanics` plays quick games and prints a line for
each of these and a few other cards. Each line says what to expect.
`./target/release/check_wild_growth` prints sample attacks to check the
damage math by hand.

ct-engine's `TODO(engine)` notes are only partly up to date:

- **Listed as missing, but working:** Forest of Vitality, Battle Cage, Risky
  Ruins, Festival Lead and Shaymin's Flower Curtain.
- **Not on the list, but broken:** Rabsca and Rare Candy.

So test a card in play rather than trusting the notes. One known gap remains:
ct-engine has Talonflame ex as a Basic, so Excited Dive isn't modelled. It is
benched from hand like any Basic instead.

## Limits

The gauntlet from December 20, 2026 is in `results/`. It is compared with each
deck's real Limitless online record against Ogerpon Meganium Hydrapple:

- **Close to real:** 10 of 18 decks land within 10 points. Mega Rayquaza,
  Basic Box, the mirror, Rocket's Honchkrow, Dragapult Dudunsparce, Greninja
  and Lopunny Dudunsparce are within 6.
- **Far too kind to the Hydrapple side (19 points or more):** Festival Lead,
  Slowking, Talonflame Dusknoir, N's Zoroark, Dhelmise and Crustle. Each wins
  with a combo or a lock that the generic pilot doesn't play well.
- **Dragapult:** 14 points high.

So use the sim to compare two versions of a list against the same opponent,
and treat the rows above as close to real only where they track real results.

## Results

- `results/2026-12-20-hydrapple-atlanta-vs-meta.md`: Hydrapple Atlanta 60 vs
  the top 20, 100 games each, next to the real results.
- Moltres check, run December 20 with all fixes, 200 games each, `--samples 48`, `--seed 7`:

| Hydrapple Atlanta 60 vs | Win | Going first | Going second |
|---|---|---|---|
| Dragapult (Owyn, LAIC) | 57.5% | 63.9% (62/97) | 51.5% (53/103) |
| Same list with Moltres | 53.0% | 57.7% (56/97) | 48.5% (50/103) |

This rerun includes the Rabsca fix. The first run (December 19, 400 games
each) didn't have it. It gave 58.0% against Owyn's list and 54.8% against the
Moltres version.
