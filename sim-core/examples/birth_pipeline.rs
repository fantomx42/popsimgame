//! Diagnostic: where does the birth pipeline bottleneck — marriage formation
//! or couple co-location? Annual census for seed 42.
use sim_core::Simulation;

fn main() {
    let mut sim = Simulation::new(42);
    let mut prev_births = 0u32;
    let mut prev_deaths = 0usize;
    let mut prev_marriages = 0u32;
    for year in 0..70 {
        for _ in 0..24 * 365 {
            sim.step_hour();
        }
        let births = sim.humans.births - prev_births;
        prev_births = sim.humans.births;
        let new_deaths = &sim.deaths[prev_deaths..];
        prev_deaths = sim.deaths.len();
        let mut d_starv = 0;
        let mut d_old = 0;
        for d in new_deaths {
            match d.cause {
                sim_core::sim::DeathCause::Starvation => d_starv += 1,
                sim_core::sim::DeathCause::OldAge => d_old += 1,
                _ => {}
            }
        }
        let marriages = sim.culture.marriages - prev_marriages;
        prev_marriages = sim.culture.marriages;

        let mut married = 0;
        let mut fertile_unmarried = 0;
        let mut eligible_couples = 0;
        let mut eligible_seen = 0;
        for i in 0..sim.humans.len() {
            if !sim.humans.alive[i] {
                continue;
            }
            let fertile = (18..=46).contains(&sim.humans.age_years[i]);
            match sim.humans.spouse_id[i] {
                Some(sid) => {
                    married += 1;
                    if let Some(j) = sim.humans.index_of(sid) {
                        if sim.humans.alive[j]
                            && fertile
                            && (18..=46).contains(&sim.humans.age_years[j])
                            && sim.humans.kcal[i] > 1100.0
                            && sim.humans.kcal[j] > 1100.0
                            && sim.humans.warmth[i] >= 40.0
                            && sim.humans.warmth[j] >= 40.0
                        {
                            eligible_couples += 1;
                            eligible_seen += 1;
                        }
                    }
                }
                None => {
                    if fertile {
                        fertile_unmarried += 1;
                    }
                }
            }
        }
        eligible_couples /= 2; // counted from both sides
        let collapsed = sim.camp_collapse.iter().filter(|c| c.is_some()).count();
        println!(
            "y{year:2}: live {:3} births {:3} deaths {:3} (st {:3} oa {:3}) marr {:2} fert_un {:2} elig_cp {:2} collapsed {}",
            sim.humans.living(), births, d_starv + d_old, d_starv, d_old, marriages, fertile_unmarried, eligible_couples, collapsed
        );
        let _ = eligible_seen;
    }
}
