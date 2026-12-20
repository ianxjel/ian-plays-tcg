# Notes for Claude

This repo is Ian's Pokémon TCG site: a static site (no build, no dependencies) that reads JSON from `data/`. See README.md for the layout.

## Research sources

Use both Limitless and Trainer Hill for meta data.

- Limitless online results for a format: `https://play.limitlesstcg.com/decks?format=standard&set=<SET>` (e.g. `DLR`). Each deck has `/matchups` with the same query string.
- Limitless major events: `https://limitlesstcg.com/decks`. Tournament pages can be stale copies for a day after decklists post; a card's decklists page (e.g. `limitlesstcg.com/cards/MEG/114/decklists` for Boss's Orders) lists the newest event's placings and decks first. Add each major to the meta file's `events` (newest first).
- Card text: search `limitlesstcg.com` for the card (card pages may not fetch directly; search snippets include the text).
- Trainer Hill renders in the browser, so fetching returns "Loading…". Use web search restricted to `trainerhill.com` (e.g. "trainerhill decklist <deck> matchups"); the indexed snippets contain the matchup rows and meta shares. Trainer Hill counts a tie as one third of a win.

## Adding one of Ian's decks

1. Save the TCG Live export and run `node tools/new-deck.mjs <id> "<name>" <file> [format]`.
2. Look up card text for every Pokémon and fill `pokemon` (hp, ex, evolvesFrom), `lines`, and `model` (attackers with HP, prizes, type, Weakness, Energy attached, damage; easy gust targets on the bench; `setupFragility` for evolution decks). Copy the shape of `data/decks/example-hammerpult.json`.
3. Set `archetypeRef` to the closest meta deck id if there is one.
4. Run `node tools/sim-cli.mjs <id>` and use its output plus the archetype profiles to write `gameplan` and `matchups` (setup, turns, tips) for each top-10 deck. Keep claims to card text and real data; say "estimate" where it is one.
5. Tournament finishes go in `results` (`{ place, event, date?, players?, note? }`, `event` one of the names in `data/championship.json`); game-by-game scores go in `record`. When Ian sends a game log, ask him which decklist he played (for example Hydrapple Atlanta or Dragapult Toucannon, or the Hydrapple Chesnaught or Hydrapple Rabsca test build) before logging it, unless he has said. The Points page (`points.html`) counts CP and BFL from these.
6. Run `node tools/check.mjs` (must pass), then commit. Ask Ian whether to push to `main` or open a PR if he hasn't said.

Don't add Ian's decks from the claude.ai project docs unless he asks.

## Cheat sheets

Ian's decks can have a printable matchup cheat sheet: `data/cheatsheets/<deck id>.md` (format in README.md), shown at `cheatsheet.html?id=<deck id>` and linked from the deck page when the deck file has `"cheatsheet": true`.
- Group the top 20 by type of matchup (deck family, or what the matchup turns on: Pyroduct, single-prize attackers, Weakness, walls), each group with a tone and a one- or two-sentence note.
- Each deck row is an action plan, from the deck's point of view: `- **Plan:**`, `- **Setup:**`, `- **Attack:**`, `- **Prizes:**`, `- **Watch:**`, in that order (check.mjs enforces it). Start lines with what to do, put the number inside the step, and keep each to about one printed line. Every number from card text, with Weakness (×2), Resistance (−30) and any Energy doubling worked in; say when a number doesn't need the deck's engine; recompute each one before committing.
- Each deck heading carries the turn order to pick: `### Dragapult {dragapult second}` (check.mjs enforces `first` or `second`). A sheet with `tech: <card>` in its front matter also says on every row whether to build it: `{crustle first build}`, `maybe` or `skip`.
- When Ian shares someone else's guide, fold its insights into the plans in your own words, adapted to his list (skip advice that needs cards he doesn't play), and credit it in the `credit` front matter. Don't copy its text, and don't commit or upload the guide itself.
- Win rates, games and rank come from the meta file; don't write them in the notes.
- When the top 20 changes, add rows for new decks and remove old ones (`node tools/check.mjs` fails until every top-20 deck has a row). Then print it (headless Chrome `--print-to-pdf`) and check it still fits on two pages.

## Full-game simulator

`tools/ptcg-sim/` is a Rust self-play simulator on ct-engine (`setup.sh` clones it at a pinned commit and applies `engine-fixes.patch`). Opponent lists for the current top 20 are in `tools/ptcg-sim/decks/meta/` with `order.txt` (rank and share); refresh them when the meta file's top 20 changes, and give each list its `# attackers:` plan line from `data/archetypes.json` (plus `# library:` for a copy-attack deck like Slowking). ct-engine's `TODO(engine)` notes are unreliable in both directions, so test a deck's key cards in play (extend `src/bin/check_mechanics.rs`) and add fixes to `engine-fixes.patch`. Use `--samples 48` or more (`--cfg samples=64` for gauntlets), A/B test pilot changes with `--b-cfg` in mirrors before keeping them, report results as estimates with the turn-order split and game counts, and compare each matchup with the real Limitless/Trainer Hill rows before trusting it (see the Limits section of its README).

## Merging

Ian always allows merging: open a PR and merge it yourself once `node tools/check.mjs` passes.

## Championship Points

`data/championship.json` holds the season's CP tables (placements, CP, kickers), Best Finish Limits per group, the Worlds invite note and the 140th-place line (`worlds.line`: CP and date; update it from the leaderboard before each major), with sources. Logic is in `assets/js/cp.js`. Check the tables against pokemon.com at the start of each season.

## Refreshing the meta

- When a new set becomes legal: add a format to `data/formats.json`, add `data/meta/<format>.json` with the new top 10 and the Limitless matchup rows, add any new archetypes to `data/archetypes.json`, then run `node tools/calibrate.mjs`.
- Ranks 11 to 20 go in the meta file's `next` list (same row shape as `top`, with `nextCaptured` for their capture date). Add Limitless rows for each of them against all 20 decks; challengers on every guide page stay the top 10, and `tools/calibrate.mjs` reads only `top`.
- Keep `setChanges` in `data/formats.json` current; mark unconfirmed dates with `"confirmed": false`.
- Matrix rows are `[rowDeck, colDeck, wins, losses, ties]` (Trainer Hill rows add a sixth field: `"meta"` or `"deck"` for which page they came from).

## Guide pages

Each top-20 deck (`top` plus `next`) has a written guide in `data/guides/<id>.md` (format in README.md). When the top 20 changes, write a guide for each new deck from its best recent list on Limitless: fetch the list, then the card text for every Pokémon and every Trainer you describe (`limitlesstcg.com/cards/<SET>/<number>` fetches once the URL has appeared in a search or list page). Three playthroughs per guide, each legal turn by turn, with the arithmetic checked. Update `data/streams.json` from each deck's Limitless page ("Latest stream matches"), and add the new decks to any cheat sheet in `data/cheatsheets/`. Run `node tools/check.mjs`, then read the rendered page.

`guide.html?id=<archetype>` builds its matchup notes from `data/archetypes.json` with the rules in `assets/js/insights.js`. When you add or edit an archetype, fill the fields those rules read:
- attackers: `hp`, `prizes`, `type`, `weakness`, `resist`, `ex`, `energy` (usually attached), `dmg`, `spread` + `spreadName`, `counters`, `immuneEx` + `wallLockedBy`, `grantWeakness`.
- model: `locks`, `reliesOn`, `disrupt`, `snipe`, `bench` (with `p`, `pIf`, `line`, `effectImmune`), `setupFragility`, `energyFragility`, `handFragility`.
- `engine`: plain words for what a lock shuts off (e.g. `{ "evolved": "Drakloak's Recon Directive" }`).
Then read the generated notes for every pair (node one-liner calling `matchupNotes`) and fix any profile number that produces a wrong claim.
