//! A look-ahead pilot for ct-engine.
//!
//! At every real decision the pilot tries each distinct legal action in several
//! resampled worlds (its own deck order and the opponent's hidden cards are
//! reshuffled, so it never peeks), plays the rest of its turn and the
//! opponent's whole reply with a fast rule-based policy, scores the position at
//! the start of its next turn, and picks the action with the best average.

use ct_core::action::Action;
use ct_core::cards::card_def;
use ct_core::effect::{get_slot, query_max_hp, query_provided_energy_ext};
use ct_core::types::EnergyType;
use ct_core::pending::PendingStep;
use ct_core::rng::Rng;
use ct_core::state::{GameOutcome, GamePhase, GameState};
use ct_core::types::{CardKind, PlayerId, SlotRef, Stage, TrainerKind, MAX_SLOTS};

#[inline]
pub fn opp(p: PlayerId) -> PlayerId {
    1 - p
}

pub fn legal_list(s: &GameState) -> Vec<usize> {
    let m = s.legal_mask();
    (0..m.len()).filter(|&i| m[i]).collect()
}

#[derive(Clone, Copy)]
pub struct Weights {
    pub prize: f32,
    pub stage1: f32,
    pub stage2: f32,
    pub basic: f32,
    pub energy: f32,
    pub hand: f32,
    pub liability: f32,
    pub opp_energy: f32,
    pub ready: f32,
    pub exposure: f32,
    pub terminal: f32,
}

/// Cost symbols not covered by the attached Energy (specific types first, then Colorless).
pub fn missing_energy(prov: &[u8; EnergyType::COUNT], any: u8, cost: &[EnergyType]) -> usize {
    let mut rem = *prov;
    let mut any_left = any as usize;
    let mut missing = 0usize;
    let mut colorless = 0usize;
    for &c in cost {
        if c == EnergyType::Colorless {
            colorless += 1;
        } else if rem[c.idx()] > 0 {
            rem[c.idx()] -= 1;
        } else if any_left > 0 {
            any_left -= 1;
        } else {
            missing += 1;
        }
    }
    let left: usize = rem.iter().map(|&x| x as usize).sum::<usize>() + any_left;
    missing + colorless.saturating_sub(left)
}

impl Default for Weights {
    fn default() -> Self {
        Weights {
            prize: 260.0,
            basic: 8.0,
            stage1: 30.0,
            stage2: 75.0,
            energy: 14.0,
            hand: 5.0,
            liability: 70.0,
            opp_energy: 0.0,
            ready: 25.0,
            exposure: 8.0,
            terminal: 2000.0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Pilot {
    /// Resampled worlds per candidate action.
    pub samples: usize,
    /// Cap on distinct candidates tried per decision.
    pub max_cand: usize,
    pub w: Weights,
    pub trace: bool,
    /// Player-turns to look ahead from my turn (2 = through the opponent's reply).
    pub horizon: u16,
}

impl Default for Pilot {
    fn default() -> Self {
        Pilot { samples: 12, max_cand: 28, w: Weights::default(), trace: false, horizon: 4 }
    }
}

fn slot_value(s: &GameState, p: PlayerId, si: usize, w: &Weights) -> f32 {
    let sr = SlotRef::from_index(si).unwrap();
    let slot = get_slot(s, p, sr);
    let Some(top) = slot.top_card() else { return 0.0 };
    let d = card_def(s.cards[top as usize].def_id);
    let hp = query_max_hp(s, p, sr).max(1) as f32;
    let dmg = (slot.damage as f32).min(hp);
    let frac = dmg / hp;
    let mut v = match d.stage {
        Stage::Basic => w.basic,
        Stage::Stage1 => w.stage1,
        _ => w.stage2,
    };
    if d.prize_value >= 2 {
        v += 6.0;
    }
    // Energy counts toward this Pokémon's main attack, matched by type.
    let (prov, any) = query_provided_energy_ext(s, slot);
    let main = d
        .attacks
        .iter()
        .filter(|a| !a.cost.is_empty())
        .max_by_key(|a| (a.cost.len(), a.damage));
    if let Some(m) = main {
        let missing = missing_energy(&prov, any, m.cost);
        let have = m.cost.len() - missing;
        v += have as f32 * w.energy;
        if missing == 0 {
            v += w.ready + if si == 0 { 10.0 } else { 0.0 };
        }
        let extra = slot.energies.len().saturating_sub(m.cost.len()).min(3);
        v += extra as f32 * w.energy * 0.35;
    } else {
        v += slot.energies.len().min(1) as f32 * 2.0;
    }
    if si > 0 && d.prize_value >= 2 && slot.energies.len() == 0 {
        v -= w.exposure * (d.prize_value - 1) as f32;
    }
    // A damaged Pokémon is a liability: convex, so damage close to a KO counts most.
    v -= w.liability * d.prize_value as f32 * frac * frac;
    // Remaining HP has a little value on its own (healing, bulky walls).
    v += (hp - dmg) / 40.0;
    v
}

fn side_value(s: &GameState, p: PlayerId, w: &Weights) -> f32 {
    let ps = &s.players[p as usize];
    let mut v = 0.0;
    for si in 0..MAX_SLOTS {
        v += slot_value(s, p, si, w);
    }
    v += (ps.hand.len().min(10) as f32) * w.hand;
    let deck = ps.deck.len();
    if deck < 8 {
        v -= (8 - deck) as f32 * 25.0;
    }
    v
}

pub fn eval(s: &GameState, me: PlayerId, w: &Weights) -> f32 {
    if let Some(o) = s.winner {
        return match o {
            GameOutcome::Winner(p) if p == me => w.terminal,
            GameOutcome::Winner(_) => -w.terminal,
            _ => 0.0,
        };
    }
    let mine = &s.players[me as usize];
    let theirs = &s.players[opp(me) as usize];
    let mut v = w.prize * (theirs.prizes_left() as f32 - mine.prizes_left() as f32);
    // Close to winning matters more than the raw count.
    if mine.prizes_left() <= 2 {
        v += 60.0;
    }
    if theirs.prizes_left() <= 2 {
        v -= 60.0;
    }
    v += side_value(s, me, w) - side_value(s, opp(me), w);
    v
}

// ---------------------------------------------------------------------------
// Fast rule-based policy used inside rollouts.
// ---------------------------------------------------------------------------

fn hand_def(s: &GameState, p: PlayerId, h: u8) -> Option<&'static ct_core::cards::CardDef> {
    s.players[p as usize]
        .hand
        .get(h as usize)
        .map(|c| card_def(s.cards[c as usize].def_id))
}

fn slot_def(s: &GameState, p: PlayerId, si: usize) -> Option<&'static ct_core::cards::CardDef> {
    let slot = get_slot(s, p, SlotRef::from_index(si)?);
    slot.top_card().map(|c| card_def(s.cards[c as usize].def_id))
}

fn pick_weighted(rng: &mut Rng, items: &[(usize, f32)]) -> Option<usize> {
    let total: f32 = items.iter().map(|x| x.1.max(0.0)).sum();
    if total <= 0.0 {
        return None;
    }
    let mut r = (rng.next_u64() as f64 / u64::MAX as f64) as f32 * total;
    for &(a, wt) in items {
        let wt = wt.max(0.0);
        if r < wt {
            return Some(a);
        }
        r -= wt;
    }
    items.last().map(|x| x.0)
}

fn best_probe(s: &GameState, legal: &[usize], seed: u64, rng: &mut Rng) -> usize {
    let probes = s.probe_specific_actions(legal, seed);
    let mut best = legal[rng.gen_range(legal.len())];
    let mut best_v = f32::MIN;
    for p in probes {
        let v = p.ko_opp as f32 * 400.0
            + p.prizes_taken_self as f32 * 300.0
            + p.damage_dealt_opp as f32
            - p.damage_taken_self as f32 * 0.5
            - p.ko_self as f32 * 300.0
            + if p.game_over && p.winner >= 0 && p.winner as u8 == s.acting_player().unwrap() { 10000.0 } else { 0.0 }
            + (rng.next_u64() % 1000) as f32 * 1e-4;
        if v > best_v {
            best_v = v;
            best = p.action_idx;
        }
    }
    best
}

pub fn fast_policy(s: &GameState, rng: &mut Rng) -> usize {
    let legal = legal_list(s);
    if legal.is_empty() {
        return usize::MAX;
    }
    if legal.len() == 1 {
        return legal[0];
    }
    let actor = s.acting_player().unwrap();
    let pending = s.pending.top();
    if let Some(step) = pending {
        // Choices that hit the opponent: take the one that does the most.
        let targets_opp = matches!(
            step,
            PendingStep::PlaceDamageCounters { .. }
                | PendingStep::MoveDamageTarget { .. }
                | PendingStep::SnipeChooseTarget { .. }
                | PendingStep::GustSwitch { .. }
                | PendingStep::GustSwitchFiltered { .. }
                | PendingStep::MultiTargetDamage { .. }
        );
        if targets_opp && legal.len() <= 12 {
            return best_probe(s, &legal, rng.next_u64(), rng);
        }
        if let PendingStep::PromoteActive { player } = step {
            // Promote the benched Pokémon with the most Energy, then the most HP left.
            let mut best = legal[0];
            let mut bv = f32::MIN;
            for &a in &legal {
                if let Some(Action::SelectBench(b)) = Action::decode(a) {
                    let slot = &s.players[player as usize].bench[b as usize];
                    let hp = slot_def(s, player, b as usize + 1).map(|d| d.hp).unwrap_or(0) as f32;
                    let v = slot.energies.len() as f32 * 50.0 + hp - slot.damage as f32
                        + (rng.next_u64() % 100) as f32 * 0.01;
                    if v > bv {
                        bv = v;
                        best = a;
                    }
                }
            }
            return best;
        }
        // Prefer taking something over "done / fail to find".
        let non_done: Vec<usize> = legal.iter().copied().filter(|&a| a != 0).collect();
        if !non_done.is_empty() && rng.gen_range(10) < 9 {
            return non_done[rng.gen_range(non_done.len())];
        }
        return legal[rng.gen_range(legal.len())];
    }
    if s.phase != GamePhase::PlayerTurn {
        return legal[rng.gen_range(legal.len())];
    }
    // Main phase: develop first (abilities, Trainers, evolutions, Energy, Basics), attack last.
    let me = &s.players[actor as usize];
    let bench_n = me.bench_count();
    let mut dev: Vec<(usize, f32)> = Vec::new();
    let mut attacks: Vec<usize> = Vec::new();
    let mut retreats: Vec<usize> = Vec::new();
    let energy_done = me.energy_attached_turn == s.turn;
    for &a in &legal {
        match Action::decode(a).unwrap() {
            Action::Attack(_) => attacks.push(a),
            Action::EndOrDone => {}
            Action::UseAbility(_) => dev.push((a, 10.0)),
            Action::UseStadium => dev.push((a, 6.0)),
            Action::RetreatToBench(_) => retreats.push(a),
            Action::SelectHand(h) => {
                if let Some(d) = hand_def(s, actor, h) {
                    let wt = match d.kind {
                        CardKind::Pokemon => {
                            if bench_n < 3 {
                                7.0
                            } else if bench_n < 5 {
                                2.0
                            } else {
                                0.1
                            }
                        }
                        CardKind::Trainer => match d.trainer_kind {
                            Some(TrainerKind::Supporter) => 5.0,
                            Some(TrainerKind::Stadium) => {
                                if s.stadium.is_none() { 4.0 } else { 0.5 }
                            }
                            _ => 8.0,
                        },
                        _ => 1.0,
                    };
                    dev.push((a, wt));
                }
            }
            Action::PlayHandOnSlot { hand_idx, slot_idx } => {
                if let Some(d) = hand_def(s, actor, hand_idx) {
                    let wt = match d.kind {
                        CardKind::Pokemon => 12.0, // evolve
                        CardKind::Energy => {
                            let tgt = get_slot(s, actor, SlotRef::from_index(slot_idx as usize).unwrap());
                            let td = slot_def(s, actor, slot_idx as usize);
                            let main = td.and_then(|t| {
                                t.attacks
                                    .iter()
                                    .filter(|x| !x.cost.is_empty())
                                    .max_by_key(|x| (x.cost.len(), x.damage))
                            });
                            let (prov, any) = query_provided_energy_ext(s, tgt);
                            let base = match main {
                                Some(m) => {
                                    let before = missing_energy(&prov, any, m.cost);
                                    let mut p2 = prov;
                                    let et = d.energy_type.idx();
                                    p2[et] = p2[et].saturating_add(1);
                                    let after = missing_energy(&p2, any, m.cost);
                                    if after < before {
                                        5.0 + (m.cost.len() - before) as f32 * 1.5
                                    } else {
                                        0.6
                                    }
                                }
                                None => 0.2,
                            };
                            base + if slot_idx == 0 { 1.0 } else { 0.0 }
                        }
                        _ => 3.0,
                    };
                    dev.push((a, wt));
                }
            }
            _ => dev.push((a, 1.0)),
        }
    }
    let _ = energy_done;
    if !dev.is_empty() && rng.gen_range(100) < 97 {
        // Highest tier first, random within near-equal weights.
        let top = dev.iter().map(|x| x.1).fold(f32::MIN, f32::max);
        let tier: Vec<(usize, f32)> = dev.iter().copied().filter(|x| x.1 >= top * 0.6).collect();
        if let Some(a) = pick_weighted(rng, &tier) {
            return a;
        }
    }
    // Swap in a stronger ready attacker before attacking.
    if !retreats.is_empty() && rng.gen_range(100) < 85 {
        let act_score = attacker_score(s, actor, 0);
        let mut best = None;
        let mut bv = act_score + 20.0;
        for &a in &retreats {
            if let Some(Action::RetreatToBench(b)) = Action::decode(a) {
                let v = attacker_score(s, actor, b as usize + 1);
                if v > bv {
                    bv = v;
                    best = Some(a);
                }
            }
        }
        if let Some(a) = best {
            return a;
        }
    }
    if !attacks.is_empty() {
        return best_probe(s, &attacks, rng.next_u64(), rng);
    }
    // The Active can't attack: retreat to the benched Pokémon with the most Energy.
    if !retreats.is_empty() && rng.gen_range(10) < 7 {
        let mut best = retreats[0];
        let mut bv = -1i32;
        for &a in &retreats {
            if let Some(Action::RetreatToBench(b)) = Action::decode(a) {
                let e = me.bench[b as usize].energies.len() as i32;
                if e > bv {
                    bv = e;
                    best = a;
                }
            }
        }
        return best;
    }
    if legal.contains(&0) {
        0
    } else {
        legal[rng.gen_range(legal.len())]
    }
}

/// How good an attacker this slot is right now (0 if it can't pay its main attack).
pub fn attacker_score(s: &GameState, p: PlayerId, si: usize) -> f32 {
    let Some(sr) = SlotRef::from_index(si) else { return 0.0 };
    let slot = get_slot(s, p, sr);
    let Some(top) = slot.top_card() else { return 0.0 };
    let d = card_def(s.cards[top as usize].def_id);
    let (prov, any) = query_provided_energy_ext(s, slot);
    let units: u32 = prov.iter().map(|&x| x as u32).sum::<u32>() + any as u32;
    let mut best = 0.0f32;
    for a in d.attacks.iter() {
        if missing_energy(&prov, any, a.cost) == 0 {
            let v = a.damage as f32 / 10.0 + a.cost.len() as f32 * 8.0 + units as f32 * 4.0;
            if v > best {
                best = v;
            }
        }
    }
    if best > 0.0 {
        let hp = query_max_hp(s, p, sr).max(1) as f32;
        best += (hp - slot.damage as f32).max(0.0) / 30.0;
    }
    best
}

/// Play on with the fast policy until the horizon or the end of the game.
pub fn rollout(s: &mut GameState, stop_turn: u16, rng: &mut Rng) {
    let mut guard = 0;
    while !s.is_over() && s.turn < stop_turn && guard < 600 {
        let a = fast_policy(s, rng);
        if a == usize::MAX || s.step_index(a).is_err() {
            break;
        }
        guard += 1;
    }
}

/// Semantic key so equivalent actions (two copies of the same card) are tried once.
fn action_key(s: &GameState, actor: PlayerId, a: usize) -> (u8, u32, u32) {
    let act = Action::decode(a).unwrap();
    let def_of_deck = |p: PlayerId, i: u8| -> u32 {
        s.players[p as usize]
            .deck
            .get(i as usize)
            .map(|c| s.cards[c as usize].def_id as u32)
            .unwrap_or(u32::MAX)
    };
    let def_of_discard = |p: PlayerId, i: u8| -> u32 {
        s.players[p as usize]
            .discard
            .get(i as usize)
            .map(|c| s.cards[c as usize].def_id as u32)
            .unwrap_or(u32::MAX)
    };
    let hand = |i: u8| hand_def(s, actor, i).map(|d| d.id as u32).unwrap_or(u32::MAX);
    match act {
        Action::SelectHand(h) => (7, hand(h), 0),
        Action::PlayHandOnSlot { hand_idx, slot_idx } => (8, hand(hand_idx), slot_idx as u32),
        Action::SelectDeck(d) => (12, def_of_deck(actor, d), 0),
        Action::SelectDiscard(d) => {
            // Discard selections may target either player's pile; key by both.
            (13, def_of_discard(actor, d), def_of_discard(opp(actor), d))
        }
        Action::SelectPrize(_) => (4, 0, 0),
        _ => (255, a as u32, 0),
    }
}

pub struct Decision {
    pub action: usize,
    pub n_cand: usize,
    pub best: f32,
}

impl Pilot {
    pub fn choose(&self, s: &GameState, rng: &mut Rng) -> Decision {
        let legal = legal_list(s);
        if legal.len() == 1 {
            return Decision { action: legal[0], n_cand: 1, best: 0.0 };
        }
        let me = s.acting_player().unwrap();
        // Distinct candidates.
        let mut cands: Vec<usize> = Vec::new();
        let mut keys = Vec::new();
        for &a in &legal {
            let k = action_key(s, me, a);
            if !keys.contains(&k) {
                keys.push(k);
                cands.push(a);
            }
        }
        if cands.len() == 1 {
            return Decision { action: cands[0], n_cand: 1, best: 0.0 };
        }
        if cands.len() > self.max_cand {
            // Too many: keep a random subset plus End/Done and any attack.
            let mut keep: Vec<usize> = cands
                .iter()
                .copied()
                .filter(|&a| a == 0 || matches!(Action::decode(a), Some(Action::Attack(_))))
                .collect();
            let mut rest: Vec<usize> = cands.iter().copied().filter(|a| !keep.contains(a)).collect();
            rng.shuffle(&mut rest);
            for a in rest {
                if keep.len() >= self.max_cand {
                    break;
                }
                keep.push(a);
            }
            cands = keep;
        }
        // Horizon: the start of my next turn (after the opponent's full reply).
        let stop_turn = match s.phase {
            GamePhase::Setup => 1 + self.horizon,
            _ => {
                if s.active_player == me {
                    s.turn + self.horizon
                } else {
                    s.turn + self.horizon + 1
                }
            }
        };
        let seeds: Vec<u64> = (0..self.samples).map(|_| rng.next_u64()).collect();
        let mut best = cands[0];
        let mut best_v = f32::MIN;
        for &a in &cands {
            let mut total = 0.0;
            for (k, &seed) in seeds.iter().enumerate() {
                let mut w = s.determinize(me, None, seed);
                if w.step_index(a).is_err() {
                    total += -1e6;
                    continue;
                }
                let mut rr = Rng::from_seed(seed ^ (k as u64).wrapping_mul(0x9E37_79B9));
                rollout(&mut w, stop_turn, &mut rr);
                let ev = eval(&w, me, &self.w);
                if self.trace && std::env::var("TRACE_ROLLOUT").is_ok() {
                    println!("        [{}] ev {:.0} turn {} | {} || {}", describe(s, a), ev, w.turn, board_line(&w, me), board_line(&w, opp(me)));
                }
                total += ev;
            }
            let v = total / self.samples as f32;
            if self.trace {
                println!("      cand {:>8.1}  {}", v, describe(s, a));
            }
            if v > best_v {
                best_v = v;
                best = a;
            }
        }
        Decision { action: best, n_cand: cands.len(), best: best_v }
    }
}

pub fn describe(s: &GameState, a: usize) -> String {
    let actor = s.acting_player().unwrap_or(0);
    s.describe_action(actor, a)
        .map(|u| u.label)
        .unwrap_or_else(|| format!("#{a}"))
}

pub fn board_line(s: &GameState, p: PlayerId) -> String {
    let mut parts = Vec::new();
    for si in 0..MAX_SLOTS {
        let sr = SlotRef::from_index(si).unwrap();
        let slot = get_slot(s, p, sr);
        if let Some(top) = slot.top_card() {
            let d = card_def(s.cards[top as usize].def_id);
            let hp = query_max_hp(s, p, sr);
            parts.push(format!(
                "{}{} {}/{} e{}",
                if si == 0 { "*" } else { "" },
                d.name,
                hp.saturating_sub(slot.damage),
                hp,
                slot.energies.len()
            ));
        }
    }
    format!(
        "P{p} prizes {} hand {} deck {} | {}",
        s.players[p as usize].prizes_left(),
        s.players[p as usize].hand.len(),
        s.players[p as usize].deck.len(),
        parts.join(", ")
    )
}

// ---------------------------------------------------------------------------
// Playing whole games.
// ---------------------------------------------------------------------------

pub struct GameResult {
    /// Some(true) if deck A won, Some(false) if it lost, None for a draw.
    pub a_won: Option<bool>,
    pub a_first: bool,
    pub turns: u16,
    pub decisions: u64,
}

/// Play one game: deck A in seat `a_seat` piloted by `pa`, deck B by `pb`.
pub fn play_game(
    a: [ct_core::types::CardDefId; 60],
    b: [ct_core::types::CardDefId; 60],
    seed: u64,
    a_seat: u8,
    pa: &Pilot,
    pb: &Pilot,
    log: bool,
) -> GameResult {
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
        let Some(actor) = g.acting_player() else { break };
        let pilot = if actor == a_seat { pa } else { pb };
        let d = pilot.choose(&g, &mut rng);
        if log {
            if d.n_cand > 1 {
                println!("  P{actor}: {}  [{} options, score {:.0}]", describe(&g, d.action), d.n_cand, d.best);
            } else {
                println!("  P{actor}: {}", describe(&g, d.action));
            }
        }
        if g.step_index(d.action).is_err() {
            break;
        }
        decisions += 1;
        guard += 1;
    }
    let a_won = match g.winner {
        Some(GameOutcome::Winner(p)) => Some(p == a_seat),
        _ => None,
    };
    if log {
        println!("=== result: {:?} (A went first: {}) turn {}", a_won, g.first_player == a_seat, g.turn);
        println!("  {}", board_line(&g, 0));
        println!("  {}", board_line(&g, 1));
    }
    GameResult { a_won, a_first: g.first_player == a_seat, turns: g.turn, decisions }
}
