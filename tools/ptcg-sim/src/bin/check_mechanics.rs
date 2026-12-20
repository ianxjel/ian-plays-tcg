//! check_mechanics: plays quick random-policy games and counts whether cards whose
//! code is easy to get wrong actually work. Each line says what it measured, so a
//! broken card shows up as a zero (or a non-zero where it should be zero).
//!
//! - Rabsca's Spherical Shield (local patch): Phantom Dive counters on a Bench with Rabsca.
//! - Rare Candy (local patch): legal whenever an older Abra and an Alakazam are ready.
//! - Forest of Vitality: Pokémon played this turn can evolve.
//! - Crustle's Mysterious Rock Inn (local patch): damage from Pokémon ex to Crustle.
//! - Seaking's Festival Lead: second attacks in a turn.
//! - Talonflame ex's Excited Dive: not modelled (ct-engine has Talonflame ex as a Basic).
//! - Talonflame ex counts as a Stage 2 (local patch): one Ignition Energy pays Talon Hunt.
//! - N's Zoroark ex's Night Joker (local patch): copies a benched N's Pokémon's attack.
//! - Academy at Night (local patch): the player picks the card to put on top.
//! - Ciphermaniac's Codebreaking (local patch): the two cards stay on top, and are known.
//! - Kyurem's Trifrost (local patch): three different Pokémon.
//! - Chesnaught's Needly Armor (local patch): counters on the Attacking Pokémon.
//! - Briar (local patch): only at 2 prizes, and only on the turn it is played.
//! - Bug Catching Set (local patch): Grass Pokémon as well as Basic Grass Energy.
//! - Celebi's Traverse Time (local patch): only Grass Pokémon and Stadiums.
//! - Hydrapple ex's Ripening Charge (local patch): the Energy can go to any Pokémon.
//! - Unfair Stamp (local patch): only after a Knock Out in the opponent's last turn; hands become 5 and 2.

use ct_core::action::Action;
use ct_core::cards::card_def;
use ct_core::effect::get_slot;
use ct_core::rng::Rng;
use ct_core::effect::query_provided_energy_ext;
use ct_core::pending::PendingStep;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::{CardDefId, CardKind, SlotRef};
use ct_sets::{init_standard, parse_ptcgl_decklist};
use ptcgsim::{describe, fast_policy};

fn deck(p: &str) -> [CardDefId; 60] {
    parse_ptcgl_decklist(&std::fs::read_to_string(p).unwrap()).unwrap()
}
fn name_at(g: &GameState, p: u8, si: usize) -> &'static str {
    get_slot(g, p, SlotRef::from_index(si).unwrap())
        .top_card()
        .map(|c| card_def(g.cards[c as usize].def_id).name)
        .unwrap_or("")
}
fn bench_damage(g: &GameState, p: u8) -> i64 {
    (1..9).map(|s| get_slot(g, p, SlotRef::from_index(s).unwrap()).damage as i64).sum()
}

/// Play `n` fast-policy games of A (seat 0) vs B, calling `f` before every action.
fn games(a: &[CardDefId; 60], b: &[CardDefId; 60], n: u64, mut f: impl FnMut(&GameState, usize)) {
    for seed in 0..n {
        let mut g = GameState::new(*a, *b, seed);
        let mut rng = Rng::from_seed(seed * 7 + 1);
        while !g.is_over() {
            let act = fast_policy(&g, &mut rng);
            if act == usize::MAX {
                break;
            }
            f(&g, act);
            g.step_index(act).unwrap();
        }
    }
}

fn main() {
    init_standard();
    let ian = deck("decks/hydrapple-atlanta-ian.txt");
    let drag = deck("decks/meta/dragapult.txt");

    // Rabsca vs Phantom Dive
    let (mut with_n, mut with_d, mut without_n, mut without_d) = (0, 0i64, 0, 0i64);
    games(&ian, &drag, 600, |g, act| {
        if g.acting_player() != Some(1) {
            return;
        }
        if let Some(Action::Attack(i)) = Action::decode(act) {
            let atk = card_def(g.cards[g.players[1].active.top_card().unwrap() as usize].def_id);
            if atk.attacks[i as usize].name != "Phantom Dive" {
                return;
            }
            let rabsca = (0..9).any(|s| name_at(g, 0, s) == "Rabsca");
            let before = bench_damage(g, 0);
            let mut g2 = g.clone();
            g2.step_index(act).unwrap();
            let mut r = Rng::from_seed(1);
            let mut k = 0;
            while g2.acting_player() == Some(1) && g2.pending.top().is_some() && k < 20 {
                let x = fast_policy(&g2, &mut r);
                if x == usize::MAX {
                    break;
                }
                g2.step_index(x).unwrap();
                k += 1;
            }
            let d = bench_damage(&g2, 0) - before;
            if rabsca {
                with_n += 1;
                with_d += d;
            } else {
                without_n += 1;
                without_d += d;
            }
        }
    });
    println!(
        "Rabsca: Phantom Dive Bench damage {:.0} with Rabsca in play ({} dives), {:.0} without ({} dives). Expect 0 with.",
        with_d as f64 / with_n.max(1) as f64, with_n, without_d as f64 / without_n.max(1) as f64, without_n
    );

    // Rare Candy for Alakazam
    let ala = deck("decks/meta/alakazam-dudunsparce.txt");
    let (mut cond, mut legal) = (0, 0);
    games(&ala, &ian, 300, |g, _| {
        if g.acting_player() != Some(0) || g.pending.top().is_some() || g.phase != GamePhase::PlayerTurn || g.turn < 3 {
            return;
        }
        let hand: Vec<&str> = g.players[0].hand.as_slice().iter().map(|&c| card_def(g.cards[c as usize].def_id).name).collect();
        let Some(ci) = hand.iter().position(|n| *n == "Rare Candy") else { return };
        let old_abra = (0..9).any(|s| {
            let sl = get_slot(g, 0, SlotRef::from_index(s).unwrap());
            name_at(g, 0, s) == "Abra" && sl.played_turn < g.turn
        });
        if hand.contains(&"Alakazam") && old_abra {
            cond += 1;
            let m = g.legal_mask();
            if (0..m.len()).any(|i| m[i] && matches!(Action::decode(i), Some(Action::SelectHand(h)) if h as usize == ci)) {
                legal += 1;
            }
        }
    });
    println!("Rare Candy: playable in {legal} of {cond} turns with an older Abra and Alakazam in hand. Expect all.");

    // Forest of Vitality
    let mut fresh_evos = 0;
    games(&ian, &drag, 300, |g, _| {
        if g.acting_player() != Some(0) || g.pending.top().is_some() {
            return;
        }
        let forest = g.stadium.map(|(_, c)| card_def(g.cards[c as usize].def_id).name == "Forest of Vitality").unwrap_or(false);
        if !forest {
            return;
        }
        let m = g.legal_mask();
        for i in 0..m.len() {
            if let (true, Some(Action::PlayHandOnSlot { hand_idx, slot_idx })) = (m[i], Action::decode(i)) {
                let c = g.players[0].hand.get(hand_idx as usize).unwrap();
                let sl = get_slot(g, 0, SlotRef::from_index(slot_idx as usize).unwrap());
                if card_def(g.cards[c as usize].def_id).kind == CardKind::Pokemon && sl.played_turn == g.turn {
                    fresh_evos += 1;
                }
            }
        }
    });
    println!("Forest of Vitality: {fresh_evos} legal evolutions of Pokémon played that turn. Expect many.");

    // Crustle vs Pokémon ex
    let crustle = deck("decks/meta/crustle.txt");
    let (mut hits, mut dmg, mut kos) = (0, 0i64, 0);
    games(&ian, &crustle, 300, |g, act| {
        if g.acting_player() != Some(0) || !matches!(Action::decode(act), Some(Action::Attack(_))) {
            return;
        }
        let atk = card_def(g.cards[g.players[0].active.top_card().unwrap() as usize].def_id);
        if atk.prize_value >= 2 && name_at(g, 1, 0) == "Crustle" {
            let before = g.players[1].active.damage as i64;
            let mut g2 = g.clone();
            g2.step_index(act).unwrap();
            hits += 1;
            if name_at(&g2, 1, 0) == "Crustle" {
                dmg += g2.players[1].active.damage as i64 - before;
            } else {
                kos += 1;
            }
        }
    });
    println!("Crustle: {hits} attacks by Pokémon ex into Crustle did {dmg} damage and {kos} Knock Outs. Expect 0 and 0.");

    // Festival Lead and Talonflame ex
    let fest = deck("decks/meta/festival-lead.txt");
    let mut doubles = 0;
    let (mut turn, mut count) = (u16::MAX, 0);
    games(&fest, &ian, 300, |g, act| {
        if g.turn != turn {
            turn = g.turn;
            count = 0;
        }
        if g.acting_player() == Some(0) && matches!(Action::decode(act), Some(Action::Attack(_))) {
            count += 1;
            if count == 2 {
                doubles += 1;
            }
        }
    });
    println!("Festival Lead: {doubles} turns with a second attack. Expect more than 0.");

    let talon = deck("decks/meta/talonflame-dusknoir.txt");
    let mut dives = 0;
    games(&talon, &ian, 300, |g, act| {
        if g.acting_player() != Some(0) || !matches!(Action::decode(act), Some(Action::UseAbility(_))) {
            return;
        }
        let before = (1..9).filter(|&s| name_at(g, 0, s) == "Talonflame ex").count();
        let mut g2 = g.clone();
        g2.step_index(act).unwrap();
        if (1..9).filter(|&s| name_at(&g2, 0, s) == "Talonflame ex").count() > before {
            dives += 1;
        }
    });
    println!("Talonflame ex: put onto the Bench by Excited Dive {dives} times. ct-engine treats it as a Basic, so 0 is expected: it is benched from hand instead.");

    // Talonflame ex with one Ignition Energy.
    let talon = deck("decks/meta/talonflame-dusknoir.txt");
    let (mut one_card, mut paid) = (0, 0);
    games(&talon, &ian, 300, |g, _| {
        if g.acting_player() != Some(0) || g.pending.top().is_some() || name_at(g, 0, 0) != "Talonflame ex" {
            return;
        }
        let slot = get_slot(g, 0, SlotRef::Active);
        if slot.energies.len() == 1 && card_def(g.cards[slot.energies.as_slice()[0] as usize].def_id).name == "Ignition Energy" {
            one_card += 1;
            let (prov, any) = query_provided_energy_ext(g, slot);
            if prov.iter().map(|&x| x as u32).sum::<u32>() + any as u32 >= 3 {
                paid += 1;
            }
        }
    });
    println!("Talonflame ex: {paid} of {one_card} looks with one Ignition Energy attached counted 3 Energy. Expect all.");

    // Night Joker
    let zor = deck("decks/meta/n-zoroark.txt");
    let (mut uses, mut copied, mut dealt) = (0, 0, 0i64);
    games(&zor, &ian, 300, |g, act| {
        if g.acting_player() != Some(0) || !matches!(Action::decode(act), Some(Action::Attack(_))) || !describe(g, act).starts_with("Use Night Joker") {
            return;
        }
        let eligible = (1..9).any(|si| {
            let n = name_at(g, 0, si);
            n.starts_with("N's ") && n != "N's Zoroark ex"
        });
        if !eligible {
            return;
        }
        uses += 1;
        let before: i64 = (0..9).map(|s| get_slot(g, 1, SlotRef::from_index(s).unwrap()).damage as i64).sum();
        let prizes = g.players[0].prizes_left();
        let mut g2 = g.clone();
        g2.step_index(act).unwrap();
        if matches!(g2.pending.top(), Some(PendingStep::ChooseAttack { .. })) {
            copied += 1;
        }
        let mut rng = Rng::from_seed(5);
        let mut k = 0;
        while !g2.is_over() && g2.acting_player() == Some(0) && g2.pending.top().is_some() && k < 30 {
            let x = fast_policy(&g2, &mut rng);
            if x == usize::MAX { break; }
            g2.step_index(x).unwrap();
            k += 1;
        }
        let after: i64 = (0..9).map(|s| get_slot(&g2, 1, SlotRef::from_index(s).unwrap()).damage as i64).sum();
        if after > before || g2.players[0].prizes_left() < prizes {
            dealt += 1;
        }
    });
    println!("N's Zoroark ex: Night Joker used {uses} times with another N's Pokémon on the Bench, copied an attack {copied} times, did damage or took a prize {dealt} times. Expect copied = uses and dealt > 0.");

    // Academy at Night and Ciphermaniac's Codebreaking
    let slk = deck("decks/meta/slowking.txt");
    let (mut academy, mut full_choice, mut cipher, mut cipher_known, mut trifrost, mut distinct) = (0, 0, 0, 0, 0, 0);
    games(&slk, &ian, 300, |g, act| {
        if g.acting_player() != Some(0) {
            return;
        }
        if g.pending.top().is_none() && matches!(Action::decode(act), Some(Action::UseStadium)) && g.stadium.map(|(_, c)| card_def(g.cards[c as usize].def_id).name == "Academy at Night").unwrap_or(false) {
            let hand = g.players[0].hand.len();
            if hand > 1 {
                academy += 1;
                let mut g2 = g.clone();
                g2.step_index(act).unwrap();
                let n = g2.legal_mask().iter().filter(|&&x| x).count();
                if n == hand {
                    full_choice += 1;
                }
            }
        }
        if g.pending.top().is_none() && matches!(Action::decode(act), Some(Action::SelectHand(_))) && describe(g, act) == "Play Ciphermaniac's Codebreaking" {
            let mut g2 = g.clone();
            g2.step_index(act).unwrap();
            let mut rng = Rng::from_seed(9);
            let mut k = 0;
            while g2.acting_player() == Some(0) && matches!(g2.pending.top(), Some(PendingStep::SearchDeck { .. })) && k < 5 {
                let mask = g2.legal_mask();
                let legal: Vec<usize> = (0..mask.len()).filter(|&i| mask[i] && i != 0).collect();
                if legal.is_empty() {
                    // Deck empty mid-search: only "done" is left.
                    if mask[0] { g2.step_index(0).unwrap(); }
                    break;
                }
                g2.step_index(legal[rng.gen_range(legal.len())]).unwrap();
                k += 1;
            }
            cipher += 1;
            let deck = g2.players[0].deck.as_slice();
            let known = g2.players[0].knowledge.known_deck_top.as_slice();
            let m = known.len().min(2);
            if m >= 1 && deck.len() >= m && deck[deck.len() - m..] == known[known.len() - m..] {
                cipher_known += 1;
            } else if std::env::var("DEBUG_CIPHER").is_ok() {
                eprintln!("cipher miss: deck {} known {:?} top {:?} pending {:?}", deck.len(), known, &deck[deck.len().saturating_sub(3)..], g2.pending.top());
            }
        }
        if g.pending.top().is_none() && matches!(Action::decode(act), Some(Action::Attack(_))) && describe(g, act).starts_with("Use Seek Inspiration") {
            let Some(pos) = g.players[0].deck.as_slice().iter().position(|&c| card_def(g.cards[c as usize].def_id).name == "Kyurem") else { return };
            let mut g2 = g.clone();
            let n = g2.players[0].deck.len();
            g2.players[0].deck.as_mut_slice().swap(pos, n - 1);
            g2.step_index(act).unwrap();
            if matches!(g2.pending.top(), Some(PendingStep::ChooseAttack { .. })) {
                let x = (0..g2.legal_mask().len()).find(|&i| g2.legal_mask()[i]).unwrap();
                g2.step_index(x).unwrap();
                trifrost += 1;
                if matches!(g2.pending.top(), Some(PendingStep::MultiTargetDamage { .. })) {
                    distinct += 1;
                }
            }
        }
    });
    println!("Academy at Night: {full_choice} of {academy} uses offered every card in hand. Expect all.");
    println!("Ciphermaniac's Codebreaking: {cipher_known} of {cipher} plays left the two chosen cards on top and known. Expect all.");
    println!("Kyurem's Trifrost (through Seek Inspiration): {distinct} of {trifrost} picked three different targets. Expect all.");

    // Needly Armor and Briar, from the Chesnaught test build.
    let ches = deck("decks/atlanta-variants/7-chesnaught-test-build.txt");
    let (mut hits, mut hits_g, mut armor_ok, mut briar_plays, mut briar_bad) = (0, 0, 0, 0, 0);
    games(&ches, &drag, 300, |g, act| {
        let me = g.acting_player();
        if me == Some(1) && g.pending.top().is_none() && matches!(Action::decode(act), Some(Action::Attack(_))) && name_at(g, 0, 0) == "Chesnaught" {
            let grass: u32 = get_slot(g, 0, SlotRef::Active).energies.as_slice().iter()
                .filter(|&&e| card_def(g.cards[e as usize].def_id).energy_type == ct_core::types::EnergyType::Grass)
                .map(|&e| ct_core::effect::energy_card_units(g, e) as u32).sum();
            let before_att = get_slot(g, 1, SlotRef::Active).damage as u32;
            let before_def = get_slot(g, 0, SlotRef::Active).damage as u32;
            let mut g2 = g.clone();
            g2.step_index(act).unwrap();
            let mut rng = Rng::from_seed(3);
            let mut k = 0;
            while !g2.is_over() && g2.pending.top().is_some() && k < 40 {
                let x = fast_policy(&g2, &mut rng);
                if x == usize::MAX { break; }
                g2.step_index(x).unwrap();
                k += 1;
            }
            let damaged = get_slot(&g2, 0, SlotRef::Active).damage as u32 > before_def || name_at(&g2, 0, 0) != "Chesnaught";
            if damaged && grass > 0 && !g2.is_over() {
                hits += 1;
                hits_g += 1;
                let after_att = get_slot(&g2, 1, SlotRef::Active).damage as u32;
                // Either the attacker took 30 per Grass unit, or it was Knocked Out by it.
                // (An attacker that left the Active Spot, like Meowth ex after Tuck Tail, took them with it.)
                if after_att >= before_att + 30 * grass || get_slot(&g2, 1, SlotRef::Active).is_empty() || name_at(&g2, 1, 0) != name_at(g, 1, 0) || g2.players[0].prizes_left() < g.players[0].prizes_left() {
                    armor_ok += 1;
                } else if std::env::var("DEBUG_ARMOR").is_ok() {
                    eprintln!("armor miss: {} grass {grass} att {} -> {} def {} -> {} | {} vs {}", describe(g, act), before_att, after_att, before_def, get_slot(&g2, 0, SlotRef::Active).damage, name_at(g, 1, 0), name_at(&g2, 1, 0));
                }
            }
        }
        if me == Some(0) && g.pending.top().is_none() && matches!(Action::decode(act), Some(Action::SelectHand(_))) && describe(g, act) == "Play Briar" {
            briar_plays += 1;
            if g.players[1].prizes_left() != 2 {
                briar_bad += 1;
            }
        }
    });
    let _ = hits_g;
    println!("Chesnaught: {armor_ok} of {hits} attacks that damaged an Active Chesnaught with Grass attached put the counters back. Expect all.");
    println!("Briar: played {briar_plays} times, {briar_bad} of them when the opponent didn't have exactly 2 prizes. Expect 0.");

    // Bug Catching Set, Traverse Time and Ripening Charge in Ian's current list.
    let (mut bcs, mut bcs_poke, mut tt, mut tt_bad, mut rc, mut rc_bench) = (0, 0, 0, 0, 0, 0);
    let (mut stamps, mut stamp_bad, mut stamp_hands) = (0, 0, 0);
    games(&ian, &drag, 300, |g, act| {
        if g.acting_player() != Some(0) || g.pending.top().is_some() {
            return;
        }
        let label = describe(g, act);
        let mut g2 = g.clone();
        if label == "Play Bug Catching Set" {
            let n = g.players[0].deck.len();
            let top7_poke = g.players[0].deck.as_slice()[n.saturating_sub(7)..].iter().any(|&c| {
                let d = card_def(g.cards[c as usize].def_id);
                d.kind == CardKind::Pokemon && d.energy_type == ct_core::types::EnergyType::Grass
            });
            if !top7_poke { return; }
            bcs += 1;
            g2.step_index(act).unwrap();
            let mask = g2.legal_mask();
            let offered = (0..mask.len()).filter(|&i| mask[i]).any(|i| {
                let l = describe(&g2, i);
                ["Ogerpon", "Chikorita", "Applin", "Celebi", "Tapu Bulu", "Rellor", "Bayleef", "Meganium", "Dipplin", "Hydrapple", "Rabsca"].iter().any(|n| l.contains(n))
            });
            if offered { bcs_poke += 1; }
        }
        let mask0 = g.legal_mask();
        let tt_act = (0..mask0.len()).find(|&i| mask0[i] && matches!(Action::decode(i), Some(Action::Attack(_))) && describe(g, i).starts_with("Use Traverse Time"));
        if let (Some(ta), true) = (tt_act, tt < 300) {
            let mut g2 = g.clone();
            tt += 1;
            g2.step_index(ta).unwrap();
            let mask = g2.legal_mask();
            for i in 0..mask.len() {
                if !mask[i] { continue; }
                if let Some(Action::SelectDeck(d)) = Action::decode(i) {
                    let c = g2.players[0].deck.as_slice()[d as usize];
                    let def = card_def(g2.cards[c as usize].def_id);
                    let ok = (def.kind == CardKind::Pokemon && def.energy_type == ct_core::types::EnergyType::Grass)
                        || (def.kind == CardKind::Trainer && def.trainer_kind == Some(ct_core::types::TrainerKind::Stadium));
                    if !ok { tt_bad += 1; break; }
                }
            }
        }
        if label == "Play Unfair Stamp" {
            stamps += 1;
            if !(g.players[0].last_ko_turn != 0 && g.players[0].last_ko_turn + 1 == g.turn) {
                stamp_bad += 1;
            }
            let mut g3 = g.clone();
            g3.step_index(act).unwrap();
            let mut k = 0;
            let mut r = Rng::from_seed(1);
            while g3.pending.top().is_some() && k < 10 {
                let x = fast_policy(&g3, &mut r);
                if x == usize::MAX { break; }
                g3.step_index(x).unwrap();
                k += 1;
            }
            if g3.players[0].hand.len() == 5.min(g3.players[0].hand.len() + g3.players[0].deck.len()) && g3.players[1].hand.len() == 2 {
                stamp_hands += 1;
            }
        }
        let mut g2 = g.clone();
        if label == "Use Hydrapple ex's ability" && g.players[0].bench_count() > 0 {
            rc += 1;
            g2.step_index(act).unwrap();
            let mask = g2.legal_mask();
            if let Some(h) = (0..mask.len()).find(|&i| mask[i] && matches!(Action::decode(i), Some(Action::SelectHand(_)))) {
                g2.step_index(h).unwrap();
                let m2 = g2.legal_mask();
                if (0..m2.len()).any(|i| m2[i] && matches!(Action::decode(i), Some(Action::SelectSlot(s)) if s > 0)) {
                    rc_bench += 1;
                }
            }
        }
    });
    println!("Bug Catching Set: offered a Grass Pokémon in {bcs_poke} of {bcs} plays with one in the top 7. Expect all.");
    println!("Celebi's Traverse Time: {tt_bad} of {tt} uses offered a card that isn't a Grass Pokémon or a Stadium. Expect 0.");
    println!("Unfair Stamp: played {stamps} times, {stamp_bad} without a Knock Out in the opponent's last turn; hands were 5 and 2 after {stamp_hands}. Expect 0 and all.");
    println!("Hydrapple ex's Ripening Charge: could attach to the Bench in {rc_bench} of {rc} uses with a Benched Pokémon. Expect all.");
}
