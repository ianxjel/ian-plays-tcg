# Hydrapple Atlanta 60 vs the top 20 (December 20, 2026)

- **Settings:** `gauntlet decks/hydrapple-atlanta-ian.txt decks/meta/order.txt 100 2 --samples 48 --seed 11`
  - 100 games per deck.
  - Seats alternate, and the coin flip decides who goes first.
  - It took 28 minutes on 2 cores.
- **Engine:** all three local fixes in `engine-fixes.patch` (Wild Growth, Rabsca, Rare Candy). The Crustle row was rerun after the fourth fix, Mysterious Rock Inn. Before that fix, Ian's 60 won 77 of 100 against it.
- **Real:** Ogerpon Meganium Hydrapple's Limitless online record against each deck. It is summed from `data/meta/tef-dlr.json` (captured November 24 to 26), with a tie counted as a third of a win.

| Deck | Share | Sim win | First | Second | Real | Sim − real |
|---|---|---|---|---|---|---|
| dragapult | 8.79% | 62% | 73% (35/48) | 52% (27/52) | 48% (516) | +14 |
| mega-rayquaza | 6.62% | 51% | 44% (21/48) | 58% (30/52) | 56% (362) | −5 |
| basic-box | 5.58% | 62% | 62% (30/48) | 62% (32/52) | 63% (296) | −1 |
| n-zoroark | 4.96% | 94% | 94% (45/48) | 94% (49/52) | 72% (116) | +22 |
| slowking | 4.75% | 94% | 96% (45/47) | 92% (48/52) | 58% (161) | +36 |
| mega-excadrill | 4.30% | 49% | 56% (27/48) | 42% (22/52) | 60% (66) | −11 |
| ogerpon-meganium-hydrapple | 4.25% | 47% | 42% (20/48) | 52% (27/52) | 50% (100) | −3 |
| alakazam-dudunsparce | 3.60% | 49% | 48% (23/48) | 50% (26/52) | 39% (147) | +10 |
| talonflame-dusknoir | 3.10% | 81% | 79% (38/48) | 83% (43/52) | 53% (148) | +28 |
| dhelmise | 2.57% | 81% | 71% (34/48) | 90% (47/52) | 61% (87) | +20 |
| mega-lucario | 2.45% | 56% | 60% (29/48) | 52% (27/52) | 46% (59) | +10 |
| rockets-honchkrow | 2.38% | 69% | 69% (33/48) | 69% (36/52) | 65% (34) | +4 |
| crustle | 2.22% | 52% | 56% (27/48) | 48% (25/52) | 33% (120) | +19 |
| lucario-hariyama | 2.21% | 65% | 71% (34/48) | 60% (31/52) | — | |
| festival-lead | 1.92% | 88% | 85% (41/48) | 90% (47/52) | 44% (41) | +44 |
| dragapult-dudunsparce | 1.90% | 44% | 46% (22/48) | 42% (22/52) | 48% (112) | −4 |
| dragapult-blaziken | 1.81% | 55% | 67% (32/48) | 44% (23/52) | 46% (33) | +9 |
| cynthias-garchomp | 1.68% | 81% | 83% (40/48) | 79% (41/52) | — | |
| greninja | 1.63% | 52% | 48% (23/48) | 56% (29/52) | 49% (39) | +3 |
| lopunny-dudunsparce | 1.63% | 43% | 40% (19/48) | 46% (24/52) | 49% (51) | −6 |

Out of 100 games, one standard error is about 5 points.

## How far to trust each row

The sim lands within 10 points of the real result for 10 of the 18 decks with data:

- Mega Rayquaza, Basic Box, the mirror, Rocket's Honchkrow, Dragapult Dudunsparce, Greninja and Lopunny Dudunsparce are within 6.
- Alakazam Dudunsparce, Mega Lucario and Dragapult Blaziken are within 10.

It is 19 points or more too kind to the Hydrapple side against six decks. Each of these decks wins with a combo or a lock that the generic pilot, or ct-engine, doesn't reproduce:

- Festival Lead
- Slowking
- Talonflame Dusknoir
- N's Zoroark
- Dhelmise
- Crustle

Don't use those six rows to make decisions.

Dragapult is 14 points high. The pilot plays Dragapult less well than people do. Use the Dragapult rows to compare two versions of your list against each other, not as a win rate.

The overall share-weighted number, 65%, is not meaningful while those six rows are off.
