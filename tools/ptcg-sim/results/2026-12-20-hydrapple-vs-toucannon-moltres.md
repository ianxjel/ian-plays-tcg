# Hydrapple Atlanta vs Dragapult Toucannon, with and without Moltres (December 20, 2026)

Ian asked whether to switch from Hydrapple to Dragapult Toucannon for Atlanta in case Moltres spreads through Dragapult decks. Both of his lists were run against the top 20 twice. The first run used the normal field. The second used a worst-case field where every Dragapult build plays a Moltres.

- **Decks:** `decks/atlanta-variants/1-current.txt` (the current Atlanta 60) and `decks/dragapult-toucannon-ian.txt` (the list Ian sent December 20, which has one Moltres).
- **Moltres field:** `decks/meta/order-moltres.txt` has the same top 20 and shares as `order.txt`. Dragapult, Dragapult Dudunsparce and Dragapult Blaziken each swap one card for Moltres PFL 14 (`decks/moltres-field/`). It is a worst case, not real lists.
- **Settings:** `gauntlet <deck> <order> 10 2 --cfg samples=32 --seed 21 --total 800`. That is 806 games per run, split by meta share (from 104 against Dragapult down to 20 against the smallest decks). Every engine fix in `engine-fixes.patch` was in, including Bug Catching Set, Traverse Time, Ripening Charge and Unfair Stamp.
- **Paired games:** with the same seed and deck, the games against non-Dragapult decks come out the same in both fields. So the difference between the two fields shows up only in the Dragapult rows.

## Share-weighted win rate (estimates, ± one standard error)

| Deck | Normal field | Moltres field | Without Slowking and Festival Lead (Moltres field) | Going first / second (Moltres field) |
|---|---|---|---|---|
| Hydrapple Atlanta | 62.7% ± 1.6 | 62.4% ± 1.6 | 59.1% ± 1.7 | 64.1% / 59.9% |
| Dragapult Toucannon | 59.8% ± 1.6 | 60.4% ± 1.6 | 57.8% ± 1.7 | 63.7% / 55.8% |

- **Moltres barely moves either deck overall.** Dragapult builds are about 18% of the top 20, so even a few points lost against them is worth well under one point overall. An earlier 200-game test put Moltres at about 4 points against Owyn's Dragapult list for Ian's Hydrapple (57.5% vs 53.0%).
- **Hydrapple stays 2 to 3 points ahead in both fields.** That is about one standard error of the difference, so it isn't a clear win. It does mean the sim gives no reason to switch.

## Each matchup (win rate for Ian's deck)

| Deck | Share | Games | Hydrapple | Hydrapple, Moltres field | Toucannon | Toucannon, Moltres field |
|---|---|---|---|---|---|---|
| dragapult | 8.79% | 104 | 50% | 49% | 60% | 59% |
| mega-rayquaza | 6.62% | 78 | 50% | 50% | 44% | 44% |
| basic-box | 5.58% | 66 | 70% | 70% | 70% | 70% |
| n-zoroark | 4.96% | 58 | 83% | 83% | 84% | 84% |
| slowking | 4.75% | 56 | 95% | 95% | 88% | 88% |
| mega-excadrill | 4.30% | 50 | 54% | 54% | 24% | 24% |
| ogerpon-meganium-hydrapple | 4.25% | 50 | 48% | 48% | 48% | 48% |
| alakazam-dudunsparce | 3.60% | 42 | 50% | 50% | 45% | 45% |
| talonflame-dusknoir | 3.10% | 36 | 67% | 69% | 36% | 36% |
| dhelmise | 2.57% | 30 | 83% | 83% | 80% | 80% |
| mega-lucario | 2.45% | 30 | 57% | 57% | 67% | 67% |
| rockets-honchkrow | 2.38% | 28 | 79% | 79% | 82% | 82% |
| crustle | 2.22% | 26 | 46% | 46% | 85% | 85% |
| lucario-hariyama | 2.21% | 26 | 62% | 62% | 46% | 46% |
| festival-lead | 1.92% | 22 | 86% | 86% | 77% | 77% |
| dragapult-dudunsparce | 1.90% | 22 | 50% | 50% | 45% | 59% |
| dragapult-blaziken | 1.81% | 22 | 55% | 41% | 68% | 82% |
| cynthias-garchomp | 1.68% | 20 | 90% | 90% | 50% | 50% |
| greninja | 1.63% | 20 | 50% | 50% | 60% | 60% |
| lopunny-dudunsparce | 1.63% | 20 | 45% | 45% | 45% | 45% |

With 20 to 30 games, one standard error is 9 to 11 points, so only the big gaps mean much:

- **Toucannon is better against Crustle and Dragapult.** Its attacker is a single-prize Pokémon that isn't a Pokémon ex, so Crustle can't wall it.
- **Hydrapple is better against Mega Excadrill, Talonflame Dusknoir, Cynthia's Garchomp and Lucario Hariyama.**
- **Excadrill is suspect.** The real Dragapult record against Excadrill is much closer than the sim's 24% for Toucannon, so that row is probably too harsh.
- **Slowking and Festival Lead** are still far too kind to both decks (see the README's Limits).

## List variants (partial)

The comparison of Atlanta list versions was stopped after four of seven lists to run the comparison above. Same settings and seed:

| List | All 20 | Without Slowking and Festival Lead |
|---|---|---|
| Current (Dec 18): 3 Boss's Orders, 1 Celebi, 2 Dawn, Rellor/Rabsca, 13 Grass | 62.7% ± 1.6 | 59.5% ± 1.8 |
| Dec 17: 4th Ultra Ball instead of the 3rd Boss's Orders | 62.1% ± 1.6 | 59.1% ± 1.7 |
| Current with 2 Celebi / 1 Dawn | 58.8% ± 1.6 | 55.0% ± 1.8 |
| Current with 2 Grass instead of Rellor/Rabsca | 71.0% ± 1.5 | 69.0% ± 1.7 |

- **The 2 Grass result needs caution.** In 20 logged games against Dragapult, the bot attached Energy to Rellor 7 times, opened Rellor in the Active 3 times, and evolved into Rabsca only 4 times. Nothing in the bot's plan values Rabsca's Bench shield, so it plays the tech worse than Ian would. Some of that 8-point gap is the bot, and some is real: two more Grass add damage to Myriad Leaf Shower and Syrup Storm.
- **Not run yet:** the Dec 7 original and the two test builds.

## Rellor/Rabsca vs 2 Grass, with the bot taught to play Rabsca

After the run above, the deck files got a `# support: Rabsca=30; Rellor=12` line (see the README). With it, the bot gives Rellor and Rabsca no Energy and doesn't open with Rellor. It also searches for the line and values Rabsca in play. In 20 logged games against Dragapult, Energy on Rellor went from 7 times to 2, and Rellor got benched twice as often. Same settings and seed:

| List | All 20 | Without Slowking and Festival Lead | vs Dragapult (104 games) |
|---|---|---|---|
| Current, old bot | 62.7% ± 1.6 | 59.5% ± 1.8 | 50% |
| Current, Rabsca played properly | 62.1% ± 1.6 | 59.2% ± 1.7 | 58% |
| 2 Grass instead of Rellor/Rabsca | 71.0% ± 1.5 | 69.0% ± 1.7 | 70% |

- Playing Rabsca properly helps against Dragapult (+8, about one standard error), but it doesn't move the total.
- The 2-Grass version stays about 9 points ahead, around four standard errors. Its gains are spread across matchups where Rabsca does nothing (Basic Box, Alakazam, Mega Rayquaza, Lopunny, the mirror). That is what two more Grass for Myriad Leaf Shower and Syrup Storm, and more hits off Bug Catching Set, would do.
- It is the sim's strongest list result so far, but still an estimate. Top Hydrapple lists at Las Vegas ran 16 Grass.

