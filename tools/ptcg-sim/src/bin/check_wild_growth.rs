//! Samples Myriad Leaf Shower attacks from quick games and prints the damage next to the Energy
//! count, so the Wild Growth patch can be checked by hand (each Basic Grass counts twice
//! while Meganium is in play).
use ct_core::action::Action;
use ct_core::cards::card_def;
use ct_core::effect::{get_slot, wild_growth_active, query_provided_energy};
use ct_core::rng::Rng;
use ct_core::state::GameState;
use ct_core::types::SlotRef;
use ct_sets::{init_standard, parse_ptcgl_decklist};
use ptcgsim::fast_policy;
fn main() {
    init_standard();
    let a = parse_ptcgl_decklist(&std::fs::read_to_string("decks/hydrapple-atlanta-ian.txt").unwrap()).unwrap();
    let b = parse_ptcgl_decklist(&std::fs::read_to_string("decks/dragapult-owyn-laic.txt").unwrap()).unwrap();
    let mut shown = 0;
    let mut retreats = 0;
    for seed in 0..3000u64 {
        let mut g = GameState::new(a, b, seed);
        let mut rng = Rng::from_seed(seed + 99);
        while !g.is_over() {
            let act = fast_policy(&g, &mut rng);
            if act == usize::MAX { break; }
            let p = g.acting_player().unwrap();
            if p == 0 {
                if let Some(Action::Attack(i)) = Action::decode(act) {
                    let me = &g.players[0];
                    let top = me.active.top_card().unwrap();
                    let d = card_def(g.cards[top as usize].def_id);
                    let name = d.attacks[i as usize].name;
                    if (name == "Myriad Leaf Shower" || name == "Syrup Storm" || name == "Wood Hammer") && shown < 14 {
                        let wg = wild_growth_active(&g, 0);
                        let own = me.active.energies.len();
                        let opp_e = g.players[1].active.energies.len();
                        let mut allg = 0;
                        for si in 0..9 { let sl = get_slot(&g, 0, SlotRef::from_index(si).unwrap()); allg += sl.energies.len(); }
                        let opp_top = g.players[1].active.top_card().unwrap();
                        let od = card_def(g.cards[opp_top as usize].def_id);
                        let before = g.players[1].active.damage;
                        let prov = query_provided_energy(&g, &me.active);
                        let pr = g.probe_specific_actions(&[act], 1);
                        println!("{name}: WG={wg} own_cards={own} provided_G={} opp_active={} ({}hp, dmg {before}) opp_e={opp_e} all_G_cards={allg} -> dealt {} ko {}",
                            prov[0], od.name, od.hp, pr[0].damage_dealt_opp, pr[0].ko_opp);
                        shown += 1;
                    }
                }
                if let Some(Action::RetreatToBench(_)) = Action::decode(act) {
                    if wild_growth_active(&g, 0) && retreats < 4 {
                        let me = &g.players[0];
                        let top = me.active.top_card().unwrap();
                        println!("retreat {} cost {} with {} energy cards under WG", card_def(g.cards[top as usize].def_id).name, ct_core::effect::query_retreat_cost(&g, 0), me.active.energies.len());
                        retreats += 1;
                    }
                }
            }
            g.step_index(act).unwrap();
        }
        if shown >= 14 && retreats >= 4 { break; }
    }
}
