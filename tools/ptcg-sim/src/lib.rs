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

/// A deck's game plan: its main attackers, with a weight and the Energy they usually
/// attack with. Read from "# attackers: Name=weight/energy; ..." in the deck file.
#[derive(Clone, Default, Debug)]
pub struct Plan {
    pub attackers: Vec<(u16, f32, usize)>, // (name_id, weight, energy)
    /// "Library" Pokémon: attack cards that stay in the deck for an attack that copies
    /// the top card (Slowking's Seek Inspiration). Never benched; worth something when
    /// known to be on top. Read from "# library: Name; Name".
    pub library: Vec<u16>,
    /// Support Pokémon: there for an Ability, not to attack (Rabsca's Bench shield).
    /// The pilot gives them no Energy, doesn't open with them, and values having them
    /// in play. Read from "# support: Name=value; ...".
    pub support: Vec<(u16, f32)>,
}

impl Plan {
    pub fn from_deck_text(text: &str) -> Plan {
        let mut out = Plan::default();
        for line in text.lines() {
            if let Some(rest) = line.trim().strip_prefix("# support:") {
                for part in rest.split(';') {
                    let (name, v) = part.trim().rsplit_once('=').unwrap_or((part.trim(), "0"));
                    if let Some(d) = ct_core::cards::all_card_defs().iter().find(|d| d.name == name.trim()) {
                        out.support.push((d.name_id, v.trim().parse().unwrap_or(0.0)));
                    }
                }
                continue;
            }
            if let Some(rest) = line.trim().strip_prefix("# library:") {
                for name in rest.split(';') {
                    if let Some(d) = ct_core::cards::all_card_defs().iter().find(|d| d.name == name.trim()) {
                        out.library.push(d.name_id);
                    }
                }
                continue;
            }
            let Some(rest) = line.trim().strip_prefix("# attackers:") else { continue };
            for part in rest.split(';') {
                let part = part.trim();
                let Some((name, wv)) = part.rsplit_once('=') else { continue };
                let (w, e) = wv.split_once('/').unwrap_or((wv, "2"));
                let w: f32 = w.trim().parse().unwrap_or(0.5);
                let e: usize = e.trim().parse().unwrap_or(2);
                if let Some(d) = ct_core::cards::all_card_defs().iter().find(|d| d.name == name.trim()) {
                    out.attackers.push((d.name_id, w, e));
                }
            }
        }
        out
    }
    fn get(&self, name_id: u16) -> Option<(f32, usize)> {
        self.attackers.iter().find(|a| a.0 == name_id).map(|a| (a.1, a.2))
    }
}

thread_local! {
    /// Plans for the two seats in the current game (empty when not set).
    static PLANS: std::cell::RefCell<[Plan; 2]> = std::cell::RefCell::new([Plan::default(), Plan::default()]);
    static USE_PLANS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Look-ahead play that resolves copy-attacks, holds self-KO abilities and aims
    /// searches (on by default; "smart=0" turns it off for A/B tests).
    static USE_SMART: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

fn smart() -> bool {
    USE_SMART.with(|u| u.get())
}

pub fn set_plans(p0: Plan, p1: Plan) {
    PLANS.with(|p| *p.borrow_mut() = [p0, p1]);
}

/// The support value of a Pokémon in this player's plan, if it is a support Pokémon.
fn support_entry(p: PlayerId, name_id: u16) -> Option<f32> {
    if !USE_PLANS.with(|u| u.get()) {
        return None;
    }
    PLANS.with(|pl| pl.borrow()[p as usize].support.iter().find(|x| x.0 == name_id).map(|x| x.1))
}

fn plan_entry(p: PlayerId, name_id: u16) -> Option<(f32, usize)> {
    if !USE_PLANS.with(|u| u.get()) {
        return None;
    }
    PLANS.with(|pl| pl.borrow()[p as usize].get(name_id))
}

/// The attack a designated attacker aims for: the most expensive one it usually pays for.
fn plan_attack(d: &'static ct_core::cards::CardDef, energy: usize) -> Option<&'static ct_core::cards::AttackDef> {
    d.attacks
        .iter()
        .filter(|a| !a.cost.is_empty() && a.cost.len() <= energy.max(1))
        .max_by_key(|a| (a.cost.len(), a.damage))
        .or_else(|| d.attacks.iter().filter(|a| !a.cost.is_empty()).min_by_key(|a| a.cost.len()))
}

#[inline]
pub fn opp(p: PlayerId) -> PlayerId {
    1 - p
}

pub fn legal_list(s: &GameState) -> Vec<usize> {
    let m = s.legal_mask();
    let all: Vec<usize> = (0..m.len()).filter(|&i| m[i]).collect();
    // Never bench a library card from hand during the turn.
    if s.phase == GamePhase::PlayerTurn && s.pending.top().is_none() && USE_PLANS.with(|u| u.get()) {
        if let Some(actor) = s.acting_player() {
            let lib = PLANS.with(|pl| pl.borrow()[actor as usize].library.clone());
            if !lib.is_empty() {
                let kept: Vec<usize> = all
                    .iter()
                    .copied()
                    .filter(|&a| match Action::decode(a) {
                        Some(Action::SelectHand(h)) => hand_def(s, actor, h)
                            .map(|d| !(d.kind == CardKind::Pokemon && lib.contains(&d.name_id)))
                            .unwrap_or(true),
                        _ => true,
                    })
                    .collect();
                if !kept.is_empty() {
                    return kept;
                }
            }
        }
    }
    all
}

/// Value of the player's own known top card for a deck with a library: a library card
/// known to be on top is an attack ready to copy.
fn library_value(s: &GameState, p: PlayerId) -> f32 {
    if !USE_PLANS.with(|u| u.get()) {
        return 0.0;
    }
    PLANS.with(|pl| {
        let plan = &pl.borrow()[p as usize];
        if plan.library.is_empty() {
            return 0.0;
        }
        let ps = &s.players[p as usize];
        let mut v = 0.0;
        if let (Some(&top), Some(&known)) = (ps.deck.as_slice().last(), ps.knowledge.known_deck_top.as_slice().last()) {
            if top == known {
                let d = card_def(s.cards[top as usize].def_id);
                if plan.library.contains(&d.name_id) {
                    v += 70.0;
                }
            }
        }
        // Library cards in hand can be put back on top (Academy at Night).
        for &c in ps.hand.as_slice() {
            let d = card_def(s.cards[c as usize].def_id);
            if plan.library.contains(&d.name_id) {
                v += 12.0;
            }
        }
        v
    })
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

#[derive(Clone)]
pub struct Pilot {
    /// Resampled worlds per candidate action.
    pub samples: usize,
    /// Cap on distinct candidates tried per decision.
    pub max_cand: usize,
    pub w: Weights,
    pub trace: bool,
    /// Player-turns to look ahead from my turn (2 = through the opponent's reply).
    pub horizon: u16,
    /// Successive halving instead of equal samples per option.
    pub halving: bool,
    /// Tree search (information-set MCTS) over my whole remaining turn.
    pub mcts: bool,
    /// UCB exploration constant, in evaluation points.
    pub ucb_c: f32,
    /// Progressive widening factor below the root.
    pub widen: f32,
    /// Rule-policy version used in look-aheads.
    pub fp: u8,
    /// This pilot's deck plan (main attackers); set from the deck file.
    pub plan: Plan,
    /// Whether this pilot uses deck plans (its own and the opponent's).
    pub use_plans: bool,
    /// Weight of the conventional-play nudges (0 = off).
    pub prior: f32,
    pub smart: bool,
}

impl Default for Pilot {
    fn default() -> Self {
        Pilot { samples: 12, max_cand: 28, w: Weights::default(), trace: false, horizon: 4, halving: false, mcts: false, ucb_c: 250.0, widen: 0.5, fp: 1, plan: Plan::default(), use_plans: true, prior: 1.0, smart: true }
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
    if let Some(sv) = support_entry(p, d.name_id) {
        // A support Pokémon: worth its Ability, not its attack. Energy on it is wasted.
        v += sv - slot.energies.len() as f32 * w.energy * 0.5;
        v -= w.liability * d.prize_value as f32 * frac * frac;
        v += (hp - dmg) / 40.0;
        return v;
    }
    // Energy counts toward this Pokémon's main attack, matched by type.
    let (prov, any) = query_provided_energy_ext(s, slot);
    let planned = plan_entry(p, d.name_id);
    let main = match planned {
        Some((_, e)) => plan_attack(d, e),
        None => d.attacks.iter().filter(|a| !a.cost.is_empty()).max_by_key(|a| (a.cost.len(), a.damage)),
    };
    let boost = planned.map(|(wt, _)| 1.0 + 1.5 * wt).unwrap_or(1.0);
    if let Some(m) = main {
        let missing = missing_energy(&prov, any, m.cost);
        let have = m.cost.len() - missing;
        v += have as f32 * w.energy * boost;
        if missing == 0 {
            v += (w.ready + if si == 0 { 10.0 } else { 0.0 }) * boost;
        }
        let extra = slot.energies.len().saturating_sub(m.cost.len()).min(3);
        v += extra as f32 * w.energy * 0.35;
    } else {
        v += slot.energies.len().min(1) as f32 * 2.0;
    }
    if planned.is_some() {
        // A designated attacker on the board is progress in itself.
        v += 15.0 * boost;
    } else if si > 0 && d.prize_value >= 2 && slot.energies.len() == 0 {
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
    v += library_value(s, p);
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

thread_local! {
    static RESOLVING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Plays an attack whose engine probe stops at a choice (Seek Inspiration, Night Joker:
/// attacks that copy another attack) through to the end of its choices, and returns
/// (prizes taken, new damage on the opponent's Pokémon).
fn resolve_attack(s: &GameState, a: usize, rng: &mut Rng) -> Option<(u8, u32)> {
    if RESOLVING.with(|r| r.get()) {
        return None;
    }
    let me = s.acting_player()?;
    let o = opp(me);
    let dmg_sum = |g: &GameState| -> u32 {
        (0..MAX_SLOTS).map(|i| get_slot(g, o, SlotRef::from_index(i).unwrap()).damage as u32).sum()
    };
    let before = dmg_sum(s);
    let prizes = s.players[me as usize].prizes_left();
    let mut g = s.clone();
    g.step_index(a).ok()?;
    RESOLVING.with(|r| r.set(true));
    let mut k = 0;
    while !g.is_over() && g.acting_player() == Some(me) && g.pending.top().is_some() && k < 30 {
        let x = fast_policy_v(&g, rng, 1);
        if x == usize::MAX || g.step_index(x).is_err() {
            break;
        }
        k += 1;
    }
    RESOLVING.with(|r| r.set(false));
    let taken = prizes.saturating_sub(g.players[me as usize].prizes_left());
    Some((taken as u8, dmg_sum(&g).saturating_sub(before)))
}

thread_local! {
    /// Abilities that Knock Out their own Pokémon (Cursed Blast), found by trying them.
    static SELF_KO: std::cell::RefCell<std::collections::HashMap<u16, bool>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Plays an ability through its choices on a copy of the state.
fn resolve_ability(s: &GameState, a: usize, rng: &mut Rng) -> Option<GameState> {
    if RESOLVING.with(|r| r.get()) {
        return None;
    }
    let me = s.acting_player()?;
    let mut g = s.clone();
    g.step_index(a).ok()?;
    RESOLVING.with(|r| r.set(true));
    let mut k = 0;
    while !g.is_over() && g.acting_player() == Some(me) && g.pending.top().is_some() && k < 30 {
        let x = fast_policy_v(&g, rng, 1);
        if x == usize::MAX || g.step_index(x).is_err() {
            break;
        }
        k += 1;
    }
    RESOLVING.with(|r| r.set(false));
    Some(g)
}

/// For an ability that Knocks Out its own Pokémon: is using it now worth a prize?
/// Some(true) when it takes a prize or leaves their Active in range of this turn's
/// attack; Some(false) otherwise; None for an ordinary ability.
fn self_ko_ability_worth(s: &GameState, a: usize, si: usize, rng: &mut Rng) -> Option<bool> {
    let me = s.acting_player()?;
    let def = slot_def(s, me, si)?;
    let known = SELF_KO.with(|m| m.borrow().get(&def.id).copied());
    if known == Some(false) {
        return None;
    }
    let g = resolve_ability(s, a, rng)?;
    let lost = s.players[opp(me) as usize].prizes_left() > g.players[opp(me) as usize].prizes_left();
    if known.is_none() {
        SELF_KO.with(|m| m.borrow_mut().insert(def.id, lost));
    }
    if !lost && known.is_none() {
        return None;
    }
    if g.is_over() || g.players[me as usize].prizes_left() < s.players[me as usize].prizes_left() {
        return Some(true);
    }
    let o = opp(me);
    let hp = query_max_hp(&g, o, SlotRef::Active).saturating_sub(g.players[o as usize].active.damage);
    let legal = legal_list(&g);
    Some(hp > 0 && active_damage_now(&g, me, &legal) >= hp)
}

fn best_probe(s: &GameState, legal: &[usize], seed: u64, rng: &mut Rng) -> usize {
    let probes = s.probe_specific_actions(legal, seed);
    let mut best = legal[rng.gen_range(legal.len())];
    let mut best_v = f32::MIN;
    for mut p in probes {
        if smart() && p.damage_dealt_opp <= 0 && p.ko_opp == 0 && matches!(Action::decode(p.action_idx), Some(Action::Attack(_))) {
            if let Some((taken, dmg)) = resolve_attack(s, p.action_idx, rng) {
                p.ko_opp = taken.min(1) as _;
                p.prizes_taken_self = taken as _;
                p.damage_dealt_opp = dmg as _;
            }
        }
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
    fast_policy_v(s, rng, 1)
}

thread_local! {
    /// Damage estimate carried from the gust decision to the gust target choice.
    static GUST_HINT: std::cell::Cell<u16> = const { std::cell::Cell::new(0) };
}

/// Rough damage the actor's Active can do this turn (best legal attack), for gust decisions.
fn active_damage_now(s: &GameState, actor: PlayerId, legal: &[usize]) -> u16 {
    let atks: Vec<usize> = legal.iter().copied().filter(|&a| matches!(Action::decode(a), Some(Action::Attack(_)))).collect();
    if atks.is_empty() {
        return 0;
    }
    let mut best = 0u16;
    for p in s.probe_specific_actions(&atks, 17) {
        let d = p.damage_dealt_opp.max(0) as u16;
        best = best.max(d);
        if p.ko_opp > 0 {
            // Knocked the Active out: the attack does at least its remaining HP.
            let opp_active = &s.players[opp(actor) as usize].active;
            let hp = query_max_hp(s, opp(actor), SlotRef::Active);
            best = best.max(hp.saturating_sub(opp_active.damage));
        }
    }
    let _ = actor;
    best
}

/// Opponent's Benched Pokémon the actor's Active could Knock Out with `dmg`, best first:
/// (bench index, prize value).
fn gust_ko_targets(s: &GameState, actor: PlayerId, dmg: u16) -> Vec<(u8, u8)> {
    let o = opp(actor);
    let my_type = slot_def(s, actor, 0).map(|d| d.energy_type);
    let mut out = Vec::new();
    for b in 0..s.players[o as usize].bench.len() {
        let sr = SlotRef::from_index(b + 1).unwrap();
        let slot = get_slot(s, o, sr);
        let Some(top) = slot.top_card() else { continue };
        let d = card_def(s.cards[top as usize].def_id);
        let hp = query_max_hp(s, o, sr).saturating_sub(slot.damage);
        let eff = if my_type.is_some() && d.weakness == my_type { dmg.saturating_mul(2) } else { dmg };
        if hp > 0 && eff >= hp {
            out.push((b as u8, d.prize_value));
        }
    }
    out.sort_by(|x, y| y.1.cmp(&x.1));
    out
}

fn is_gust_card(name: &str) -> bool {
    matches!(name, "Boss's Orders" | "Prime Catcher" | "Counter Catcher" | "Pokémon Catcher" | "Lysandre")
}

/// Rule-based policy. Version 1 is the original; version 2 adds gusting for Knock Outs
/// and keeps its own Stadium in play.
pub fn fast_policy_v(s: &GameState, rng: &mut Rng, ver: u8) -> usize {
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
        if ver == 2 {
            if let PendingStep::GustSwitch { chooser, target_player } = step {
                if chooser == actor && target_player != actor {
                    // Pull up what the Active can Knock Out (most prizes first), else the
                    // most damaged multi-prize Pokémon.
                    let dmg = s.players[actor as usize].active.top_card().map(|_| {
                        let d = slot_def(s, actor, 0).unwrap();
                        d.attacks.iter().map(|a| a.damage).max().unwrap_or(0)
                    }).unwrap_or(0);
                    let kos = gust_ko_targets(s, actor, dmg.max(GUST_HINT.with(|g| g.get())));
                    let mut best = legal[0];
                    let mut bv = f32::MIN;
                    for &a in &legal {
                        if let Some(Action::SelectBench(b)) = Action::decode(a) {
                            let sr = SlotRef::from_index(b as usize + 1).unwrap();
                            let slot = get_slot(s, target_player, sr);
                            let Some(top) = slot.top_card() else { continue };
                            let d = card_def(s.cards[top as usize].def_id);
                            let hp = query_max_hp(s, target_player, sr).max(1) as f32;
                            let ko = kos.iter().any(|k| k.0 == b);
                            let v = if ko { 1000.0 * d.prize_value as f32 } else { 0.0 }
                                + d.prize_value as f32 * 30.0 * (slot.damage as f32 / hp)
                                + (rng.next_u64() % 100) as f32 * 0.01;
                            if v > bv {
                                bv = v;
                                best = a;
                            }
                        }
                    }
                    return best;
                }
            }
        }
        // A deck with a library stacks it: library cards go on top of the deck.
        let lib = if USE_PLANS.with(|u| u.get()) {
            PLANS.with(|pl| pl.borrow()[actor as usize].library.clone())
        } else {
            Vec::new()
        };
        if !lib.is_empty() {
            let is_lib = |c: u8| lib.contains(&card_def(s.cards[c as usize].def_id).name_id);
            match step {
                PendingStep::HandToBottom { draw_after, .. } if draw_after == ct_core::engine::HAND_TO_TOP => {
                    let picks: Vec<usize> = legal
                        .iter()
                        .copied()
                        .filter(|&a| matches!(Action::decode(a), Some(Action::SelectHand(h)) if s.players[actor as usize].hand.as_slice().get(h as usize).map(|&c| is_lib(c)).unwrap_or(false)))
                        .collect();
                    if !picks.is_empty() {
                        return picks[rng.gen_range(picks.len())];
                    }
                }
                PendingStep::SearchDeck { dest: ct_core::pending::SearchDest::TopDeck, .. } => {
                    let picks: Vec<usize> = legal
                        .iter()
                        .copied()
                        .filter(|&a| matches!(Action::decode(a), Some(Action::SelectDeck(d)) if s.players[actor as usize].deck.as_slice().get(d as usize).map(|&c| is_lib(c)).unwrap_or(false)))
                        .collect();
                    if !picks.is_empty() {
                        return picks[rng.gen_range(picks.len())];
                    }
                }
                _ => {}
            }
        }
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
        // Searches: weight what the deck needs (Energy it is short of, the next piece of
        // a planned line) over the rest.
        if ver != 3 && smart() && matches!(step, PendingStep::SearchDeck { .. }) {
            let picks: Vec<(usize, f32)> = legal
                .iter()
                .copied()
                .filter_map(|a| match Action::decode(a) {
                    Some(Action::SelectDeck(i)) => s.players[actor as usize]
                        .deck
                        .as_slice()
                        .get(i as usize)
                        .map(|&c| (a, search_weight(s, actor, card_def(s.cards[c as usize].def_id)))),
                    _ => None,
                })
                .collect();
            if !picks.is_empty() {
                if let Some(a) = pick_weighted(rng, &picks) {
                    return a;
                }
            }
        }
        // Prefer taking something over "done / fail to find".
        let non_done: Vec<usize> = legal.iter().copied().filter(|&a| a != 0).collect();
        if ver == 3 && !non_done.is_empty() {
            return non_done[0];
        }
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
            Action::UseAbility(si) => match if smart() { self_ko_ability_worth(s, a, si as usize, rng) } else { None } {
                Some(false) => {}
                _ => dev.push((a, 10.0)),
            },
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
                        CardKind::Trainer if ver == 2 && is_gust_card(d.name) => {
                            // Gust only when it sets up a Knock Out the Active can't get now.
                            let dmg = active_damage_now(s, actor, &legal);
                            let targets = gust_ko_targets(s, actor, dmg);
                            let opp_active_ko = {
                                let o = opp(actor);
                                let hp = query_max_hp(s, o, SlotRef::Active)
                                    .saturating_sub(s.players[o as usize].active.damage);
                                dmg >= hp
                            };
                            let active_prizes = slot_def(s, opp(actor), 0).map(|d| d.prize_value).unwrap_or(1);
                            if let Some(t) = targets.first() {
                                if !opp_active_ko || t.1 > active_prizes {
                                    GUST_HINT.with(|g| g.set(dmg));
                                    9.0
                                } else {
                                    0.05
                                }
                            } else {
                                0.05
                            }
                        }
                        CardKind::Trainer => match d.trainer_kind {
                            Some(TrainerKind::Supporter) => 5.0,
                            Some(TrainerKind::Stadium) => {
                                let mine = s.stadium.map(|(p, _)| p == actor).unwrap_or(false);
                                if s.stadium.is_none() {
                                    4.0
                                } else if ver == 2 && mine {
                                    0.0
                                } else {
                                    0.5
                                }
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
                        CardKind::Energy if slot_def(s, actor, slot_idx as usize).and_then(|t| support_entry(actor, t.name_id)).is_some() => 0.05,
                        CardKind::Energy => {
                            let tgt = get_slot(s, actor, SlotRef::from_index(slot_idx as usize).unwrap());
                            let td = slot_def(s, actor, slot_idx as usize);
                            let planned = td.and_then(|t| plan_entry(actor, t.name_id));
                            let main = td.and_then(|t| match planned {
                                Some((_, e)) => plan_attack(t, e),
                                None => t
                                    .attacks
                                    .iter()
                                    .filter(|x| !x.cost.is_empty())
                                    .max_by_key(|x| (x.cost.len(), x.damage)),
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
                                            + planned.map(|(wt, _)| 6.0 * wt).unwrap_or(0.0)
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
    let det = ver == 3;
    if !dev.is_empty() && (det || rng.gen_range(100) < 97) {
        // Highest tier first, random within near-equal weights.
        let top = dev.iter().map(|x| x.1).fold(f32::MIN, f32::max);
        let tier: Vec<(usize, f32)> = dev.iter().copied().filter(|x| x.1 >= top * 0.6).collect();
        if det {
            let a = tier.iter().fold(tier[0], |b, x| if x.1 > b.1 { *x } else { b }).0;
            return a;
        }
        if let Some(a) = pick_weighted(rng, &tier) {
            return a;
        }
    }
    // Swap in a stronger ready attacker before attacking.
    if !retreats.is_empty() && (det || rng.gen_range(100) < 85) {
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
    if !retreats.is_empty() && (det || rng.gen_range(10) < 7) {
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
        if let Some((wt, _)) = plan_entry(p, d.name_id) {
            best += 40.0 * wt;
        }
    }
    best
}

/// Play on with the fast policy until the horizon or the end of the game.
pub fn rollout(s: &mut GameState, stop_turn: u16, rng: &mut Rng) {
    rollout_v(s, stop_turn, rng, 1)
}

pub fn rollout_v(s: &mut GameState, stop_turn: u16, rng: &mut Rng, ver: u8) {
    let mut guard = 0;
    while !s.is_over() && s.turn < stop_turn && guard < 600 {
        let a = fast_policy_v(s, rng, ver);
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

impl Pilot {
    /// Apply "key=value,key=value" settings, e.g. "samples=48,sh=1,horizon=4".
    pub fn apply_cfg(&mut self, cfg: &str) {
        for kv in cfg.split(',').filter(|x| !x.is_empty()) {
            let (k, v) = kv.split_once('=').unwrap_or((kv, "1"));
            let f: f32 = v.parse().unwrap_or(1.0);
            match k {
                "samples" => self.samples = f as usize,
                "horizon" => self.horizon = f as u16,
                "sh" => self.halving = f != 0.0,
                "mcts" => self.mcts = f != 0.0,
                "c" => self.ucb_c = f,
                "widen" => self.widen = f,
                "fp" => self.fp = f as u8,
                "plans" => self.use_plans = f != 0.0,
                "prior" => self.prior = f,
                "smart" => self.smart = f != 0.0,
                "maxcand" => self.max_cand = f as usize,
                "w.prize" => self.w.prize = f,
                "w.basic" => self.w.basic = f,
                "w.stage1" => self.w.stage1 = f,
                "w.stage2" => self.w.stage2 = f,
                "w.energy" => self.w.energy = f,
                "w.hand" => self.w.hand = f,
                "w.liability" => self.w.liability = f,
                "w.ready" => self.w.ready = f,
                "w.exposure" => self.w.exposure = f,
                "w.terminal" => self.w.terminal = f,
                _ => panic!("unknown pilot setting {k}"),
            }
        }
    }
}

pub struct Decision {
    pub action: usize,
    pub n_cand: usize,
    pub best: f32,
}

impl Pilot {
    pub fn choose(&self, s: &GameState, rng: &mut Rng) -> Decision {
        USE_PLANS.with(|u| u.set(self.use_plans));
        USE_SMART.with(|u| u.set(self.smart));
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
        if self.mcts {
            return self.choose_mcts(s, me, &cands, stop_turn, rng);
        }
        let base = rng.next_u64();
        let seed_of = |k: usize| base ^ (k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let sample = |a: usize, k: usize| -> f32 {
            let seed = seed_of(k);
            let mut w = s.determinize(me, None, seed);
            if w.step_index(a).is_err() {
                return -1e6;
            }
            let mut rr = Rng::from_seed(seed ^ (k as u64).wrapping_mul(0x9E37_79B9));
            rollout_v(&mut w, stop_turn, &mut rr, self.fp);
            let ev = eval(&w, me, &self.w);
            if self.trace && std::env::var("TRACE_ROLLOUT").is_ok() {
                println!("        [{}] ev {:.0} turn {} | {} || {}", describe(s, a), ev, w.turn, board_line(&w, me), board_line(&w, opp(me)));
            }
            ev
        };
        let n = cands.len();
        let mut sum = vec![0.0f64; n];
        let mut cnt = vec![0usize; n];
        if self.halving && n > 2 {
            // Successive halving: same total budget as flat sampling, but weak options
            // are dropped early and the survivors get more worlds.
            let total = self.samples * n;
            let rounds = (usize::BITS - (n - 1).leading_zeros()) as usize; // ceil(log2 n)
            let mut alive: Vec<usize> = (0..n).collect();
            for _ in 0..rounds {
                let per = ((total / rounds) / alive.len()).max(1);
                for &i in &alive {
                    for _ in 0..per {
                        let k = cnt[i];
                        sum[i] += sample(cands[i], k) as f64;
                        cnt[i] += 1;
                    }
                }
                if alive.len() > 1 {
                    alive.sort_by(|&x, &y| (sum[y] / cnt[y] as f64).partial_cmp(&(sum[x] / cnt[x] as f64)).unwrap());
                    alive.truncate((alive.len() + 1) / 2);
                }
            }
        } else {
            for i in 0..n {
                for k in 0..self.samples {
                    sum[i] += sample(cands[i], k) as f64;
                    cnt[i] += 1;
                }
            }
        }
        // Pick by mean among the most-sampled options (successive halving's survivors).
        let max_cnt = *cnt.iter().max().unwrap();
        let mut best = cands[0];
        let mut best_v = f32::MIN;
        for i in 0..n {
            let v = (sum[i] / cnt[i].max(1) as f64) as f32 + prior(s, me, cands[i], &legal, self.prior);
            if self.trace {
                println!("      cand {:>8.1} ({} worlds)  {}", v, cnt[i], describe(s, cands[i]));
            }
            if cnt[i] == max_cnt && v > best_v {
                best_v = v;
                best = cands[i];
            }
        }
        Decision { action: best, n_cand: cands.len(), best: best_v }
    }
}

/// Small nudges toward conventional play, added to an option's average score. They only
/// decide near-ties: looking at noisy averages, the pilot otherwise retreats for no reason
/// or takes nothing from a search about as often as not.
fn prior(s: &GameState, me: PlayerId, a: usize, legal: &[usize], scale: f32) -> f32 {
    if scale == 0.0 {
        return 0.0;
    }
    let act = Action::decode(a).unwrap();
    let has = |f: &dyn Fn(Action) -> bool| legal.iter().any(|&x| Action::decode(x).map(|y| f(y)).unwrap_or(false));
    let v = match act {
        Action::EndOrDone => {
            if s.pending.top().is_some() {
                // "Done" while a search could still take a card.
                if has(&|y| matches!(y, Action::SelectDeck(_))) { -30.0 } else { 0.0 }
            } else if has(&|y| matches!(y, Action::Attack(_))) {
                -25.0
            } else {
                0.0
            }
        }
        Action::RetreatToBench(b) => {
            // Retreating is fine into a stronger ready attacker, otherwise discouraged.
            let here = attacker_score(s, me, 0);
            let there = attacker_score(s, me, b as usize + 1);
            if there > here + 10.0 { 0.0 } else { -20.0 }
        }
        Action::PlayHandOnSlot { hand_idx, slot_idx } => {
            let d = hand_def(s, me, hand_idx);
            let to_support = slot_def(s, me, slot_idx as usize).and_then(|t| support_entry(me, t.name_id)).is_some();
            if d.map(|d| d.kind == CardKind::Pokemon).unwrap_or(false) {
                8.0
            } else if d.map(|d| d.kind == CardKind::Energy).unwrap_or(false) && to_support {
                // Energy on a support Pokémon is wasted.
                -25.0
            } else {
                0.0
            }
        }
        Action::SelectHand(h) if matches!(s.pending.top(), Some(PendingStep::SetupChooseActive { .. })) => {
            // Don't open with a support Pokémon in the Active Spot.
            if hand_def(s, me, h).and_then(|d| support_entry(me, d.name_id)).is_some() { -30.0 } else { 0.0 }
        }
        Action::SelectDeck(i) => {
            let c = s.players[me as usize].deck.as_slice().get(i as usize).copied();
            c.map(|c| {
                let d = card_def(s.cards[c as usize].def_id);
                if !smart() { search_prior(s, me, d) } else if d.kind == CardKind::Energy && needs_energy(s, me) { 25.0 } else { search_prior(s, me, d) }
            })
            .unwrap_or(0.0)
        }
        _ => 0.0,
    };
    v * scale
}

/// Does the player want an Energy card from a search: a Pokémon in play (a planned
/// attacker when the deck has a plan) still short of its main attack, no Energy card
/// in hand, and the turn's attachment not made yet.
fn needs_energy(s: &GameState, me: PlayerId) -> bool {
    let ps = &s.players[me as usize];
    if ps.energy_attached_turn == s.turn {
        return false;
    }
    if ps.hand.as_slice().iter().any(|&c| card_def(s.cards[c as usize].def_id).kind == CardKind::Energy) {
        return false;
    }
    let has_plan = USE_PLANS.with(|u| u.get()) && PLANS.with(|pl| !pl.borrow()[me as usize].attackers.is_empty());
    (0..MAX_SLOTS).any(|si| {
        let Some(d) = slot_def(s, me, si) else { return false };
        let planned = plan_entry(me, d.name_id);
        if has_plan && planned.is_none() {
            return false;
        }
        let main = match planned {
            Some((_, e)) => plan_attack(d, e),
            None => d.attacks.iter().filter(|a| !a.cost.is_empty()).max_by_key(|a| (a.cost.len(), a.damage)),
        };
        let Some(m) = main else { return false };
        let slot = get_slot(s, me, SlotRef::from_index(si).unwrap());
        let (prov, any) = query_provided_energy_ext(s, slot);
        missing_energy(&prov, any, m.cost) > 0
    })
}

/// Weight for picking a card from a deck search inside look-aheads.
fn search_weight(s: &GameState, me: PlayerId, d: &'static ct_core::cards::CardDef) -> f32 {
    if d.kind == CardKind::Energy {
        return if needs_energy(s, me) { 8.0 } else { 0.5 };
    }
    let p = search_prior(s, me, d);
    if p >= 20.0 { 5.0 } else if p > 0.0 { 2.0 } else { 1.0 }
}

/// Nudge for taking a card from the deck: the next piece of a planned attacker's line,
/// or a library card for the top of the deck.
fn search_prior(s: &GameState, me: PlayerId, d: &'static ct_core::cards::CardDef) -> f32 {
    if !USE_PLANS.with(|u| u.get()) || d.kind != CardKind::Pokemon {
        return 0.0;
    }
    let top_dest = matches!(s.pending.top(), Some(PendingStep::SearchDeck { dest: ct_core::pending::SearchDest::TopDeck, .. }));
    PLANS.with(|pl| {
        let plan = &pl.borrow()[me as usize];
        if plan.library.contains(&d.name_id) {
            return if top_dest { 40.0 } else { 10.0 };
        }
        if top_dest {
            return 0.0;
        }
        let ps = &s.players[me as usize];
        let in_hand = ps.hand.as_slice().iter().any(|&c| card_def(s.cards[c as usize].def_id).name_id == d.name_id);
        if in_hand {
            return 0.0;
        }
        let on_board = |name_id: u16| {
            (0..MAX_SLOTS).any(|si| slot_def(s, me, si).map(|x| x.name_id == name_id).unwrap_or(false))
        };
        // A support Pokémon worth having, or the Basic it evolves from.
        if let Some(&(_, sv)) = plan.support.iter().find(|x| x.0 == d.name_id) {
            if sv > 0.0 {
                if on_board(d.name_id) {
                    return 0.0;
                }
                return match d.evolves_from {
                    Some(pre) if on_board(pre) => 30.0,
                    Some(_) => 0.0,
                    None => 15.0,
                };
            }
            let feeds = plan.support.iter().any(|&(nid, v)| {
                v > 0.0 && ct_core::cards::all_card_defs().iter().any(|x| x.name_id == nid && x.evolves_from == Some(d.name_id))
            });
            let line_on_board = on_board(d.name_id)
                || plan.support.iter().any(|&(nid, v)| v > 0.0 && on_board(nid));
            return if feeds && !line_on_board { 12.0 } else { 0.0 };
        }
        // An attacker in the plan, or the Stage 1 between a Basic and a planned Stage 2.
        let planned = plan.get(d.name_id).is_some()
            || plan.attackers.iter().any(|&(nid, _, _)| {
                ct_core::cards::all_card_defs().iter().any(|x| x.name_id == nid && x.evolves_from == Some(d.name_id))
            });
        if !planned {
            return 0.0;
        }
        match d.evolves_from {
            Some(pre) if on_board(pre) => 35.0,
            Some(_) => 5.0,
            None if !on_board(d.name_id) => 20.0,
            None => 0.0,
        }
    })
}

// ---------------------------------------------------------------------------
// Information-set MCTS over the acting player's remaining turn.
// ---------------------------------------------------------------------------

type Key = (u8, u32, u32);

struct Edge {
    key: Key,
    child: usize,
    visits: u32,
    total: f64,
    avail: u32,
}

#[derive(Default)]
struct Node {
    edges: Vec<Edge>,
    visits: u32,
}

impl Pilot {
    fn choose_mcts(&self, s: &GameState, me: PlayerId, root_cands: &[usize], stop_turn: u16, rng: &mut Rng) -> Decision {
        let root_turn = s.turn;
        let root_phase_setup = s.phase == GamePhase::Setup;
        let iters = (self.samples * root_cands.len()).max(32);
        let root_keys: Vec<Key> = root_cands.iter().map(|&a| action_key(s, me, a)).collect();
        let mut nodes: Vec<Node> = vec![Node::default()];
        let base = rng.next_u64();
        // Root options are tried in rounds, all on the same worlds (round j uses world j
        // for every option), so they are compared on equal luck like the flat search.
        // Below the root, a tree refines the rest of the turn.
        let rounds = (iters / root_cands.len()).max(1);
        for it in 0..rounds * root_cands.len() {
            let round = it / root_cands.len();
            let forced_root = root_keys[it % root_cands.len()];
            let seed = base ^ (round as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut w = s.determinize(me, None, seed);
            let mut rr = Rng::from_seed(seed ^ 0xA5A5_5A5A ^ (it as u64).wrapping_mul(31));
            let mut node = 0usize;
            let mut path: Vec<(usize, usize)> = Vec::new(); // (node, edge index)
            let mut depth = 0;
            loop {
                if w.is_over() || w.acting_player() != Some(me) {
                    break;
                }
                // Leave the tree once my turn is over (or setup is over).
                if root_phase_setup {
                    if w.phase != GamePhase::Setup {
                        break;
                    }
                } else if w.turn != root_turn {
                    break;
                }
                let legal = legal_list(&w);
                if legal.is_empty() {
                    break;
                }
                // Distinct options in this world.
                let mut opts: Vec<(Key, usize)> = Vec::new();
                for &a in &legal {
                    let k = action_key(&w, me, a);
                    if !opts.iter().any(|o| o.0 == k) {
                        opts.push((k, a));
                    }
                }
                if depth == 0 {
                    // The root only considers the candidates chosen by the caller.
                    opts.retain(|o| root_keys.contains(&o.0));
                    if opts.is_empty() {
                        break;
                    }
                }
                if opts.len() == 1 {
                    // Forced in this world: play it without branching.
                    if w.step_index(opts[0].1).is_err() {
                        break;
                    }
                    depth += 1;
                    continue;
                }
                // Edges for every available option, with availability counts.
                let mut avail_idx: Vec<usize> = Vec::with_capacity(opts.len());
                for o in &opts {
                    let ei = match nodes[node].edges.iter().position(|e| e.key == o.0) {
                        Some(i) => i,
                        None => {
                            nodes[node].edges.push(Edge { key: o.0, child: usize::MAX, visits: 0, total: 0.0, avail: 0 });
                            nodes[node].edges.len() - 1
                        }
                    };
                    nodes[node].edges[ei].avail += 1;
                    avail_idx.push(ei);
                }
                let visited: Vec<usize> = avail_idx.iter().copied().filter(|&e| nodes[node].edges[e].visits > 0).collect();
                let unvisited: Vec<usize> = avail_idx.iter().copied().filter(|&e| nodes[node].edges[e].visits == 0).collect();
                // Root: try every candidate. Deeper: progressive widening, adding the option
                // the fast policy would pick, so the tree grows along sensible lines first.
                let widen = if depth == 0 {
                    !unvisited.is_empty()
                } else {
                    let expanded = nodes[node].edges.iter().filter(|e| e.visits > 0).count() as f64;
                    visited.is_empty() || expanded < 1.0 + (nodes[node].visits as f64).sqrt() * self.widen as f64
                };
                let (ei, expand) = if depth == 0 {
                    let e = avail_idx.iter().copied().find(|&e| nodes[node].edges[e].key == forced_root).unwrap_or(avail_idx[0]);
                    (e, false)
                } else if widen {
                    let fa = fast_policy_v(&w, &mut rr, self.fp);
                    let fk = if fa == usize::MAX { opts[0].0 } else { action_key(&w, me, fa) };
                    let e = avail_idx.iter().copied().find(|&e| nodes[node].edges[e].key == fk).unwrap_or(avail_idx[0]);
                    (e, nodes[node].edges[e].visits == 0)
                } else {
                    let mut best = visited[0];
                    let mut bv = f64::MIN;
                    for &e in &visited {
                        let ed = &nodes[node].edges[e];
                        let mean = ed.total / ed.visits as f64;
                        let ucb = mean + self.ucb_c as f64 * ((ed.avail as f64).ln() / ed.visits as f64).sqrt();
                        if ucb > bv {
                            bv = ucb;
                            best = e;
                        }
                    }
                    (best, false)
                };
                let key = nodes[node].edges[ei].key;
                let a = opts.iter().find(|o| o.0 == key).unwrap().1;
                if w.step_index(a).is_err() {
                    break;
                }
                path.push((node, ei));
                if nodes[node].edges[ei].child == usize::MAX {
                    nodes.push(Node::default());
                    let c = nodes.len() - 1;
                    nodes[node].edges[ei].child = c;
                }
                node = nodes[node].edges[ei].child;
                depth += 1;
                if expand {
                    break;
                }
            }
            rollout_v(&mut w, stop_turn, &mut rr, self.fp);
            let v = eval(&w, me, &self.w) as f64;
            for &(n, e) in &path {
                nodes[n].visits += 1;
                let ed = &mut nodes[n].edges[e];
                ed.visits += 1;
                ed.total += v;
            }
        }
        // Robust child: the most-visited root option.
        let mut best = root_cands[0];
        let mut best_visits = 0;
        let mut best_v = 0.0f32;
        for (i, &a) in root_cands.iter().enumerate() {
            if let Some(e) = nodes[0].edges.iter().find(|e| e.key == root_keys[i]) {
                let mean = if e.visits > 0 { (e.total / e.visits as f64) as f32 } else { f32::MIN };
                if self.trace {
                    println!("      cand {:>8.1} ({} visits)  {}", mean, e.visits, describe(s, a));
                }
                if e.visits > best_visits || (e.visits == best_visits && mean > best_v) {
                    best_visits = e.visits;
                    best_v = mean;
                    best = a;
                }
            }
        }
        Decision { action: best, n_cand: root_cands.len(), best: best_v }
    }
}

pub fn describe(s: &GameState, a: usize) -> String {
    let actor = s.acting_player().unwrap_or(0);
    let label = s
        .describe_action(actor, a)
        .map(|u| u.label)
        .unwrap_or_else(|| format!("#{a}"));
    // Academy at Night reuses the "bottom of deck" step with a marker (see engine-fixes.patch).
    if let Some(PendingStep::HandToBottom { draw_after, .. }) = s.pending.top() {
        if draw_after == ct_core::engine::HAND_TO_TOP {
            return label.replace("on bottom of deck", "on top of deck");
        }
    }
    label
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
    let (p0, p1) = if a_seat == 0 { (pa.plan.clone(), pb.plan.clone()) } else { (pb.plan.clone(), pa.plan.clone()) };
    set_plans(p0, p1);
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
