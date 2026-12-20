//! cards <deck.txt>... : prints every card the engine resolved for each list (HP, Weakness,
//! attacks), and with two lists times 2,000 random-move games as a speed check.
use std::time::Instant;

use ct_core::cards::card_def;
use ct_core::rng::Rng;
use ct_core::state::GameState;
use ct_sets::{init_standard, parse_ptcgl_decklist};

fn main() {
    init_standard();
    let args: Vec<String> = std::env::args().collect();
    let mut decks = Vec::new();
    for path in &args[1..] {
        let text = std::fs::read_to_string(path).expect("read deck");
        match parse_ptcgl_decklist(&text) {
            Ok(d) => {
                println!("== {path}");
                let mut seen = std::collections::BTreeMap::new();
                for &id in d.iter() {
                    *seen.entry(id).or_insert(0) += 1;
                }
                for (id, n) in &seen {
                    let c = card_def(*id);
                    let atk: Vec<String> = c
                        .attacks
                        .iter()
                        .map(|a| format!("{}[{:?}]{}", a.name, a.cost, a.damage))
                        .collect();
                    println!(
                        "  {n} x #{id} {} {:?} {:?} hp{} weak{:?} res{:?} ret{} prize{} script{} {}",
                        c.name, c.kind, c.stage, c.hp, c.weakness, c.resistance, c.retreat_cost,
                        c.prize_value, c.script, atk.join(" | ")
                    );
                }
                decks.push(d);
            }
            Err(e) => println!("== {path}: ERROR {e}"),
        }
    }
    if decks.len() >= 2 {
        let n = 2000;
        let t = Instant::now();
        let mut steps = 0u64;
        let mut wins = [0u32; 3];
        for i in 0..n {
            let mut g = GameState::new(decks[0], decks[1], 1000 + i);
            let mut rng = Rng::from_seed(i ^ 0xBEEF);
            while !g.is_over() {
                let mask = g.legal_mask();
                let legal: Vec<usize> = (0..mask.len()).filter(|&k| mask[k]).collect();
                let pick = legal[rng.gen_range(legal.len())];
                g.step_index(pick).unwrap();
                steps += 1;
            }
            match g.winner {
                Some(ct_core::state::GameOutcome::Winner(p)) => wins[p as usize] += 1,
                _ => wins[2] += 1,
            }
        }
        let s = t.elapsed().as_secs_f64();
        println!(
            "random games: {n} in {s:.2}s, {:.1} us/step, {:.0} steps/game, wins {:?}",
            s * 1e6 / steps as f64,
            steps as f64 / n as f64,
            wins
        );
    }
}
