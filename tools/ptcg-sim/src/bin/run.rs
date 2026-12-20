//! run <deckA> <deckB> <games> <threads> [--log] [--samples N] [--seed S]
//! Plays the pilot against itself, deck A vs deck B, alternating seats.
//! Prints wins for A split by whether A went first.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ct_core::rng::Rng;
use ct_core::state::{GameOutcome, GameState};
use ct_core::types::CardDefId;
use ct_sets::{init_standard, parse_ptcgl_decklist};
use ptcgsim::{board_line, describe, Pilot};

#[derive(Default, Clone, Copy, Debug)]
struct Tally {
    a_first_win: u32,
    a_first_n: u32,
    a_second_win: u32,
    a_second_n: u32,
    draws: u32,
    turns: u64,
    decisions: u64,
}

fn play(
    a: [CardDefId; 60],
    b: [CardDefId; 60],
    seed: u64,
    a_seat: u8,
    pa: &Pilot,
    pb: &Pilot,
    log: bool,
) -> (Option<bool>, bool, u16, u64) {
    let (d0, d1) = if a_seat == 0 { (a, b) } else { (b, a) };
    let mut g = GameState::new(d0, d1, seed);
    let mut rng = Rng::from_seed(seed ^ 0x5151_7272);
    let mut decisions = 0u64;
    let mut last_turn = u16::MAX;
    let mut guard = 0;
    while !g.is_over() && guard < 5000 {
        if log && g.turn != last_turn {
            last_turn = g.turn;
            println!("--- turn {} (P{} to act; deck A is P{})", g.turn, g.active_player, a_seat);
            println!("  {}", board_line(&g, 0));
            println!("  {}", board_line(&g, 1));
        }
        let actor = g.acting_player().unwrap();
        let pilot = if actor == a_seat { pa } else { pb };
        let d = pilot.choose(&g, &mut rng);
        if log && d.n_cand > 1 || log && guard < 3 {
            println!("  P{actor}: {}  [{} options, score {:.0}]", describe(&g, d.action), d.n_cand, d.best);
        } else if log {
            println!("  P{actor}: {}", describe(&g, d.action));
        }
        g.step_index(d.action).expect("legal");
        decisions += 1;
        guard += 1;
    }
    let a_first = g.first_player == a_seat;
    let res = match g.winner {
        Some(GameOutcome::Winner(p)) => Some(p == a_seat),
        _ => None,
    };
    if log {
        println!("=== result: {:?} (A went first: {a_first}) turn {}", res, g.turn);
        println!("  {}", board_line(&g, 0));
        println!("  {}", board_line(&g, 1));
    }
    (res, a_first, g.turn, decisions)
}

fn main() {
    init_standard();
    let args: Vec<String> = std::env::args().collect();
    let deck_a = parse_ptcgl_decklist(&std::fs::read_to_string(&args[1]).unwrap()).expect("deck A");
    let deck_b = parse_ptcgl_decklist(&std::fs::read_to_string(&args[2]).unwrap()).expect("deck B");
    let games: usize = args[3].parse().unwrap();
    let threads: usize = args[4].parse().unwrap();
    let log = args.iter().any(|x| x == "--log");
    let mut pilot = Pilot::default();
    let mut pilot_b: Option<Pilot> = None;
    let mut base_seed = 1u64;
    for i in 0..args.len() {
        if args[i] == "--b-horizon" {
            let mut q = pilot_b.unwrap_or(pilot);
            q.horizon = args[i + 1].parse().unwrap();
            pilot_b = Some(q);
        }
        if args[i] == "--b-samples" {
            let mut q = pilot_b.unwrap_or(pilot);
            q.samples = args[i + 1].parse().unwrap();
            pilot_b = Some(q);
        }
        if args[i] == "--samples" {
            pilot.samples = args[i + 1].parse().unwrap();
        }
        if args[i] == "--horizon" {
            pilot.horizon = args[i + 1].parse().unwrap();
        }
        if args[i] == "--trace" {
            pilot.trace = true;
        }
        if args[i] == "--seed" {
            base_seed = args[i + 1].parse().unwrap();
        }
    }
    let pilot_b = pilot_b.unwrap_or(pilot);
    let next = Arc::new(AtomicUsize::new(0));
    let tally = Arc::new(Mutex::new(Tally::default()));
    let t0 = Instant::now();
    let mut hs = Vec::new();
    for _ in 0..threads {
        let next = next.clone();
        let tally = tally.clone();
        hs.push(std::thread::spawn(move || loop {
            let i = next.fetch_add(1, Ordering::SeqCst);
            if i >= games {
                break;
            }
            let seed = base_seed.wrapping_mul(1_000_003).wrapping_add(i as u64 * 7919);
            let seat = (i % 2) as u8;
            let (res, a_first, turns, dec) = play(deck_a, deck_b, seed, seat, &pilot, &pilot_b, log);
            let mut t = tally.lock().unwrap();
            match (res, a_first) {
                (Some(w), true) => {
                    t.a_first_n += 1;
                    if w {
                        t.a_first_win += 1;
                    }
                }
                (Some(w), false) => {
                    t.a_second_n += 1;
                    if w {
                        t.a_second_win += 1;
                    }
                }
                (None, _) => t.draws += 1,
            }
            t.turns += turns as u64;
            t.decisions += dec;
            let done = t.a_first_n + t.a_second_n + t.draws;
            if !log && done % 20 == 0 {
                eprintln!(
                    "{done} games, {:.1}s: A first {}/{}, A second {}/{}",
                    t0.elapsed().as_secs_f64(),
                    t.a_first_win,
                    t.a_first_n,
                    t.a_second_win,
                    t.a_second_n
                );
            }
        }));
    }
    for h in hs {
        h.join().unwrap();
    }
    let t = *tally.lock().unwrap();
    let n = t.a_first_n + t.a_second_n;
    let w = t.a_first_win + t.a_second_win;
    println!(
        "A={} B={} games={} | A wins {}/{} ({:.1}%) | going first {}/{} ({:.1}%) | going second {}/{} ({:.1}%) | draws {} | avg turns {:.1} | {:.2}s/game",
        args[1],
        args[2],
        n + t.draws,
        w,
        n,
        100.0 * w as f64 / n.max(1) as f64,
        t.a_first_win,
        t.a_first_n,
        100.0 * t.a_first_win as f64 / t.a_first_n.max(1) as f64,
        t.a_second_win,
        t.a_second_n,
        100.0 * t.a_second_win as f64 / t.a_second_n.max(1) as f64,
        t.draws,
        t.turns as f64 / (n + t.draws).max(1) as f64,
        t0.elapsed().as_secs_f64() * threads as f64 / (n + t.draws).max(1) as f64
    );
}
