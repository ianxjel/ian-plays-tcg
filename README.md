# Ian Plays TCG

A small static site for my Pokémon TCG decks:

- **Meta** (`index.html`): the top 10 decks of the current Standard format (ranks 11 to 20 fold out below them), a countdown to the next set change, the latest major event, and a "who beats who" chart (grid or list) from Limitless and Trainer Hill.
- **Guides** (`guides.html`, `guide.html?id=…`): one long page per top-20 deck, in numbered chapters. First how to play it: the reference list, every card's job, the first turns, the middle game, closing, key decisions, three turn-by-turn playthroughs and a matchup cheat sheet. Then its streamed matches from Limitless, with links that open at the match. Then how every top-10 deck beats it: real win rates, a plan per matchup, streamed games for that pair, and a quick simulation.
- **My decks** (`decks.html`): decks I've built or made up, with simplified lists.
- **Points** (`points.html`): my Championship Points for the season, each Best Finish Limit as slots (League Challenges 4, League Cups 4, Regionals/Specials/Internationals 5 shared), my gap to the last Worlds invite spot (140th in US & Canada), and what my next finish would add.
- **Deck page** (`deck.html?id=…`): setup odds, and every matchup against the top 10 with dropdowns for setup, turn plan, why simulated games were won or lost, and gameplay suggestions.
- **Cheat sheet** (`cheatsheet.html?id=…`): a one-look matchup sheet for one of my decks, laid out like a laminated tournament sheet. Every top-20 deck sits in a color-coded group by type of matchup, with my archetype's real Limitless win rate, whether to go first or second, and a five-step plan: Plan, Setup, Attack, Prizes, Watch. Rules for every game sit on top. It prints on two pages; the deck page links to it.

No build step and no dependencies: plain HTML, CSS and JavaScript modules reading JSON from `data/`.

## Run it locally

```
python3 -m http.server
```

Then open http://localhost:8000. (Opening the HTML file directly won't work because the pages load JSON.)

## Put it online

GitHub Pages: repo **Settings → Pages → Build and deployment → Deploy from a branch**, pick `main` and `/ (root)`. The site will be at `https://ianxjel.github.io/ian-plays-tcg/`.

## Add a deck

Easiest: ask Claude "add this deck to ian-plays-tcg" and paste the Pokémon TCG Live export. `CLAUDE.md` tells it what to do.

By hand:

1. Save the TCG Live export to a text file and run
   `node tools/new-deck.mjs my-deck-id "Deck name" list.txt`
   This creates `data/decks/my-deck-id.json` and adds it to `data/decks/index.json`.
2. Fill in the TODOs (see the example in `data/decks/example-hammerpult.json`):
   - `pokemon`: HP, `ex: true`, and `evolvesFrom` for each Pokémon. This builds the simplified list and the setup odds.
   - `lines`: the main attacker's evolution line and how many Energy it needs to attack.
   - `model`: what the simulator needs: attackers (HP, prizes, type, Weakness, damage), benched Pokémon that are easy gust targets, and how often you can gust.
     Optional, for tech attackers (see `data/decks/hydrapple-chesnaught-ian.json`): `smartPick: true` on the model sends in whichever attacker one-shots their main attacker for the fewest prizes, and only then uses attackers marked `tech: true`. On an attacker: `thorns` (damage back on whatever damages it while Active, like Needly Armor; off under an evolved-Ability lock), `twice` (attacks twice while Festival Grounds is in play; the model's `festival.byTurn` gives the odds it's out, and an opponent model with `playsFestival: true` brings its own), `recoil` (damage to itself), `avail` (share of games the line is in play) and `max` (bodies per game). On the model, `shield: { name, from, lockedBy }` is a bench protector like Rabsca's Spherical Shield: while that Pokémon is in play (from your turn `from`, off under the `lockedBy` lock), the opponent's attack spread can't reach your bench, and their gusts value KOing it a little above its prizes.
   - `archetypeRef`: the closest meta deck id (e.g. `dragapult`), so the page can show that archetype's real results next to the sim.
   - `gameplan` and `matchups`: the written setup, turn plan and tips. Matchup keys are meta deck ids from `data/archetypes.json`.
3. Check it: `node tools/check.mjs` and `node tools/sim-cli.mjs my-deck-id`.

### Log tournament finishes

Add placings to the deck's `results` list. They show as medals under the deck name and on the My decks card:

```json
"results": [
  { "place": 1, "event": "Challenge", "date": "2026-11-21", "players": 24 }
]
```

`event` must be a CP event: League Challenge, League Cup, Regional, Special or International (the names `data/championship.json` knows). `date`, `players` and `note` are optional; when any finish has one, the deck page lists every finish under the medals. `players` lets the Points page check the kicker (for example, 2nd at a League Challenge only pays with 4+ players).

The Points page adds up every deck's `results`. A finish with a deck that isn't on the site goes in the `extra` list in `data/championship.json` (`deckName`, plus `guide` with an archetype id to link its guide). When a new season starts, update the CP tables, BFLs and `season`/`start` there.

### Log real games

Add results to the deck's `record` list and the deck page shows them in the "Your games" column:

```json
"record": [
  { "opp": "mega-rayquaza", "w": 2, "l": 1, "t": 0, "event": "League Cup", "date": "2026-11-22" }
]
```

Each entry also shows in the page's "Your games" list, newest first, with an optional `note`. A deck outside the meta goes in as `"opp": null` with `"oppName"`; it shows in the list but not in a matchup row. A deck testing a situational card can set `"tech": "Chesnaught"` and mark each game `"tech": "played"`, `"missed"` (wanted but not in play) or `"skipped"` (not needed); the page counts how often it made it into play when wanted. Two test builds of the same deck can point at each other with `"compare": "<other deck id>"`; each deck page then shows both records side by side, by opponent.

## Update the meta

- `data/formats.json`: formats and set changes (release and tournament-legal dates). The countdown and format rail read this.
- `data/meta/<format>.json`: the top 10 (`top`) and ranks 11 to 20 (`next`, with its own `nextCaptured` date) with shares from Limitless and Trainer Hill, and the matchup matrices. `events` lists major events newest first (the meta page shows the first): `top` rows are `[place, player, country, deck id]`, a deck outside the archetypes gets a display name in `labels`, and `note` prints under the list.
- `data/archetypes.json`: one profile per meta deck: how it plays, how to beat it, a sample list, and the simulator model. The guide pages' matchup notes are worked out from these profiles by `assets/js/insights.js`, so getting HP, damage, Weakness, prizes and flags right there is what keeps the guides right.

After changing meta data or archetype models, run `node tools/calibrate.mjs` to re-check the simulator against real results. It rewrites `data/sim-calibration.json`.

## Write or update a guide

Each top-20 deck (the meta file's `top` and `next` lists) has a Markdown file, `data/guides/<archetype id>.md`. The page turns every `## ` heading into a numbered chapter. Start the file with:

```
---
list: [Player, place at Event](https://limitlesstcg.com/decks/list/…)
updated: 2026-11-25
---
```

Chapters `At a glance`, `The list`, `Card by card`, `Playthroughs` and `Matchup cheat sheet` are required (`node tools/check.mjs` checks them). Two special blocks:

- ` ```decklist ` holds the 60 in TCG Live export form (`Pokémon: 19`, then `4 Dreepy TWM 128` lines). It renders as three columns with a copy button and must add up to 60.
- ` ```play ` is a playthrough: one line each for `setup:`, `you 1:`, `opp 1:` and so on, and a `lesson:`. It renders as a turn-by-turn timeline.

Everything else is plain Markdown (paragraphs, `-` and `1.` lists, `>` callouts, tables, **bold**, links). Keep every number to the card text on Limitless, and say "estimate" where something is one.

## Matchup cheat sheets

A deck with `"cheatsheet": true` in its file gets a cheat sheet from `data/cheatsheets/<deck id>.md`:

```
---
title: Hydrapple cheat sheet
updated: 2026-12-04
credit: Plans draw on [a guide](https://…), adapted to this list.
---

Intro Markdown: rules for every game, a damage table, anything that applies to every matchup.

## The Pults {violet}

One or two sentences on what this type of matchup has in common.

### Dragapult {dragapult second}

- **Plan:** The whole game plan in one sentence.
- **Setup:** What to bench, hold or lead with.
- **Attack:** What attacks, into what, and the number.
- **Prizes:** Which KOs add up to six.
- **Watch:** Their threat and your answer.
```

Each `## ` heading is a type of matchup; its tone in braces colors the group (violet, orange, sky, rose, green, plum, sand, yellow or gray). Each `### ` heading is one meta deck, with its archetype id and the turn order to pick (`first` or `second`) in braces, then exactly those five steps in that order (the page shows each label in a gutter, bolds the plan and shows the turn order as a tag). `credit` is optional and shows under the title; use it whenever the plans lean on someone else's guide. `tech` is optional too: for a deck with a situational card or line (`tech: Chesnaught`), add `build`, `maybe` or `skip` after the turn order on every row (`### Crustle {crustle first build}`), and the page shows it as a tag ("Build Chesnaught", "Chesnaught: maybe", "Skip Chesnaught"). The page adds the win rate, games and meta rank from the meta file, so don't write those in the notes. `node tools/check.mjs` checks that every top-20 deck of the deck's format has a row. Keep every number to card text, with Weakness, Resistance and doubled Energy worked in.

## Streamed matches

`data/streams.json` lists matches from the "Latest stream matches" table on each deck's Limitless page (`https://limitlesstcg.com/decks/<limitlessId>`; the ids are in `data/archetypes.json`). Each match has the event, round, both players with their archetype ids (or `null` and a `label` for decks outside the top 20), the score from player one's side, and the video link with its timestamp. When Limitless's own link is broken, leave `video` as `null`, put the timestamp in seconds in `t`, and give the event a `page` (its Limitless stream page) so the site links there instead.

## How the simulator works

Each simulated game is a race to six prizes between two deck models. Your deck comes online when a goldfish of your actual 60 cards says it does (opening hands, search, evolutions, Energy). Meta decks use hand-built profiles. The sim tracks which factors show up in won and lost games: faster setup, prize trade, one-hit KOs, gust and spread prizes, damage walls, ability locks, disruption.

It's a model, not the real game. Checked against real Limitless matchups between the top 10 decks, it picks the favored side about 4 times in 5 but is still off by around 7 points on average, so its raw numbers are pulled about two-thirds of the way toward 50% before they're shown (the exact factor is in `data/sim-calibration.json`). The real-data columns are the score; the sim is for understanding why.

### Full-game simulator (separate tool)

`tools/ptcg-sim/` plays whole games card by card on [ct-engine](https://github.com/chenxiao-guan/ct-engine), an MIT-licensed Rust rules engine. A look-ahead pilot plays both decks without seeing hidden cards. The site doesn't use it. Run `tools/ptcg-sim/setup.sh` once. Then, from that folder, run `./target/release/run <deck A> <deck B> 400 2 --samples 48` for one matchup, or `./target/release/gauntlet <deck> decks/meta/order.txt 100 2 --cfg samples=64` for the current top 20. Its README covers the pilot and its settings, the deck files and their plan lines, the local engine fixes (Meganium's Wild Growth, Rabsca, Rare Candy, Crustle, Night Joker, Talonflame ex, Academy at Night, Ciphermaniac's Codebreaking, Trifrost) and which matchups it gets close to real results.

## Sources

- Limitless: https://limitlesstcg.com and https://play.limitlesstcg.com
- Trainer Hill: https://www.trainerhill.com
