# Hydrapple Atlanta 60 vs the top 20, stronger bot (December 20, 2026)

The same gauntlet as `2026-12-20-hydrapple-atlanta-vs-meta.md`, rerun after the bot and engine work described in the README.

- **Settings:** `gauntlet decks/hydrapple-atlanta-ian.txt decks/meta/order.txt 100 2 --cfg samples=64 --seed 11`
  - 100 games per deck. Seats alternate, and the coin flip decides who goes first.
  - Deck plans, nudges and the smart look-ahead are on (the defaults).
  - It took 74 minutes on 2 cores.
- **Engine:** every fix in `engine-fixes.patch`: Wild Growth, Rabsca, Rare Candy, Crustle, Night Joker, Talonflame ex as a Stage 2, Academy at Night, Ciphermaniac's Codebreaking and Trifrost.
- **Real:** Ogerpon Meganium Hydrapple's Limitless online record against each deck, as in the first results file (from `data/meta/tef-dlr.json`, captured November 24 to 26; a tie counts as a third of a win; games in brackets).
- **First run:** the sim's result in the first gauntlet the same morning (`--samples 48`, first four engine fixes, no deck plans).

| Deck | Share | Sim win | First | Second | Real | Sim − real | First run |
|---|---|---|---|---|---|---|---|
| dragapult | 8.79% | 49% | 48% (23/48) | 50% (26/52) | 48% (516) | +1 | 62% |
| mega-rayquaza | 6.62% | 52% | 52% (25/48) | 52% (27/52) | 56% (362) | −4 | 51% |
| basic-box | 5.58% | 62% | 67% (32/48) | 58% (30/52) | 63% (296) | −1 | 62% |
| n-zoroark | 4.96% | 84% | 90% (43/48) | 79% (41/52) | 72% (116) | +12 | 94% |
| slowking | 4.75% | 89% | 85% (41/48) | 92% (48/52) | 58% (161) | +31 | 94% |
| mega-excadrill | 4.30% | 44% | 42% (20/48) | 46% (24/52) | 60% (66) | −16 | 49% |
| ogerpon-meganium-hydrapple | 4.25% | 47% | 52% (25/48) | 42% (22/52) | 50% (100) | −3 | 47% |
| alakazam-dudunsparce | 3.60% | 42% | 46% (22/48) | 38% (20/52) | 39% (147) | +3 | 49% |
| talonflame-dusknoir | 3.10% | 54% | 52% (25/48) | 56% (29/52) | 53% (148) | +1 | 81% |
| dhelmise | 2.57% | 75% | 73% (35/48) | 77% (40/52) | 61% (87) | +14 | 81% |
| mega-lucario | 2.45% | 48% | 60% (29/48) | 37% (19/52) | 46% (59) | +2 | 56% |
| rockets-honchkrow | 2.38% | 65% | 62% (30/48) | 67% (35/52) | 65% (34) | 0 | 69% |
| crustle | 2.22% | 49% | 56% (27/48) | 42% (22/52) | 33% (120) | +16 | 52% |
| lucario-hariyama | 2.21% | 61% | 60% (29/48) | 62% (32/52) | — | | 65% |
| festival-lead | 1.92% | 83% | 81% (39/48) | 85% (44/52) | 44% (41) | +39 | 88% |
| dragapult-dudunsparce | 1.90% | 51% | 58% (28/48) | 44% (23/52) | 48% (112) | +3 | 44% |
| dragapult-blaziken | 1.81% | 46% | 50% (24/48) | 42% (22/52) | 46% (33) | 0 | 55% |
| cynthias-garchomp | 1.68% | 73% | 77% (37/48) | 69% (36/52) | — | | 81% |
| greninja | 1.63% | 40% | 42% (20/48) | 38% (20/52) | 49% (39) | −9 | 52% |
| lopunny-dudunsparce | 1.63% | 38% | 42% (20/48) | 35% (18/52) | 49% (51) | −11 | 43% |

Share-weighted sim win rate: 58.0% (first run: 65.1%). Out of 100 games, one standard error is about 5 points.

## How close to real

Across the 18 decks with real data, the average gap between sim and real is 9.2 points. It was 13.8 in the first run and 13.0 after deck plans and nudges were added.

- **Within 5 points (10 decks):** Dragapult, Mega Rayquaza, Basic Box, the mirror, Alakazam Dudunsparce, Talonflame Dusknoir, Mega Lucario, Rocket's Honchkrow, Dragapult Dudunsparce and Dragapult Blaziken. Dragapult moved from 14 points off to 1, and Talonflame Dusknoir from 28 to 1.
- **Within 10:** Greninja (−9).
- **Still off:**
  - Festival Lead (+39) and Slowking (+31): the bot still plays these combo decks badly. In logged games, Festival Lead attacks too rarely, and Slowking seldom lines up Seek Inspiration on Kyurem or Zeraora. The Festival Lead row has only 41 real games.
  - Crustle (+16), Dhelmise (+14) and N's Zoroark (+12): too kind to Ian's deck, by less than before.
  - Mega Excadrill (−16) and Lopunny Dudunsparce (−11): harder on Ian's deck than real results. Both real rows have under 70 games.
