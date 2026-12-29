//! Diagnostic: per-year demographic trajectory (living, births, deaths by
//! cause, mean kcal/warmth, tool ownership) so stalls and extinction cascades
//! are visible without guessing.
use std::collections::BTreeMap;

fn main() {
    let mut sim = sim_core::Simulation::new(42);
    let mut prev_deaths = 0usize;
    let mut prev_alive: Vec<bool> = Vec::new();
    let mut prev_pos: Vec<(i32, i32)> = Vec::new();
    let mut death_snaps: Vec<String> = Vec::new();
    println!(
        "start living {} structures {}",
        sim.humans.living(),
        sim.grid.structures.len()
    );
    for year in 0..60 {
        for _ in 0..24 * 365 {
            sim.step_hour();
            if death_snaps.len() < 30 {
                if sim.humans.alive.len() > prev_alive.len() {
                    prev_alive.resize(sim.humans.alive.len(), true);
                    prev_pos.resize(sim.humans.alive.len(), (0, 0));
                }
                for i in 0..sim.humans.alive.len() {
                    if prev_alive[i] && !sim.humans.alive[i] {
                        let idx = sim_core::grid::WorldGrid::idx(sim.humans.r[i], sim.humans.c[i]);
                        let moved = prev_pos[i] != (sim.humans.r[i], sim.humans.c[i]);
                        let arrived = (sim.humans.r[i] - sim.humans.target_r[i]).abs() <= 1
                            && (sim.humans.c[i] - sim.humans.target_c[i]).abs() <= 1;
                        death_snaps.push(format!(
                            "day {} age {} kcal {:.0} food {} health {:.0} act {:?} timber {:.2} moved {} arrived {} target ({}, {}) at ({}, {})",
                            sim.day,
                            sim.humans.age_years[i],
                            sim.humans.kcal[i],
                            sim.humans.inv[i].food,
                            sim.humans.health[i],
                            sim.humans.action[i],
                            sim.grid.timber[idx],
                            moved,
                            arrived,
                            sim.humans.target_r[i],
                            sim.humans.target_c[i],
                            sim.humans.r[i],
                            sim.humans.c[i],
                        ));
                    }
                    prev_alive[i] = sim.humans.alive[i];
                    prev_pos[i] = (sim.humans.r[i], sim.humans.c[i]);
                }
            }
            if year < 2 && sim.day.is_multiple_of(30) && sim.hour == 0 {
                let mut w = 0.0;
                let mut k = 0.0;
                let mut n = 0;
                for i in 0..sim.humans.len() {
                    if sim.humans.alive[i] {
                        w += sim.humans.warmth[i];
                        k += sim.humans.kcal[i];
                        n += 1;
                    }
                }
                if n > 0 {
                    println!(
                        "  d{} m{}: living {n} kcal {:.0} warmth {:.1} deaths {}",
                        sim.day,
                        sim.day / 30,
                        k / n as f32,
                        w / n as f32,
                        sim.deaths.len()
                    );
                }
            }
        }
        let living = sim.humans.living();
        if year == 1 {
            for s in &death_snaps {
                println!("    death {s}");
            }
        }
        if year == 1 {
            let mut buck: [(u32, f32, u32, u32); 4] = [(0, 0.0, 0, 0); 4];
            let mut samples = Vec::new();
            for i in 0..sim.humans.len() {
                if !sim.humans.alive[i] {
                    continue;
                }
                let b = if sim.humans.age_years[i] < 5 {
                    0
                } else if sim.humans.age_years[i] < 18 {
                    1
                } else if sim.humans.age_years[i] <= 45 {
                    2
                } else {
                    3
                };
                buck[b].0 += 1;
                buck[b].1 += sim.humans.kcal[i];
                if sim.humans.inv[i].food == 0 {
                    buck[b].2 += 1;
                }
                if sim.humans.health[i] < 100.0 {
                    buck[b].3 += 1;
                }
                if sim.humans.health[i] < 100.0 && samples.len() < 8 {
                    let idx = sim_core::grid::WorldGrid::idx(sim.humans.r[i], sim.humans.c[i]);
                    samples.push(format!(
                        "age {} kcal {:.0} food {} health {:.0} act {:?} timber {:.2} at ({}, {})",
                        sim.humans.age_years[i],
                        sim.humans.kcal[i],
                        sim.humans.inv[i].food,
                        sim.humans.health[i],
                        sim.humans.action[i],
                        sim.grid.timber[idx],
                        sim.humans.r[i],
                        sim.humans.c[i],
                    ));
                }
            }
            for (b, (n, ks, f0, hu)) in buck.into_iter().enumerate() {
                let avg = if n > 0 { ks / n as f32 } else { 0.0 };
                println!("  bucket {b}: n {n} avg kcal {avg:.0} food0 {f0} hurt {hu}");
            }
            for s in &samples {
                println!("    sample {s}");
            }
        }
        let mut deaths_by_cause: BTreeMap<&str, u32> = BTreeMap::new();
        for d in &sim.deaths {
            *deaths_by_cause.entry(d.cause.kind()).or_insert(0) += 1;
        }
        // Who is dying: deaths this year, split by camp state and stuck foragers
        let new_deaths = &sim.deaths[prev_deaths..];
        prev_deaths = sim.deaths.len();
        let in_collapsed = new_deaths
            .iter()
            .filter(|d| {
                d.camp_id < sim.camp_collapse.len() && sim.camp_collapse[d.camp_id].is_some()
            })
            .count();
        let stuck = sim
            .humans
            .alive
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                sim.humans.action[*i] == sim_core::sim::ActionKind::Foraging
                    && (sim.humans.target_r[*i] != sim.humans.r[*i]
                        || sim.humans.target_c[*i] != sim.humans.c[*i])
            })
            .count();
        let collapsed_camps = sim.camp_collapse.iter().filter(|c| c.is_some()).count();
        println!(
            "  diag: deaths_this_year {} in_collapsed_camps {} stuck_foragers {} collapsed_camps {}",
            new_deaths.len(),
            in_collapsed,
            stuck,
            collapsed_camps
        );
        let mut kcal = 0.0;
        let mut warmth = 0.0;
        let mut tools = 0;
        let mut cloaks = 0;
        let mut n = 0;
        for i in 0..sim.humans.len() {
            if !sim.humans.alive[i] {
                continue;
            }
            kcal += sim.humans.kcal[i];
            warmth += sim.humans.warmth[i];
            tools += sim.humans.gear[i].tool as u32;
            cloaks += sim.humans.gear[i].cloak as u32;
            n += 1;
        }
        let kc = if n > 0 { kcal / n as f32 } else { 0.0 };
        let wr = if n > 0 { warmth / n as f32 } else { 0.0 };
        println!(
            "year {year:2}: living {living:3} births {:5} deaths {:?} kcal {kc:7.1} warmth {wr:6.1} tools {tools:3} cloaks {cloaks:3}",
            sim.humans.births, deaths_by_cause
        );
    }
}
