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

use ct_core::action::Action;
use ct_core::cards::card_def;
use ct_core::effect::get_slot;
use ct_core::rng::Rng;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::{CardDefId, CardKind, SlotRef};
use ct_sets::{init_standard, parse_ptcgl_decklist};
use ptcgsim::fast_policy;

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
}
