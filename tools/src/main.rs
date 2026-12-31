mod report;

use report::{
    check_new_structures, diff, snapshot, to_human, to_json, CampGovernanceReport, EventKind,
    RunReport, TimelineEvent,
};
use sim_core::Simulation;
use std::process::exit;
use std::time::Instant;

struct Args {
    seed: u64,
    years: u32,
    trace: bool,
    json: bool,
    out: Option<String>,
    /// Repeatable observer whispers (card 5): `kind:human_id[:partner_id]`.
    whispers: Vec<String>,
    /// Exact run length in in-world hours (card 6); overrides --years.
    hours: Option<u64>,
    /// Print an in-world heartbeat to stderr for long runs (card 6).
    progress: bool,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut args = Args {
            seed: 42,
            years: 1,
            trace: false,
            json: false,
            out: None,
            whispers: Vec::new(),
            hours: None,
            progress: false,
        };
        let mut it = std::env::args().skip(1);
        while let Some(a) = it.next() {
            match a.as_str() {
                "--seed" => {
                    args.seed = it
                        .next()
                        .ok_or("--seed requires a value")?
                        .parse()
                        .map_err(|_| "--seed: invalid u64")?;
                }
                "--years" => {
                    args.years = it
                        .next()
                        .ok_or("--years requires a value")?
                        .parse()
                        .map_err(|_| "--years: invalid u32")?;
                }
                "--trace" => args.trace = true,
                "--json" => args.json = true,
                "--out" => {
                    args.out = Some(it.next().ok_or("--out requires a path")?);
                }
                "--whisper" => {
                    args.whispers
                        .push(it.next().ok_or("--whisper requires a value")?);
                }
                "--hours" => {
                    args.hours = Some(
                        it.next()
                            .ok_or("--hours requires a value")?
                            .parse()
                            .map_err(|_| "--hours: invalid u64")?,
                    );
                }
                "--progress" => args.progress = true,
                "--help" | "-h" => {
                    print_usage();
                    exit(0);
                }
                other => return Err(format!("unknown flag: {other}")),
            }
        }
        if args.years == 0 {
            return Err("--years must be at least 1".into());
        }
        Ok(args)
    }
}

fn print_usage() {
    println!(
        "Usage: tools [--seed <u64>] [--years <u32>] [--trace] [--json] [--out <path>]\
         [--whisper <spec>] [--hours <u64>] [--progress]\n\
         \n\
         Options:\n\
         \x20 --seed <u64>   RNG seed (default 42)\n\
         \x20 --years <u32>  years to simulate (default 1)\n\
         \x20 --hours <u64>  exact run length in hours (overrides --years)\n\
         \x20 --progress     stderr heartbeat every in-world 30 days\n\
         \x20 --trace       print a per-hour line for every hour\n\
         \x20 --json        emit a machine-readable JSON report instead of human\n\
         \x20 --out <path>  write the report to a file (same format as stdout)\n\
         \x20 --whisper <spec>  observer nudge: kind:id[:partner] — counsel, kinship, honor\n\
         \x20 --help        show this help"
    );
}

fn main() {
    let args = match Args::parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}");
            print_usage();
            exit(2);
        }
    };

    let mut sim = Simulation::new(args.seed);

    // Observer whispers (card 5): bounded nudges, applied at hour 0 so runs
    // stay reproducible. Unknown kinds are a usage error.
    for spec in &args.whispers {
        let parts: Vec<&str> = spec.split(':').collect();
        let kind = match parts[0] {
            "counsel" => sim_core::WhisperKind::SteadyCounsel,
            "kinship" => sim_core::WhisperKind::EncourageKinship,
            "honor" => sim_core::WhisperKind::QuietHonor,
            other => {
                eprintln!("error: unknown whisper kind: {other}");
                print_usage();
                exit(2);
            }
        };
        let a = parts
            .get(1)
            .and_then(|s| s.parse().ok())
            .ok_or(format!("--whisper {spec}: missing human id"))
            .unwrap_or_else(|e| {
                eprintln!("error: {e}");
                exit(2);
            });
        let b = parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(a);
        sim.apply_whisper(kind, a, b);
    }

    // Unbounded-time runs (card 6): --hours gives exact millennia-scale
    // lengths; the in-world day counter (u32) caps runs at ~11.7M years.
    let total_hours = match args.hours {
        Some(h) => h,
        None => 24 * 365 * u64::from(args.years),
    };
    if total_hours == 0 {
        eprintln!("error: run length must be at least 1 hour");
        exit(2);
    }
    if total_hours / 24 > u32::MAX as u64 {
        eprintln!("error: run too long for the in-world day counter (max ~11.7M years)");
        exit(2);
    }

    let start = Instant::now();
    let mut timeline: Vec<TimelineEvent> = Vec::new();
    let mut violations = Vec::new();
    let mut prev = snapshot(&sim);

    for h in 0..total_hours {
        sim.step_hour();
        if args.progress && h % (30 * 24) == 0 {
            eprintln!(
                "day {} hour {} — pop {}",
                sim.day,
                sim.hour,
                sim.humans.living()
            );
        }
        let curr = snapshot(&sim);
        for ev in diff(&prev, &curr, &sim) {
            if args.trace {
                println!("d{} h{}: {}", ev.day, ev.hour, detail_for(&ev));
            }
            timeline.push(ev);
        }
        let new_violations = check_new_structures(&sim, prev.structures_len);
        for v in &new_violations {
            if args.trace {
                println!(
                    "d{} h{}: spacing violation between structures {} and {}",
                    v.day, v.hour, v.id_a, v.id_b
                );
            }
            timeline.push(TimelineEvent {
                day: v.day,
                hour: v.hour,
                kind: EventKind::StructureSpacingViolation {
                    id_a: v.id_a,
                    id_b: v.id_b,
                    r: v.r,
                    c: v.c,
                },
            });
        }
        violations.extend(new_violations);
        prev = curr;
    }
    let elapsed = start.elapsed();

    let report = RunReport {
        seed: args.seed,
        hours: total_hours,
        days: sim.day,
        elapsed_secs: elapsed.as_secs_f64(),
        ticks_per_sec: total_hours as f64 / elapsed.as_secs_f64(),
        era: sim.culture.current_era.name().to_string(),
        era_bp: sim.culture.current_era.bp().to_string(),
        population: sim.humans.living(),
        births: sim.humans.births,
        marriages: sim.culture.marriages,
        quarrels: sim.culture.quarrels,
        structures: sim.grid.structures.len(),
        footpaths: sim.grid.footpath_count,
        tracks: sim.grid.track_count,
        stone_roads: sim.grid.stone_road_count,
        mean_piety: sim.culture.mean_piety,
        mean_diplomacy: sim.culture.mean_diplomacy,
        violations,
        timeline,
        world_history: sim.world_history.clone(),
        governance: sim
            .camp_governance
            .iter()
            .enumerate()
            .map(|(id, g)| CampGovernanceReport {
                camp_id: id,
                form: g.form.label().to_string(),
                legitimacy: g.legitimacy,
                holder: g
                    .holder
                    .and_then(|h| sim.humans.index_of(h))
                    .map(|ix| sim.humans.names[ix].clone()),
                crisis_hours: g.crisis_hours,
                reformed: g.reformed,
                collapsed: sim.camp_collapse[id].is_some(),
                stress: sim.camp_stress[id],
            })
            .collect(),
        governance_changes: sim.governance_history.clone(),
        legacy: sim.culture.legacy.clone(),
        forgotten_legacy: sim.culture.forgotten_legacy.clone(),
        forgotten_recipes: sim.discovery.forgotten_recipes.clone(),
        whispers: sim.whisper_log.clone(),
        organized_faith: sim.organized_faith.clone(),
        seers: (0..sim.camp_governance.len())
            .filter_map(|id| {
                sim.seer_of(id).and_then(|seer_id| {
                    sim.humans
                        .index_of(seer_id)
                        .map(|ix| (id, sim.humans.names[ix].clone()))
                })
            })
            .collect(),
        kin_reunions: sim.kin_reunions.clone(),
        floods: sim.floods.clone(),
        ruins: sim.grid.ruins.clone(),
    };

    let output = if args.json {
        to_json(&report)
    } else {
        to_human(&report)
    };

    if let Some(path) = &args.out {
        if let Err(e) = std::fs::write(path, &output) {
            eprintln!("error: could not write report to {path}: {e}");
            exit(2);
        }
        println!("Report written to {path}");
    } else {
        println!("{output}");
    }

    if !report.violations.is_empty() {
        eprintln!(
            "\n{} spacing violation(s) detected",
            report.violations.len()
        );
        exit(1);
    }
}

fn detail_for(ev: &TimelineEvent) -> String {
    match &ev.kind {
        EventKind::StructurePlaced {
            id,
            kind,
            r,
            c,
            builder,
        } => {
            format!("structure {id} ({kind}) placed at ({r}, {c}) by {builder}")
        }
        EventKind::Birth {
            child_name,
            camp_id,
        } => format!("birth of {child_name} (camp {camp_id})"),
        EventKind::Marriage => "marriage".to_string(),
        EventKind::Quarrel => "quarrel".to_string(),
        EventKind::EraChanged { era } => format!("era changed to {era}"),
        EventKind::StructureSpacingViolation { id_a, id_b, r, c } => {
            format!("spacing violation between structures {id_a} and {id_b} at ({r}, {c})")
        }
    }
}
