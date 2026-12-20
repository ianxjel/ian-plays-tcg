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
  71 of 100, 48 beat 24 in 59 of 99, and 96 beat 48 in 55 of 100.
- `--horizon N`: how many player-turns it looks ahead (default 4, two full
  rounds).
- `--cfg k=v,...`: any pilot setting, for both decks (list below). Put it
  before `--b-cfg`.
- `--b-cfg k=v,...`, `--b-samples N` and `--b-horizon N`: give deck B a
  different pilot, for testing pilots against each other.
- `--seed S`: sets the base seed, so a run can be repeated.
- `--log`: prints every move. `--trace` also prints each option's score, and
  `TRACE_ROLLOUT=1` adds the end board of every look-ahead.

Pilot settings for `--cfg`:

| Setting | Default | What it does |
|---|---|---|
| `samples` | 12 | Worlds per option. |
| `horizon` | 4 | Player-turns to look ahead. |
| `plans` | 1 | Use the deck's plan lines (see "Deck files"). |
| `prior` | 1 | Strength of the play-convention nudges. 0 turns them off. |
| `smart` | 1 | Look-ahead play that resolves copied attacks, holds self-KO Abilities and aims searches. |
| `sh` | 0 | Successive halving: drop weak options early and spend the samples on the rest. |
| `mcts` | 0 | Tree search over the pilot's own turn instead of one move at a time. |
| `fp` | 1 | Version of the look-ahead policy (2 adds gust-for-KO rules, 3 is deterministic). |
| `maxcand` | 28 | Most options compared at one decision. |
| `w.prize`, `w.energy`, ... | | Board-score weights (see `Weights` in `src/lib.rs`). |

At `--samples 48` a game takes about 2 seconds per core, so 400 games on two
cores take about 7 minutes.

## Run the whole meta

```sh
./target/release/gauntlet decks/hydrapple-atlanta-ian.txt decks/meta/order.txt 100 2 --cfg samples=64 --out results/new-run.md
```

`decks/meta/order.txt` lists the top 20 decks with their share, and each id
points to `decks/meta/<id>.txt`. The gauntlet plays your deck against each one
and prints a table: win rate, going first, going second. It ends with a
share-weighted average with its standard error. `--cfg` and `--seed` work as
in `run`. 100 games against each of the 20 at `samples=64` take about 75
minutes on two cores.

- `--total N` splits N games across the decks by share instead of the same
  number each (the `<games>` argument becomes the minimum per deck). That
  gives the share-weighted average the smallest error for the time. 800
  games at `samples=32` take about 15 minutes.
- An order line can name its deck file as a third field, relative to the
  order file: `dragapult 8.79 ../moltres-field/dragapult.txt`.
  `decks/meta/order-moltres.txt` uses this for a field where every Dragapult
  build plays Moltres.
- With the same seed and deck, games against a given opponent come out the
  same, so two runs that change one opponent list differ only in its rows.

## How the pilot plays

At every decision with more than one option, the pilot:

1. Groups identical options, such as two copies of the same card.
2. Tries each option in N resampled worlds. In each one, its own deck order
   and the opponent's hand, deck and prizes are reshuffled, so it never sees
   hidden cards (ct-engine's `determinize`). Cards it put on top of its own
   deck stay there, because it knows them. Every option is tried in the same
   N worlds, so options are compared on the same luck.
3. Plays on to the horizon with a fast rule-based policy (below).
4. Scores the board, adds a small nudge toward conventional play, and picks
   the option with the best average.

The look-ahead policy develops first (Abilities, Trainers, evolutions, Energy
to the Pokémon that need it, Basics), swaps in a stronger ready attacker, and
then uses the attack that does the most. It also:

- plays attacks that copy another attack (Seek Inspiration, Night Joker)
  through to the end before comparing them,
- uses an Ability that Knocks Out its own Pokémon (Cursed Blast) only when it
  takes a prize or leaves their Active in range of this turn's attack,
- aims searches: Energy when an attacker is short and none is in hand, then
  the next piece of a planned attacker's line, then anything.

The score counts:

- prizes,
- evolution stages in play,
- Energy toward each Pokémon's main attack, matched by type,
- ready attackers,
- hand size,
- a low deck,
- damage on each side. Damage counts more the closer it is to a Knock Out,
  and more on multi-prize Pokémon.

The nudges: don't end the turn or stop a search while there's still
something to take, don't retreat except into a stronger attacker, put
Pokémon into play, and search for the next piece of a planned attacker's
line.

### What was tested

Each change was played against the version without it, same deck on both
sides, 160 to 200 games (one standard error is about 4 points):

| Change | Dragapult mirror | Ian's mirror | Kept |
|---|---|---|---|
| Horizon 4 instead of 2 | 59% | | Yes |
| Successive halving | 53.5% | | No (no gain) |
| Tree search over the turn | 49% at best | | No (no gain) |
| Gust-for-KO rules in the look-ahead (`fp=2`) | 42.5% | 47.5% | No (worse) |
| Deck plans | 53.1% | 57.5% | Yes |
| Play-convention nudges | 50% | 51.2% | Yes, for more natural play |
| Deterministic look-ahead (`fp=3`) | 54.4% | 45% | No (mixed) |
| Smart look-ahead (copied attacks, self-KO Abilities, aimed searches) | 53.8% | 50% | Yes |

The smart look-ahead is about even in mirrors. It is there for the decks
that copy attacks, sacrifice Pokémon or need a search to find Energy.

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
- **`dragapult-toucannon-ian.txt`** is Ian's Dragapult Toucannon (his Atlanta
  second option, with one Moltres), with prints ct-engine knows.
- **`moltres-field/`** has Dragapult, Dragapult Dudunsparce and Dragapult
  Blaziken, each with one card swapped for Moltres PFL 14. It is a worst case
  for Ian's Hydrapple, not real lists.
- **`atlanta-variants/`** holds the versions of Ian's Atlanta 60 compared in
  `results/` (the current list, its earlier versions, one-card changes and the
  two test builds). Each file's first line says what it changes.

Each deck file also carries its plan in comment lines the pilot reads:

- `# attackers: Name=weight/energy; ...` names the main attackers, how much of
  the deck's damage each one does (from `data/archetypes.json`) and how much
  Energy it usually attacks with. The pilot values Energy toward that attack
  and doesn't count those Pokémon as exposed on the Bench. Example:
  `# attackers: Hydrapple ex=0.5/2; Teal Mask Ogerpon ex=0.4/3; Tapu Bulu=0.1/4`.
- `# library: Name; ...` (Slowking only) names Pokémon that are attack cards
  for a copy attack. The pilot never benches them, puts them on top of its
  deck with Academy at Night and Ciphermaniac's Codebreaking, and values one
  it knows is on top.
- `# support: Name=value; ...` names Pokémon that are there for an Ability,
  not to attack (Rabsca's Bench shield in Ian's lists:
  `# support: Rabsca=30; Rellor=12`). The pilot doesn't attach Energy to them
  or open with them, searches for the next piece of the line, and adds the
  value to the board score while they are in play.

Run `./target/release/cards <deck.txt>` to see what the engine resolved.

## Engine fixes (`engine-fixes.patch`)

ct-engine's readme says every Standard card is implemented. Testing in play
found these that weren't working, and the patch fixes them:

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
- **N's Zoroark ex (JTG) Night Joker.** It did nothing. Now it uses an attack
  of one of your Benched N's Pokémon. Against N's Zoroark, Ian's 60 went from
  winning 95% in the sim to 73% (real: 71%).
- **Talonflame ex (DLR 88) as a Stage 2.** ct-engine lists it as a Basic, so
  one Ignition Energy gave it only one Energy and Talon Hunt (two Energy)
  needed two Ignitions in a turn. It now counts as an Evolution Pokémon for
  Ignition Energy (three Energy), Neo Upper Energy and Hilda. Against
  Talonflame Dusknoir, Ian's 60 went from 82% to 55% (real: 52%). Excited
  Dive still isn't modelled: Talonflame ex is benched from hand like a Basic.
- **Academy at Night.** It always put the first card in hand on top of the
  deck. Now the player picks the card.
- **Ciphermaniac's Codebreaking.** The two cards go on top after the shuffle,
  also when the search stops early, and the player knows they are there (so
  the pilot can plan around them). Seek Inspiration's discard keeps that
  knowledge in step.
- **Kyurem (SFA 47) Trifrost.** It could hit the same Pokémon three times.
  Now it hits three different Pokémon.
- **Bug Catching Set.** It only took Basic Grass Energy. It now takes Grass
  Pokémon too, as the card says.
- **Celebi (MEG 12) Traverse Time.** It searched for any 3 cards. Now it is
  Grass Pokémon and Stadiums only.
- **Hydrapple ex (SCR) Ripening Charge.** The Energy could only go to the
  Active. Now it goes to any of your Pokémon, and that one heals 30.
- **Unfair Stamp.** It had no script, so playing it did nothing. Now it needs
  a Knock Out of yours in the opponent's last turn, and the hands become 5
  and 2.
- **Chesnaught (CRI 7) Needly Armor.** Not implemented. Now an attack that
  damages an Active Chesnaught takes 3 damage counters per Grass Energy on it
  (Wild Growth counts twice).
- **Briar.** It could be played at any time, and its extra prize stayed on
  until another Supporter was played. Now it needs the opponent at exactly 2
  prizes, and it lasts one turn.

`./target/release/check_mechanics` plays quick games and prints a line for
each of these and a few other cards. Each line says what to expect.
`./target/release/check_wild_growth` prints sample attacks to check the
damage math by hand.

ct-engine's `TODO(engine)` notes are only partly up to date:

- **Listed as missing, but working:** Forest of Vitality, Battle Cage, Risky
  Ruins, Festival Lead, Shaymin's Flower Curtain, Slowking's Seek
  Inspiration and Legendary Pyroduct.
- **Not on the list, but broken:** Rabsca, Rare Candy, Night Joker,
  Academy at Night, Trifrost, Bug Catching Set, Traverse Time, Ripening
  Charge, Unfair Stamp and Briar.

So test a card in play rather than trusting the notes.

## Limits

The latest gauntlet (December 20, 2026, `results/2026-12-20-hydrapple-atlanta-vs-meta-v3.md`) is compared with each deck's real Limitless online record against Ogerpon Meganium Hydrapple. The average gap is 9.2 points over the 18 decks with real data (13.8 in the first run):

- **Close to real (within 5 points):** Dragapult, Mega Rayquaza, Basic Box, the mirror, Alakazam Dudunsparce, Talonflame Dusknoir, Mega Lucario, Rocket's Honchkrow, Dragapult Dudunsparce and Dragapult Blaziken. Greninja is within 10.
- **Far too kind to the Hydrapple side:** Festival Lead (+39) and Slowking (+31). The bot still plays these combo decks badly: Festival Lead attacks too rarely, and Slowking seldom lines up Seek Inspiration on Kyurem or Zeraora. Crustle (+16), Dhelmise (+14) and N's Zoroark (+12) are closer but still kind.
- **Too hard on the Hydrapple side:** Mega Excadrill (−16) and Lopunny Dudunsparce (−11). Both real rows have under 70 games.

So use the sim to compare two versions of a list against the same opponent, and treat a row as close to real only where it tracks real results.

## Results

- `results/2026-12-20-hydrapple-vs-toucannon-moltres.md`: Hydrapple Atlanta
  vs Dragapult Toucannon, each against the normal field and the Moltres
  field, plus the first four Atlanta list variants.
- `results/2026-12-20-hydrapple-atlanta-vs-meta-v3.md`: Hydrapple Atlanta 60 vs the top 20 with the current bot and engine, 100 games each, next to the real results and the first run.
- `results/2026-12-20-hydrapple-atlanta-vs-meta.md`: the first run, before deck plans, the smart look-ahead and the last five engine fixes (Night Joker, Talonflame ex, Academy at Night, Codebreaking, Trifrost).
- Moltres check, run earlier on December 20 (before deck plans and the last five engine fixes), 200 games each, `--samples 48`, `--seed 7`:

| Hydrapple Atlanta 60 vs | Win | Going first | Going second |
|---|---|---|---|
| Dragapult (Owyn, LAIC) | 57.5% | 63.9% (62/97) | 51.5% (53/103) |
| Same list with Moltres | 53.0% | 57.7% (56/97) | 48.5% (50/103) |

This rerun includes the Rabsca fix. The first run (December 19, 400 games
each) didn't have it. It gave 58.0% against Owyn's list and 54.8% against the
Moltres version.
