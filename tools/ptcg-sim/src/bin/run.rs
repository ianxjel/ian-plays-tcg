//! run <deckA> <deckB> <games> <threads> [--log] [--trace] [--samples N] [--seed S] [--cfg k=v,...] [--b-cfg k=v,...]
//! Plays the pilot against itself, deck A vs deck B, alternating seats.
//! Prints wins for A split by whether A went first.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ct_sets::{init_standard, parse_ptcgl_decklist};
use ptcgsim::Pilot;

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

fn main() {
    init_standard();
    let args: Vec<String> = std::env::args().collect();
    let text_a = std::fs::read_to_string(&args[1]).unwrap();
    let text_b = std::fs::read_to_string(&args[2]).unwrap();
    let deck_a = parse_ptcgl_decklist(&text_a).expect("deck A");
    let deck_b = parse_ptcgl_decklist(&text_b).expect("deck B");
    let games: usize = args[3].parse().unwrap();
    let threads: usize = args[4].parse().unwrap();
    let log = args.iter().any(|x| x == "--log");
    let mut pilot = Pilot::default();
    let mut pilot_b: Option<Pilot> = None;
    let mut base_seed = 1u64;
    for i in 0..args.len() {
        if args[i] == "--b-horizon" {
            let mut q = pilot_b.clone().unwrap_or(pilot.clone());
            q.horizon = args[i + 1].parse().unwrap();
            pilot_b = Some(q);
        }
        if args[i] == "--b-samples" {
            let mut q = pilot_b.clone().unwrap_or(pilot.clone());
            q.samples = args[i + 1].parse().unwrap();
            pilot_b = Some(q);
        }
        if args[i] == "--samples" {
            pilot.samples = args[i + 1].parse().unwrap();
        }
        if args[i] == "--cfg" {
            pilot.apply_cfg(&args[i + 1]);
        }
        if args[i] == "--b-cfg" {
            let mut q = pilot_b.clone().unwrap_or(pilot.clone());
            q.apply_cfg(&args[i + 1]);
            pilot_b = Some(q);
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
    let mut pilot_b = pilot_b.unwrap_or(pilot.clone());
    pilot.plan = ptcgsim::Plan::from_deck_text(&text_a);
    pilot_b.plan = ptcgsim::Plan::from_deck_text(&text_b);
    let next = Arc::new(AtomicUsize::new(0));
    let tally = Arc::new(Mutex::new(Tally::default()));
    let t0 = Instant::now();
    let mut hs = Vec::new();
    for _ in 0..threads {
        let next = next.clone();
        let tally = tally.clone();
        let (pilot, pilot_b) = (pilot.clone(), pilot_b.clone());
        hs.push(std::thread::spawn(move || loop {
            let i = next.fetch_add(1, Ordering::SeqCst);
            if i >= games {
                break;
            }
            let seed = base_seed.wrapping_mul(1_000_003).wrapping_add(i as u64 * 7919);
            let seat = (i % 2) as u8;
            let r = ptcgsim::play_game(deck_a, deck_b, seed, seat, &pilot, &pilot_b, log);
            let (res, a_first, turns, dec) = (r.a_won, r.a_first, r.turns, r.decisions);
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
