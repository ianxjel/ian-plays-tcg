//! gauntlet <my deck.txt> <order.txt> <games per opponent> <threads> [--samples N] [--seed S] [--cfg k=v,...] [--total N] [--out file.md]
//! Each order line is `<id> <share> [deck file]`; the file defaults to <id>.txt next to
//! the order file. With --total N, games are split across the decks in proportion to their share
//! (at least the <games per opponent> value, rounded up to an even number), which
//! gives the share-weighted average the smallest error for N games.
//! Plays one deck against every list named in order.txt (ids resolve to <same dir>/<id>.txt),
//! seats alternating, and prints a table plus a share-weighted average.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ct_core::types::CardDefId;
use ct_sets::{init_standard, parse_ptcgl_decklist};
use ptcgsim::{play_game, Pilot};

#[derive(Default, Clone, Copy)]
struct T {
    fw: u32,
    fn_: u32,
    sw: u32,
    sn: u32,
    draws: u32,
}

fn main() {
    init_standard();
    let args: Vec<String> = std::env::args().collect();
    let mine_text = std::fs::read_to_string(&args[1]).unwrap();
    let mine = parse_ptcgl_decklist(&mine_text).expect("my deck");
    let my_plan = ptcgsim::Plan::from_deck_text(&mine_text);
    let order_path = std::path::Path::new(&args[2]);
    let dir = order_path.parent().unwrap();
    let games: usize = args[3].parse().unwrap();
    let threads: usize = args[4].parse().unwrap();
    let mut pilot = Pilot { samples: 48, ..Pilot::default() };
    let mut base_seed = 1u64;
    let mut total: Option<usize> = None;
    let mut out: Option<String> = None;
    for i in 0..args.len() {
        match args[i].as_str() {
            "--samples" => pilot.samples = args[i + 1].parse().unwrap(),
            "--seed" => base_seed = args[i + 1].parse().unwrap(),
            "--out" => out = Some(args[i + 1].clone()),
            "--cfg" => pilot.apply_cfg(&args[i + 1]),
            "--total" => total = Some(args[i + 1].parse::<usize>().unwrap()),
            _ => {}
        }
    }
    let mut opps: Vec<(String, f64, [CardDefId; 60], ptcgsim::Plan)> = Vec::new();
    for line in std::fs::read_to_string(order_path).unwrap().lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.split_whitespace();
        let id = it.next().unwrap().to_string();
        let share: f64 = it.next().map(|x| x.parse().unwrap()).unwrap_or(1.0);
        // Optional third field: the deck file, relative to the order file (default <id>.txt).
        let file = it.next().map(|x| x.to_string()).unwrap_or(format!("{id}.txt"));
        let text = std::fs::read_to_string(dir.join(&file)).unwrap_or_else(|_| panic!("deck file {file}"));
        let deck = parse_ptcgl_decklist(&text).unwrap_or_else(|e| panic!("{id}: {e}"));
        opps.push((id, share, deck, ptcgsim::Plan::from_deck_text(&text)));
    }
    let share_sum: f64 = opps.iter().map(|o| o.1).sum();
    let per_opp: Vec<usize> = opps
        .iter()
        .map(|o| match total {
            Some(n) => {
                let k = ((n as f64 * o.1 / share_sum).round() as usize).max(games);
                k + k % 2
            }
            None => games,
        })
        .collect();
    let max_n = *per_opp.iter().max().unwrap_or(&games);
    let mut jobs: Vec<(usize, usize)> = Vec::new();
    for g in 0..max_n {
        for (o, &n) in per_opp.iter().enumerate() {
            if g < n {
                jobs.push((o, g));
            }
        }
    }
    let per_opp_note = if total.is_some() { format!("{} games split by share", jobs.len()) } else { format!("{games} games per deck") };
    let jobs = Arc::new(jobs);
    let next = Arc::new(AtomicUsize::new(0));
    let tally = Arc::new(Mutex::new(vec![T::default(); opps.len()]));
    let opps = Arc::new(opps);
    let t0 = Instant::now();
    let mut hs = Vec::new();
    for _ in 0..threads {
        let (jobs, next, tally, opps) = (jobs.clone(), next.clone(), tally.clone(), opps.clone());
        let mut mine_pilot = pilot.clone();
        mine_pilot.plan = my_plan.clone();
        let pilot = pilot.clone();
        hs.push(std::thread::spawn(move || loop {
            let k = next.fetch_add(1, Ordering::SeqCst);
            if k >= jobs.len() {
                break;
            }
            let (o, g) = jobs[k];
            let seed = base_seed.wrapping_mul(1_000_003).wrapping_add(g as u64 * 7919);
            let mut opp_pilot = pilot.clone();
            opp_pilot.plan = opps[o].3.clone();
            let r = play_game(mine, opps[o].2, seed, (g % 2) as u8, &mine_pilot, &opp_pilot, false);
            let mut t = tally.lock().unwrap();
            let e = &mut t[o];
            match (r.a_won, r.a_first) {
                (Some(w), true) => {
                    e.fn_ += 1;
                    e.fw += w as u32;
                }
                (Some(w), false) => {
                    e.sn += 1;
                    e.sw += w as u32;
                }
                (None, _) => e.draws += 1,
            }
            if (k + 1) % 50 == 0 {
                eprintln!("{} / {} games, {:.0}s", k + 1, jobs.len(), t0.elapsed().as_secs_f64());
            }
        }));
    }
    for h in hs {
        h.join().unwrap();
    }
    let t = tally.lock().unwrap().clone();
    let pct = |w: u32, n: u32| if n == 0 { "-".to_string() } else { format!("{:.0}% ({w}/{n})", 100.0 * w as f64 / n as f64) };
    let mut md = String::new();
    md.push_str(&format!("{} vs the meta: {}, --samples {}, --seed {}\n\n", args[1], per_opp_note, pilot.samples, base_seed));
    md.push_str("| Deck | Share | Win | Going first | Going second |\n|---|---|---|---|---|\n");
    let (mut wsum, mut ssum, mut var) = (0.0, 0.0, 0.0);
    for (i, (id, share, _, _)) in opps.iter().enumerate() {
        let e = t[i];
        let (w, n) = (e.fw + e.sw, e.fn_ + e.sn);
        md.push_str(&format!("| {id} | {share:.2}% | {} | {} | {} |\n", pct(w, n), pct(e.fw, e.fn_), pct(e.sw, e.sn)));
        if n > 0 {
            let p = w as f64 / n as f64;
            wsum += share * p;
            ssum += share;
            // Binomial variance, with a floor so a 0% or 100% row still counts.
            var += share * share * p.clamp(0.05, 0.95) * (1.0 - p.clamp(0.05, 0.95)) / n as f64;
        }
    }
    md.push_str(&format!(
        "\nShare-weighted win rate against these decks: {:.1}% (one standard error: {:.1} points)\n",
        100.0 * wsum / ssum.max(1e-9),
        100.0 * var.sqrt() / ssum.max(1e-9)
    ));
    md.push_str(&format!("Run time: {:.0} s on {} threads\n", t0.elapsed().as_secs_f64(), threads));
    print!("{md}");
    if let Some(p) = out {
        std::fs::write(p, md).unwrap();
    }
}
