# ptcg-sim

A self-play simulator for testing matchups. The rules engine is
[ct-engine](https://github.com/chenxiao-guan/ct-engine) (Rust, MIT license),
which knows the Standard card pool. A look-ahead pilot plays both decks.
Nothing here is used by the website. It's a separate tool.

## Setup

You need Rust (`cargo`) and `git`.

```sh
tools/ptcg-sim/setup.sh
```

The script clones ct-engine into `tools/ptcg-sim/ct-engine/` at the tested
commit (`2192f00`), applies `wild-growth.patch`, then builds. The clone and
`target/` are git-ignored. The first build takes about 30 seconds.

## Run a matchup

```sh
cd tools/ptcg-sim
./target/release/run decks/hydrapple-atlanta-ian.txt decks/dragapult-owyn-laic.txt 400 2 --samples 48
```

Arguments: deck A, deck B, number of games, number of threads. The decks swap
seats every game, and the coin flip decides who goes first. The output gives
deck A's win rate overall, going first and going second.

Options:

- `--samples N` sets how many reshuffled worlds the pilot tries per option
  (default 12). More is stronger and slower: 24 beat 12 in 71 of 100 mirror
  games, and 48 beat 24 in 59 of 99.
- `--horizon N` sets how many player-turns it looks ahead (default 4, so two
  full rounds).
- `--b-samples N` and `--b-horizon N` give deck B a different pilot, for
  testing pilots against each other.
- `--seed S` sets the base seed, so a run can be repeated.
- `--log` prints every move. `--trace` also prints each option's score.
  `TRACE_ROLLOUT=1` adds the end board of every look-ahead.

Speed on two cores is about 2 seconds per game per core at `--samples 48`,
so 400 games take about 7 minutes. Random-move games (`cards` with two decks)
run at about 3,500 a second per core.

## How the pilot plays

At every decision with more than one option, the pilot does the same thing:

1. It groups identical options, such as two copies of the same card.
2. It tries each option in N resampled worlds. In each world its own deck order
   and the opponent's hand, deck and prizes are reshuffled, so it never sees
   hidden cards (ct-engine's `determinize`).
3. It plays on with a fast rule-based policy to the horizon. That policy
   develops first (Abilities, Trainers, evolutions, Energy to Pokémon that
   need it, Basics), swaps in a stronger ready attacker, and then uses the
   attack that does the most.
4. It scores the board and picks the option with the best average.

The score counts prizes, evolution stages in play, Energy toward each
Pokémon's main attack (matched by type), ready attackers, hand size, low deck,
and damage on each side. Damage counts more the closer it is to a Knock Out,
and more on multi-prize Pokémon.

The code is in `src/lib.rs` (pilot) and `src/bin/run.rs` (match runner).

## Deck files

Decks are PTCGL exports. ct-engine doesn't know every reprint code, so
`hydrapple-atlanta-ian.txt` is `data/decks/hydrapple-atlanta-ian.json` with
reprints swapped for the same cards:

- Boss's Orders LOR-TG 24 is MEG 114.
- Judge PAF 228 is POR 76.
- Night Stretcher SSP 251 is ASC 196.
- Ultra Ball BRS 186 is MEG 131.
- Lillie's Determination MEG 184 is MEG 119.
- Teal Mask Ogerpon ex SVP 166 is TWM 25. ct-engine's data for the promo has
  no Weakness, and the card is Weak to Fire.

Run `./target/release/cards <deck.txt>` to see what the engine resolved.

- `dragapult-owyn-laic.txt` is Owyn Kamerman's 3rd-place LAIC list, from
  `data/guides/dragapult.md`.
- `dragapult-owyn-moltres.txt` is the same list with Moltres PFL 14 in for
  one Risky Ruins. That cut is a guess, not a real list.

## Engine patch: Meganium's Wild Growth

ct-engine's readme says every Standard card is implemented, but its own to-do
notes list Meganium (MEG 10) Wild Growth as not expressible. Without it the
Ogerpon Meganium Hydrapple deck does half its damage. `wild-growth.patch`
adds it. While a Meganium with working Abilities is in play, each Basic Grass
Energy on its owner's Pokémon provides two Grass. This applies to:

- attack costs,
- retreat costs,
- Myriad Leaf Shower ("each Energy attached to both Active Pokémon"),
- Syrup Storm ("each Grass Energy attached to all of your Pokémon").

`./target/release/check_wild_growth` prints sample attacks to check by hand.
For example, Ogerpon with 4 Basic Grass under Wild Growth, against a Dragapult
ex with 2 Energy, does 30 + 30 × (8 + 2) = 330.

Other cards may have gaps too. Check a deck's key cards against ct-engine's
`TODO(engine)` notes in `ct-engine/sets/src/scripts/` before trusting a result.

## Results so far (December 19, 2026)

These are estimates: 400 games each, `--samples 48`, `--seed 7`.

| Hydrapple Atlanta 60 vs | Win | Going first | Going second |
|---|---|---|---|
| Dragapult (Owyn, LAIC) | 58.0% | 61.9% (130/210) | 53.7% (102/190) |
| Same list with Moltres | 54.8% | 58.1% (122/210) | 51.1% (97/190) |

One standard error is about 2.5 points per row. On Limitless online
(DLR, December 2026) this matchup is close to even, with Dragapult at 203-195-11
against Ogerpon Meganium Hydrapple. So the pilot probably flatters the Hydrapple
side, which is the easier deck for it to play. Compare lists with each other
rather than reading the exact percentages.
