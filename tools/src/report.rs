//! Reporting for the tools crate: per-hour snapshots, timeline events, spacing
//! violations, and JSON/human report emission.

#[cfg(test)]
use sim_core::LegacyKind;
use sim_core::{
    CampStress, FloodEvent, GovernanceChange, KinReunion, LegacyEntry, RecipeKind, Ruin,
    Simulation, WhisperLog, WorldHistoryEntry,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineEvent {
    pub day: u32,
    pub hour: u32,
    pub kind: EventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventKind {
    StructurePlaced {
        id: u32,
        kind: &'static str,
        r: i32,
        c: i32,
        builder: String,
    },
    Birth {
        child_name: String,
        camp_id: usize,
    },
    Marriage,
    Quarrel,
    EraChanged {
        era: String,
    },
    StructureSpacingViolation {
        id_a: u32,
        id_b: u32,
        r: i32,
        c: i32,
    },
}

#[derive(Debug, Clone)]
pub struct TickSnapshot {
    pub day: u32,
    pub hour: u32,
    pub structures_len: usize,
    pub births: u32,
    pub marriages: u32,
    pub quarrels: u32,
    pub era: String,
}

pub fn snapshot(sim: &Simulation) -> TickSnapshot {
    TickSnapshot {
        day: sim.day,
        hour: sim.hour,
        structures_len: sim.grid.structures.len(),
        births: sim.humans.births,
        marriages: sim.culture.marriages,
        quarrels: sim.culture.quarrels,
        era: sim.culture.current_era.name().to_string(),
    }
}

pub fn diff(prev: &TickSnapshot, curr: &TickSnapshot, sim: &Simulation) -> Vec<TimelineEvent> {
    let mut events = Vec::new();

    if curr.structures_len > prev.structures_len {
        for s in &sim.grid.structures[prev.structures_len..curr.structures_len] {
            events.push(TimelineEvent {
                day: curr.day,
                hour: curr.hour,
                kind: EventKind::StructurePlaced {
                    id: s.id,
                    kind: s.kind.label(),
                    r: s.r,
                    c: s.c,
                    builder: s.builder_name.clone(),
                },
            });
        }
    }

    if curr.births > prev.births {
        let new_children = (curr.births - prev.births) as usize;
        let first_new_idx = sim.humans.len().saturating_sub(new_children);
        for i in first_new_idx..sim.humans.len() {
            events.push(TimelineEvent {
                day: curr.day,
                hour: curr.hour,
                kind: EventKind::Birth {
                    child_name: sim.humans.names[i].clone(),
                    camp_id: sim.humans.camp_id[i],
                },
            });
        }
    }

    if curr.marriages > prev.marriages {
        events.push(TimelineEvent {
            day: curr.day,
            hour: curr.hour,
            kind: EventKind::Marriage,
        });
    }

    if curr.quarrels > prev.quarrels {
        events.push(TimelineEvent {
            day: curr.day,
            hour: curr.hour,
            kind: EventKind::Quarrel,
        });
    }

    if curr.era != prev.era {
        events.push(TimelineEvent {
            day: curr.day,
            hour: curr.hour,
            kind: EventKind::EraChanged {
                era: curr.era.clone(),
            },
        });
    }

    events
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_emits_no_events_when_unchanged() {
        let sim = Simulation::new(42);
        let snap = snapshot(&sim);
        let events = diff(&snap, &snap, &sim);
        assert!(events.is_empty());
    }

    #[test]
    fn diff_emits_structure_event() {
        let mut sim = Simulation::new(42);
        let mut prev = snapshot(&sim);
        // Run until a structure is placed (bounded).
        for _ in 0..2000 {
            sim.step_hour();
            let curr = snapshot(&sim);
            if curr.structures_len > prev.structures_len {
                let events = diff(&prev, &curr, &sim);
                let placed: Vec<_> = events
                    .iter()
                    .filter(|e| matches!(e.kind, EventKind::StructurePlaced { .. }))
                    .collect();
                assert!(!placed.is_empty(), "expected a StructurePlaced event");
                let ev = placed[0];
                if let EventKind::StructurePlaced { id, r, c, .. } = ev.kind {
                    let s = &sim.grid.structures[prev.structures_len];
                    assert_eq!(id, s.id);
                    assert_eq!(r, s.r);
                    assert_eq!(c, s.c);
                }
                return;
            }
            prev = curr;
        }
        panic!("no structure was placed within 2000 hours");
    }

    #[test]
    fn diff_emits_birth_event() {
        let mut sim = Simulation::new(42);
        let mut prev = snapshot(&sim);
        for _ in 0..2000 {
            sim.step_hour();
            let curr = snapshot(&sim);
            if curr.births > prev.births {
                let events = diff(&prev, &curr, &sim);
                let births: Vec<_> = events
                    .iter()
                    .filter(|e| matches!(e.kind, EventKind::Birth { .. }))
                    .collect();
                assert!(!births.is_empty(), "expected a Birth event");
                return;
            }
            prev = curr;
        }
        panic!("no birth within 2000 hours");
    }
}

/// A spacing violation found between a newly placed structure and a previous one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpacingViolation {
    pub day: u32,
    pub hour: u32,
    pub id_a: u32,
    pub id_b: u32,
    pub r: i32,
    pub c: i32,
}

pub fn check_new_structures(sim: &Simulation, prev_len: usize) -> Vec<SpacingViolation> {
    let mut out = Vec::new();
    for new_idx in prev_len..sim.grid.structures.len() {
        let a = &sim.grid.structures[new_idx];
        for b in &sim.grid.structures[..new_idx] {
            let overlapping = (a.r - b.r).abs() < sim_core::MIN_STRUCTURE_SPACING
                && (a.c - b.c).abs() < sim_core::MIN_STRUCTURE_SPACING;
            if overlapping {
                out.push(SpacingViolation {
                    day: sim.day,
                    hour: sim.hour,
                    id_a: a.id,
                    id_b: b.id,
                    r: a.r,
                    c: a.c,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod spacing_tests {
    use super::*;
    use sim_core::{Structure, StructureKind};

    fn struct_at(id: u32, r: i32, c: i32) -> Structure {
        Structure {
            id,
            kind: StructureKind::Shelter,
            r,
            c,
            camp_id: 0,
            builder_name: "Test".into(),
        }
    }

    #[test]
    fn finds_spacing_violation_between_close_pair() {
        let mut sim = Simulation::new(42);
        let base = sim.grid.structures.len();
        sim.grid.structures.push(struct_at(100, 10, 10));
        sim.grid.structures.push(struct_at(101, 12, 12)); // within spacing of 100
        sim.grid.structures.push(struct_at(102, 100, 100)); // far away
        let violations = check_new_structures(&sim, base);
        assert_eq!(violations.len(), 1);
        let v = &violations[0];
        assert_eq!((v.id_a, v.id_b), (101, 100));
        assert_eq!((v.r, v.c), (12, 12));
    }

    #[test]
    fn all_spaced_out_pairs_yield_no_violations() {
        let mut sim = Simulation::new(42);
        let base = sim.grid.structures.len();
        sim.grid.structures.push(struct_at(100, 10, 10));
        sim.grid.structures.push(struct_at(101, 200, 200));
        let violations = check_new_structures(&sim, base);
        assert!(violations.is_empty());
    }
}

/// Per-camp governance snapshot for the final report (P0.5): form,
/// legitimacy, holder, crisis state, and the stressors biting at report time.
#[derive(Debug, Clone, PartialEq)]
pub struct CampGovernanceReport {
    pub camp_id: usize,
    pub form: String,
    pub legitimacy: f32,
    pub holder: Option<String>,
    pub crisis_hours: u32,
    pub reformed: bool,
    pub collapsed: bool,
    pub stress: CampStress,
}

/// The final report emitted by the tools binary.
#[derive(Debug, Clone)]
pub struct RunReport {
    pub seed: u64,
    pub hours: u64,
    pub days: u32,
    pub elapsed_secs: f64,
    pub ticks_per_sec: f64,
    pub era: String,
    pub era_bp: String,
    pub population: usize,
    pub births: u32,
    pub marriages: u32,
    pub quarrels: u32,
    pub structures: usize,
    pub footpaths: usize,
    pub tracks: usize,
    pub stone_roads: usize,
    pub mean_piety: u8,
    pub mean_diplomacy: u8,
    pub violations: Vec<SpacingViolation>,
    pub timeline: Vec<TimelineEvent>,
    pub world_history: Vec<WorldHistoryEntry>,
    /// Per-camp governance snapshot at report time (P0.5).
    pub governance: Vec<CampGovernanceReport>,
    /// Append-only log of governance-form transitions (P0.3/P0.5).
    pub governance_changes: Vec<GovernanceChange>,
    /// Cultural effects that outlive their camps (card 3).
    pub legacy: Vec<LegacyEntry>,
    /// Cultural effects that have been forgotten (card 4).
    pub forgotten_legacy: Vec<LegacyEntry>,
    /// Recipes forgotten since the run began (card 4).
    pub forgotten_recipes: Vec<RecipeKind>,
    /// Observer whispers spent during the run (card 5).
    pub whispers: Vec<WhisperLog>,
    /// Per-camp organized-religion flag at report time. The god is only
    /// perceivable through the seers of camps that have reached it.
    pub organized_faith: Vec<bool>,
    /// (camp, seer name) for every camp with organized faith.
    pub seers: Vec<(usize, String)>,
    /// Recorded long-lost-kin reunions (genealogy).
    pub kin_reunions: Vec<KinReunion>,
    /// Every flood the world has seen, warned or not (the Noah pattern).
    pub floods: Vec<FloodEvent>,
    pub ruins: Vec<Ruin>,
}

/// Escape a string for embedding inside a JSON string literal.
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn json_detail(kind: &EventKind) -> String {
    match kind {
        EventKind::StructurePlaced {
            id,
            kind,
            r,
            c,
            builder,
        } => {
            format!("Structure {id} ({kind}) placed at ({r}, {c}) by {builder}")
        }
        EventKind::Birth {
            child_name,
            camp_id,
        } => {
            format!("Birth of {child_name} (camp {camp_id})")
        }
        EventKind::Marriage => "Marriage".to_string(),
        EventKind::Quarrel => "Quarrel".to_string(),
        EventKind::EraChanged { era } => format!("Era changed to {era}"),
        EventKind::StructureSpacingViolation { id_a, id_b, r, c } => {
            format!("Spacing violation between structures {id_a} and {id_b} at ({r}, {c})")
        }
    }
}

fn json_event_kind(kind: &EventKind) -> &'static str {
    match kind {
        EventKind::StructurePlaced { .. } => "structure_placed",
        EventKind::Birth { .. } => "birth",
        EventKind::Marriage => "marriage",
        EventKind::Quarrel => "quarrel",
        EventKind::EraChanged { .. } => "era_changed",
        EventKind::StructureSpacingViolation { .. } => "spacing_violation",
    }
}

pub fn to_json(report: &RunReport) -> String {
    let mut s = String::new();
    s.push('{');
    s.push_str(&format!("\"seed\":{},", report.seed));
    s.push_str(&format!("\"hours\":{},", report.hours));
    s.push_str(&format!("\"days\":{},", report.days));
    s.push_str(&format!("\"elapsed_secs\":{:.3},", report.elapsed_secs));
    s.push_str(&format!("\"ticks_per_sec\":{:.1},", report.ticks_per_sec));
    s.push_str(&format!("\"era\":\"{}\",", json_escape(&report.era)));
    s.push_str(&format!("\"era_bp\":\"{}\",", json_escape(&report.era_bp)));
    s.push_str(&format!("\"population\":{},", report.population));
    s.push_str(&format!("\"births\":{},", report.births));
    s.push_str(&format!("\"marriages\":{},", report.marriages));
    s.push_str(&format!("\"quarrels\":{},", report.quarrels));
    s.push_str(&format!("\"structures\":{},", report.structures));
    s.push_str(&format!("\"footpaths\":{},", report.footpaths));
    s.push_str(&format!("\"tracks\":{},", report.tracks));
    s.push_str(&format!("\"stone_roads\":{},", report.stone_roads));
    s.push_str(&format!("\"mean_piety\":{},", report.mean_piety));
    s.push_str(&format!("\"mean_diplomacy\":{},", report.mean_diplomacy));

    s.push_str("\"violations\":[");
    for (i, v) in report.violations.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"day\":{},\"hour\":{},\"id_a\":{},\"id_b\":{},\"r\":{},\"c\":{}}}",
            v.day, v.hour, v.id_a, v.id_b, v.r, v.c
        ));
    }
    s.push_str("],");

    s.push_str("\"timeline\":[");
    for (i, e) in report.timeline.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"day\":{},\"hour\":{},\"kind\":\"{}\",\"detail\":\"{}\"}}",
            e.day,
            e.hour,
            json_event_kind(&e.kind),
            json_escape(&json_detail(&e.kind))
        ));
    }
    s.push_str("],");

    s.push_str("\"world_history\":[");
    for (i, e) in report.world_history.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"day\":{},\"hour\":{},\"camp_id\":{},\"cause\":\"{}\"}}",
            e.day,
            e.hour,
            e.camp_id,
            e.cause.kind()
        ));
    }
    s.push_str("],");

    s.push_str("\"governance\":[");
    for (i, g) in report.governance.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"camp_id\":{},\"form\":\"{}\",\"legitimacy\":{:.1},\"holder\":{},\"crisis_hours\":{},\"reformed\":{},\"collapsed\":{},\"raiding\":{},\"sick\":{},\"crowded\":{}}}",
            g.camp_id,
            json_escape(&g.form),
            g.legitimacy,
            match &g.holder {
                Some(h) => format!("\"{}\"", json_escape(h)),
                None => "null".to_string(),
            },
            g.crisis_hours,
            g.reformed,
            g.collapsed,
            g.stress.raiding,
            g.stress.sick,
            g.stress.crowded
        ));
    }
    s.push_str("],");

    s.push_str("\"governance_changes\":[");
    for (i, c) in report.governance_changes.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"day\":{},\"hour\":{},\"camp_id\":{},\"from\":\"{}\",\"to\":\"{}\",\"cause\":\"{}\"}}",
            c.day,
            c.hour,
            c.camp_id,
            json_escape(c.from.label()),
            json_escape(c.to.label()),
            c.cause.label()
        ));
    }
    s.push_str("],");

    s.push_str("\"legacy\":[");
    for (i, e) in report.legacy.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"kind\":\"{}\",\"camp_id\":{},\"day\":{},\"hour\":{},\"text\":\"{}\"}}",
            e.kind.label(),
            e.camp_id,
            e.day,
            e.hour,
            json_escape(&e.text)
        ));
    }
    s.push_str("],");

    s.push_str("\"forgotten_legacy\":[");
    for (i, e) in report.forgotten_legacy.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"kind\":\"{}\",\"camp_id\":{},\"day\":{},\"text\":\"{}\"}}",
            e.kind.label(),
            e.camp_id,
            e.day,
            json_escape(&e.text)
        ));
    }
    s.push_str("],");

    s.push_str("\"forgotten_recipes\":[");
    for (i, r) in report.forgotten_recipes.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!("\"{}\"", json_escape(r.label())));
    }
    s.push_str("],");

    s.push_str("\"whispers\":[");
    for (i, w) in report.whispers.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"day\":{},\"hour\":{},\"kind\":\"{}\",\"target_a\":{},\"target_b\":{}}}",
            w.day,
            w.hour,
            w.kind.label(),
            w.target_a,
            w.target_b
        ));
    }
    s.push_str("],");

    s.push_str("\"ruins\":[");
    for (i, r) in report.ruins.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"id\":{},\"kind\":\"{}\",\"r\":{},\"c\":{},\"camp_id\":{},\"collapsed_day\":{},\"integrity\":{:.2}}}",
            r.id, r.kind.label(), r.r, r.c, r.camp_id, r.collapsed_day, r.integrity
        ));
    }
    s.push_str("],");

    s.push_str("\"organized_faith\":[");
    for (i, f) in report.organized_faith.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(if *f { "true" } else { "false" });
    }
    s.push_str("],");

    s.push_str("\"seers\":[");
    for (i, (camp, name)) in report.seers.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"camp\":{},\"name\":\"{}\"}}",
            camp,
            json_escape(name)
        ));
    }
    s.push_str("],");

    s.push_str("\"kin_reunions\":[");
    for (i, k) in report.kin_reunions.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"day\":{},\"hour\":{},\"id_a\":{},\"id_b\":{},\"camp_a\":{},\"camp_b\":{},\"ancestor\":\"{}\",\"ancestor_id\":{},\"generations_apart\":{}}}",
            k.day,
            k.hour,
            k.id_a,
            k.id_b,
            k.camp_a,
            k.camp_b,
            json_escape(&k.ancestor_name),
            k.ancestor_id,
            k.generations_apart
        ));
    }
    s.push_str("],");

    s.push_str("\"floods\":[");
    for (i, f) in report.floods.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"day\":{},\"hour\":{},\"camp\":{},\"warned\":{},\"ended_day\":{}}}",
            f.day, f.hour, f.camp, f.warned, f.ended_day
        ));
    }
    s.push(']');

    s.push('}');
    s
}

pub fn to_human(report: &RunReport) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "Simulated {} days ({} hours) in {:.2}s ({:.0} ticks/sec)\n",
        report.days, report.hours, report.elapsed_secs, report.ticks_per_sec
    ));
    s.push_str(&format!(
        "Era: {} ({}) | Pop: {} (Births: {}, Marriages: {}, Quarrels: {})\n",
        report.era,
        report.era_bp,
        report.population,
        report.births,
        report.marriages,
        report.quarrels
    ));
    s.push_str(&format!(
        "Structures: {} | Footpaths: {} | Tracks: {} | Stone Roads: {}\n",
        report.structures, report.footpaths, report.tracks, report.stone_roads
    ));
    s.push_str(&format!(
        "Mean piety: {} | Mean diplomacy: {}\n",
        report.mean_piety, report.mean_diplomacy
    ));

    s.push_str(&format!(
        "\nGovernance ({} camps):\n",
        report.governance.len()
    ));
    if report.governance.is_empty() {
        s.push_str("  (none)\n");
    } else {
        for g in &report.governance {
            let holder = g.holder.as_deref().unwrap_or("none");
            let mut stress = Vec::new();
            if g.stress.raiding {
                stress.push("raided".to_string());
            }
            if g.stress.sick > 0 {
                stress.push(format!("{} sick", g.stress.sick));
            }
            if g.stress.crowded {
                stress.push("crowded".to_string());
            }
            let stress = if stress.is_empty() {
                "calm".to_string()
            } else {
                stress.join(", ")
            };
            s.push_str(&format!(
                "  camp {}: {} | legitimacy {:.1} | holder {} | crisis {}h | reformed: {} | collapsed: {} | stress: {}\n",
                g.camp_id,
                g.form,
                g.legitimacy,
                holder,
                g.crisis_hours,
                g.reformed,
                g.collapsed,
                stress
            ));
        }
    }

    s.push_str(&format!("\nViolations ({}):\n", report.violations.len()));
    if report.violations.is_empty() {
        s.push_str("  (none)\n");
    } else {
        for v in &report.violations {
            s.push_str(&format!(
                "  day {}, hour {} — structures {} and {} at ({}, {})\n",
                v.day, v.hour, v.id_a, v.id_b, v.r, v.c
            ));
        }
    }

    s.push_str(&format!(
        "\nWorld history ({} entries):\n",
        report.world_history.len()
    ));
    if report.world_history.is_empty() {
        s.push_str("  (none)\n");
    } else {
        for e in &report.world_history {
            s.push_str(&format!(
                "  day {}, hour {} — Camp {} collapsed: {}\n",
                e.day,
                e.hour,
                e.camp_id,
                e.cause.label()
            ));
        }
    }

    s.push_str(&format!(
        "\nGovernance changes ({}):\n",
        report.governance_changes.len()
    ));
    if report.governance_changes.is_empty() {
        s.push_str("  (none)\n");
    } else {
        for c in &report.governance_changes {
            s.push_str(&format!(
                "  day {}, hour {} — Camp {}: {} → {} ({})\n",
                c.day,
                c.hour,
                c.camp_id,
                c.from.label(),
                c.to.label(),
                c.cause.label()
            ));
        }
    }

    s.push_str(&format!("\nLegacy ({} entries):\n", report.legacy.len()));
    if report.legacy.is_empty() {
        s.push_str("  (none)\n");
    } else {
        for e in &report.legacy {
            s.push_str(&format!(
                "  Camp {} — {} (day {}, hour {}): {}\n",
                e.camp_id,
                e.kind.label(),
                e.day,
                e.hour,
                e.text
            ));
        }
    }

    s.push_str(&format!(
        "\nForgotten ({} entries):\n",
        report.forgotten_legacy.len()
    ));
    if report.forgotten_legacy.is_empty() {
        s.push_str("  (none)\n");
    } else {
        for e in &report.forgotten_legacy {
            s.push_str(&format!(
                "  Camp {} — {} (day {}): {}\n",
                e.camp_id,
                e.kind.label(),
                e.day,
                e.text
            ));
        }
    }

    s.push_str(&format!(
        "\nForgotten knowledge ({} recipes):\n",
        report.forgotten_recipes.len()
    ));
    if report.forgotten_recipes.is_empty() {
        s.push_str("  (none)\n");
    } else {
        for r in &report.forgotten_recipes {
            s.push_str(&format!("  {}\n", r.label()));
        }
    }

    s.push_str(&format!("\nWhispers ({} spent):\n", report.whispers.len()));
    if report.whispers.is_empty() {
        s.push_str("  (none)\n");
    } else {
        for w in &report.whispers {
            s.push_str(&format!(
                "  day {}, hour {} — {} (targets {}, {})\n",
                w.day,
                w.hour,
                w.kind.label(),
                w.target_a,
                w.target_b
            ));
        }
    }

    let organized = report.organized_faith.iter().filter(|f| **f).count();
    s.push_str(&format!(
        "\nFaith & Kin (organized faith: {}/{} camps):\n",
        organized,
        report.organized_faith.len()
    ));
    if report.seers.is_empty() {
        s.push_str("  (no seers — no camp has reached organized religion)\n");
    } else {
        for (camp, name) in &report.seers {
            s.push_str(&format!("  Camp {} — seer {}\n", camp, name));
        }
    }
    s.push_str(&format!(
        "  Long-lost kin reunions: {}\n",
        report.kin_reunions.len()
    ));
    for k in report.kin_reunions.iter().take(5) {
        s.push_str(&format!(
            "    day {}, hour {} — humans {} & {} (camps {}, {}) share ancestor {} ({} generations back)\n",
            k.day,
            k.hour,
            k.id_a,
            k.id_b,
            k.camp_a,
            k.camp_b,
            k.ancestor_name,
            k.generations_apart
        ));
    }
    if report.kin_reunions.len() > 5 {
        s.push_str(&format!(
            "    ... (+{} more — full list in --json)\n",
            report.kin_reunions.len() - 5
        ));
    }
    let warned = report.floods.iter().filter(|f| f.warned).count();
    s.push_str(&format!(
        "  Floods: {} (warned: {})\n",
        report.floods.len(),
        warned
    ));
    for f in report.floods.iter().take(5) {
        s.push_str(&format!(
            "    day {}, hour {} — struck camp {}, warned: {}\n",
            f.day,
            f.hour,
            f.camp,
            if f.warned { "yes" } else { "no" }
        ));
    }
    if report.floods.len() > 5 {
        s.push_str(&format!(
            "    ... (+{} more — full list in --json)\n",
            report.floods.len() - 5
        ));
    }

    s.push_str(&format!("\nRuins ({} remaining):\n", report.ruins.len()));
    if report.ruins.is_empty() {
        s.push_str("  (none)\n");
    } else {
        for r in &report.ruins {
            s.push_str(&format!(
                "  Camp {} — {} at ({}, {}), collapsed day {}, integrity {:.0}%\n",
                r.camp_id,
                r.kind.label(),
                r.r,
                r.c,
                r.collapsed_day,
                r.integrity * 100.0
            ));
        }
    }

    s.push_str(&format!("\nTimeline ({} events):\n", report.timeline.len()));
    if report.timeline.is_empty() {
        s.push_str("  (none)\n");
    } else {
        const MAX_SHOWN: usize = 20;
        for e in report.timeline.iter().take(MAX_SHOWN) {
            s.push_str(&format!(
                "  day {}, hour {} — {}\n",
                e.day,
                e.hour,
                json_detail(&e.kind)
            ));
        }
        if report.timeline.len() > MAX_SHOWN {
            s.push_str(&format!(
                "  ... (+{} more events — full timeline in --json)\n",
                report.timeline.len() - MAX_SHOWN
            ));
        }
    }
    s
}

#[cfg(test)]
mod report_tests {
    use super::*;

    fn sample_report() -> RunReport {
        RunReport {
            seed: 42,
            hours: 8760,
            days: 365,
            elapsed_secs: 1.23,
            ticks_per_sec: 7130.0,
            era: "Neolithic".to_string(),
            era_bp: "~10,000 BP".to_string(),
            population: 10,
            births: 2,
            marriages: 1,
            quarrels: 0,
            structures: 7,
            footpaths: 3,
            tracks: 1,
            stone_roads: 0,
            mean_piety: 54,
            mean_diplomacy: 50,
            violations: vec![SpacingViolation {
                day: 2,
                hour: 10,
                id_a: 3,
                id_b: 4,
                r: 100,
                c: 200,
            }],
            timeline: vec![
                TimelineEvent {
                    day: 2,
                    hour: 10,
                    kind: EventKind::StructurePlaced {
                        id: 5,
                        kind: "Wattle & Daub Shelter",
                        r: 100,
                        c: 200,
                        builder: "River \"Bend\" Guild".to_string(),
                    },
                },
                TimelineEvent {
                    day: 2,
                    hour: 11,
                    kind: EventKind::Marriage,
                },
            ],
            world_history: vec![WorldHistoryEntry {
                day: 3,
                hour: 12,
                camp_id: 1,
                cause: sim_core::CollapseCause::Starvation,
            }],
            governance: vec![CampGovernanceReport {
                camp_id: 1,
                form: "Shaman-Theocracy".to_string(),
                legitimacy: 41.5,
                holder: Some("Bran".to_string()),
                crisis_hours: 12,
                reformed: true,
                collapsed: false,
                stress: CampStress {
                    raiding: false,
                    sick: 2,
                    crowded: false,
                },
            }],
            governance_changes: vec![GovernanceChange {
                day: 3,
                hour: 12,
                camp_id: 1,
                from: sim_core::GovernanceForm::HouseholdAutonomy,
                to: sim_core::GovernanceForm::ShamanTheocracy,
                cause: sim_core::GovernanceChangeCause::LegitimacyCrisis,
            }],
            ruins: vec![sim_core::Ruin {
                id: 0,
                kind: sim_core::StructureKind::Hearth,
                r: 100,
                c: 200,
                camp_id: 1,
                collapsed_day: 3,
                collapsed_hour: 12,
                integrity: 0.8,
            }],
            legacy: vec![LegacyEntry {
                kind: LegacyKind::Taboo,
                camp_id: 1,
                day: 3,
                hour: 12,
                text: "Taboo of the Empty Granary".into(),
                integrity: 1.0,
            }],
            forgotten_legacy: Vec::new(),
            forgotten_recipes: Vec::new(),
            whispers: Vec::new(),
            organized_faith: Vec::new(),
            seers: Vec::new(),
            kin_reunions: Vec::new(),
            floods: Vec::new(),
        }
    }

    #[test]
    fn legacy_section_renders_in_both_formats() {
        let report = sample_report();
        let json = to_json(&report);
        assert!(json.contains("\"legacy\":["));
        assert!(json.contains("\"kind\":\"taboo\""));
        let human = to_human(&report);
        assert!(human.contains("Legacy (1 entries):"));
        assert!(human.contains("Taboo of the Empty Granary"));
    }

    #[test]
    fn json_escape_handles_quotes_backslashes_newlines() {
        assert_eq!(json_escape("a\"b"), "a\\\"b");
        assert_eq!(json_escape("a\\b"), "a\\\\b");
        assert_eq!(json_escape("a\nb"), "a\\nb");
        assert_eq!(json_escape("a\tb"), "a\\tb");
    }

    #[test]
    fn to_json_contains_expected_substrings() {
        let json = to_json(&sample_report());
        assert!(json.starts_with('{'));
        assert!(json.ends_with('}'));
        assert!(json.contains("\"violations\""));
        assert!(json.contains("\"timeline\""));
        assert!(json.contains("\"world_history\""));
        assert!(json.contains("\"governance\""));
        assert!(json.contains("\"governance_changes\""));
        assert!(json.contains("\"cause\":\"legitimacy crisis\""));
        assert!(json.contains("\"ruins\""));
        assert!(json.contains("\"integrity\":0.80"));
        assert!(json.contains("\"cause\":\"starvation\""));
        assert!(json.contains("\"id_a\":3"));
        assert!(json.contains("structure_placed"));
        // plain ASCII builder name must not be \u-escaped
        assert!(json.contains("River \\\"Bend\\\" Guild"));
        assert!(!json.contains("\\u0069")); // 'i' must not be escaped
    }

    #[test]
    fn to_human_contains_violation_coords_and_timeline_detail() {
        let human = to_human(&sample_report());
        assert!(human.contains("Violations (1)"));
        assert!(human.contains("(100, 200)"));
        assert!(human.contains("River"));
        assert!(human.contains("Timeline (2 events)"));
        assert!(human.contains("World history (1 entries)"));
        assert!(human.contains("Governance (1 camps)"));
        assert!(human.contains("Shaman-Theocracy"));
        assert!(human.contains("2 sick"));
        assert!(human.contains("Governance changes (1)"));
        assert!(human.contains("legitimacy crisis"));
        assert!(human.contains("Ruins (1 remaining)"));
        assert!(human.contains("integrity 80%"));
    }
}
