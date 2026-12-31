//! Diagnostic: measures why the god-player features (organized faith, seers,
//! long-lost kin) do or do not activate in a live run. Reports per-camp max
//! mean piety, StandingStone counts, whether faith was ever organized, and kin
//! reunion / flood totals. Run:
//! `cargo run --release -p sim-core --example god_probe`

use sim_core::grid::StructureKind;
use sim_core::sim::{Simulation, WhisperKind};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut arg_iter = args.iter();
    let seed: u64 = arg_iter.next().and_then(|s| s.parse().ok()).unwrap_or(42);
    let years: u64 = arg_iter.next().and_then(|s| s.parse().ok()).unwrap_or(100);
    let hours = years * 24 * 365;
    let mut sim = Simulation::new(seed);
    let n_camps = sim.camp_governance.len();

    let mut max_mean_piety = vec![0u32; n_camps];
    let mut ever_organized = vec![false; n_camps];
    let mut days_above_40 = vec![0u32; n_camps];
    let mut seer_days = vec![0u32; n_camps];
    let mut prophesies = 0u32;

    for h in 0..hours {
        sim.step_hour();
        if h % 24 == 0 {
            for camp in 0..n_camps {
                let members: Vec<usize> = (0..sim.humans.alive.len())
                    .filter(|&i| sim.humans.alive[i] && sim.humans.camp_id[i] == camp)
                    .collect();
                if members.is_empty() {
                    continue;
                }
                let sum: u32 = members.iter().map(|&i| sim.humans.piety[i] as u32).sum();
                let mean = sum / members.len() as u32;
                if mean > max_mean_piety[camp] {
                    max_mean_piety[camp] = mean;
                }
                if mean >= 40 {
                    days_above_40[camp] += 1;
                }
                if sim.organized_faith[camp] {
                    ever_organized[camp] = true;
                }
                if sim.seer_of(camp).is_some() {
                    seer_days[camp] += 1;
                }
            }
            // Simulate an attentive player-god: prophecy through every
            // organized camp's seer (the Noah pattern), so the flood-avoidance
            // branch is exercised in live runs too.
            for camp in 0..n_camps {
                if let Some(seer) = sim.seer_of(camp) {
                    if sim.apply_whisper(WhisperKind::Prophecy { camp }, seer, 0) {
                        prophesies += 1;
                    }
                }
            }
        }
    }

    let mut stones = vec![0usize; n_camps];
    for s in &sim.grid.structures {
        if s.kind == StructureKind::StandingStone && s.camp_id < n_camps {
            stones[s.camp_id] += 1;
        }
    }

    println!("=== god_probe: seed {seed}, {years} years ===");
    for camp in 0..n_camps {
        println!(
            "camp {}: max_mean_piety={:>3} (thr 70)  days>=40: {:>3}  seer_days: {:>3}  ever_organized={}  standing_stones={}",
            camp, max_mean_piety[camp], days_above_40[camp], seer_days[camp], ever_organized[camp], stones[camp]
        );
    }
    // Why did a camp without a stone fail to raise one? Per-camp structure
    // count (cap = 10), collapse state, and the placement verdict at each
    // covenant offset.
    for camp in 0..n_camps {
        let structs = sim
            .grid
            .camp_structure_counts
            .get(camp)
            .copied()
            .unwrap_or(0);
        let collapsed = sim.camp_collapse[camp].is_some();
        let members = (0..sim.humans.alive.len())
            .filter(|&i| sim.humans.alive[i] && sim.humans.camp_id[i] == camp)
            .count();
        println!(
            "camp {}: structs={} collapsed={} living_members={}",
            camp, structs, collapsed, members
        );
        if stones[camp] > 0 {
            continue;
        }
        let (cr, cc) = (sim.camps[camp].r, sim.camps[camp].c);
        for (dr, dc) in [
            (7, 7),
            (8, 6),
            (6, 8),
            (9, 9),
            (7, 9),
            (9, 7),
            (10, 10),
            (5, 8),
            (8, 5),
        ] {
            let (r, c) = (cr + dr, cc + dc);
            println!(
                "  offset ({:>2},{:>2}): passable={} can_place={}",
                dr,
                dc,
                sim.grid.is_passable(r, c),
                sim.grid.can_place_structure_at(r, c, camp)
            );
        }
    }
    println!("prophesies issued by simulated player: {prophesies}");
    // Which camp do floods strike, and is that camp ever organized/warned?
    let mut target_counts = vec![0usize; n_camps];
    for f in &sim.floods {
        if f.camp < n_camps {
            target_counts[f.camp] += 1;
        }
    }
    for camp in 0..n_camps {
        if target_counts[camp] > 0 {
            println!(
                "  flood target camp {camp}: {} floods, ever_organized={}",
                target_counts[camp], ever_organized[camp]
            );
        }
    }
    let mut max_rel = 0.0_f32;
    let mut max_rel_pair = (0, 0);
    for a in 0..n_camps {
        for b in (a + 1)..n_camps {
            let rel = sim.culture.camp_relation(a, b);
            if rel > max_rel {
                max_rel = rel;
                max_rel_pair = (a, b);
            }
        }
    }
    println!(
        "kin_reunions: {}   floods: {} (warned: {})   max camp relation: {:.1} between {}<->{}",
        sim.kin_reunions.len(),
        sim.floods.len(),
        sim.floods.iter().filter(|f| f.warned).count(),
        max_rel,
        max_rel_pair.0,
        max_rel_pair.1
    );
    let pop = sim.humans.alive.iter().filter(|&&a| a).count();
    println!("final population: {pop}");
}
