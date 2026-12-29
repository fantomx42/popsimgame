//! Emergent camp collapse, buffered by governance (P0.1–P0.2).
//!
//! Each camp is tracked for consecutive hours in which its mean kcal falls
//! below the starvation threshold or no harvestable resource remains within
//! the depletion radius. Those hours are *pressure signals* only — they drain
//! the camp's legitimacy while the stressor is active, but never collapse it
//! directly. A camp collapses exactly once, via governance failure: sustained
//! crisis hours (`CRISIS_LIMIT_HOURS`) with legitimacy exhausted
//! (`LEGITIMACY_EXHAUSTED`) — then a `WorldHistoryEntry` is appended.
//! Collapsed camps are excluded from action selection and harvest; their
//! humans stay alive but inert (physiology still ticks, no movement, no
//! gathering). Index stability is preserved — humans are never removed.

use crate::grid::{WorldGrid, COLS, ROWS};
use crate::sim::{FoundingCamp, Simulation};

/// Mean kcal of living humans in a camp below which starvation counter ticks.
pub const STARVATION_KCAL_THRESHOLD: f32 = 500.0;
/// Consecutive hours below the starvation threshold before collapse.
pub const STARVATION_LIMIT_HOURS: u32 = 240; // 10 days
/// Radius (in macro-cells) around a camp center scanned for harvestable resources.
pub const RESOURCE_DEPLETION_RADIUS: i32 = 10;
/// Consecutive hours with no harvestable resource in radius before collapse.
pub const DEPLETION_LIMIT_HOURS: u32 = 240; // 10 days

/// Why a camp collapsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollapseCause {
    Starvation,
    ResourceDepletion,
    /// Governance failed: a stressor was sustained under crisis until
    /// legitimacy was exhausted (the only collapse path since P0.2).
    GovernanceFailure,
}

impl CollapseCause {
    pub fn label(self) -> &'static str {
        match self {
            Self::Starvation => "Starvation",
            Self::ResourceDepletion => "Resource depletion",
            Self::GovernanceFailure => "Governance failure",
        }
    }

    pub fn kind(self) -> &'static str {
        match self {
            Self::Starvation => "starvation",
            Self::ResourceDepletion => "resource_depletion",
            Self::GovernanceFailure => "governance_failure",
        }
    }
}

/// One collapse event, recorded in the append-only world history log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldHistoryEntry {
    pub day: u32,
    pub hour: u32,
    pub camp_id: usize,
    pub cause: CollapseCause,
}

impl WorldHistoryEntry {
    /// Human-readable one-liner. No ruin/death claims — the camp is marked
    /// collapsed, humans stay alive but inert.
    pub fn text(&self, camp: &FoundingCamp) -> String {
        format!(
            "Day {} — Camp {} ({}) collapsed: {}",
            self.day,
            self.camp_id,
            camp.faction.name,
            self.cause.label()
        )
    }
}

impl Simulation {
    /// Evaluate camp collapse for every not-yet-collapsed camp. Called at the
    /// end of `step_hour`. Idempotent-by-guard: collapsed camps are skipped.
    pub fn evaluate_collapse(&mut self) {
        let camp_count = self.camps.len();
        for camp_id in 0..camp_count {
            if self.camp_collapse[camp_id].is_some() {
                continue;
            }

            // Starvation: mean kcal of living humans in the camp.
            let mut sum = 0.0_f32;
            let mut count = 0_u32;
            for (i, camp) in self.humans.camp_id.iter().enumerate() {
                if *camp == camp_id {
                    sum += self.humans.kcal[i];
                    count += 1;
                }
            }
            let mean = if count > 0 { sum / count as f32 } else { 0.0 };
            if count > 0 && mean < STARVATION_KCAL_THRESHOLD {
                self.starvation_hours[camp_id] += 1;
            } else {
                self.starvation_hours[camp_id] = 0;
            }

            // Resource depletion: no harvestable resource within radius.
            let camp = self.camps[camp_id].clone();
            let mut has_resource = false;
            let r_lo = (camp.r - RESOURCE_DEPLETION_RADIUS).max(0);
            let r_hi = (camp.r + RESOURCE_DEPLETION_RADIUS).min(ROWS as i32 - 1);
            let c_lo = (camp.c - RESOURCE_DEPLETION_RADIUS).max(0);
            let c_hi = (camp.c + RESOURCE_DEPLETION_RADIUS).min(COLS as i32 - 1);
            'outer: for r in r_lo..=r_hi {
                for c in c_lo..=c_hi {
                    let idx = WorldGrid::idx(r, c);
                    if self.grid.timber[idx] > 0.25
                        || self.grid.reed[idx] > 0.22
                        || self.grid.clay[idx] > 0.22
                        || self.grid.stone[idx] > 0.22
                    {
                        has_resource = true;
                        break 'outer;
                    }
                }
            }
            if has_resource {
                self.depletion_hours[camp_id] = 0;
            } else {
                self.depletion_hours[camp_id] += 1;
            }

            // P0.1: stressors are pressure signals, not direct collapse.
            // Sustained starvation/depletion hours drain legitimacy; the
            // camp collapses only if governance cannot absorb the pressure.
            let stressed = count > 0 && mean < STARVATION_KCAL_THRESHOLD
                || self.starvation_hours[camp_id] > 0
                || self.depletion_hours[camp_id] > 0;
            if stressed {
                let gov = &mut self.camp_governance[camp_id];
                // Pressure deepens with sustained hours: a camp at the old
                // starvation limit bleeds ~2.2x the baseline rate.
                let depth = 1.0
                    + self.starvation_hours[camp_id].min(STARVATION_LIMIT_HOURS) as f32
                        / STARVATION_LIMIT_HOURS as f32;
                gov.legitimacy = (gov.legitimacy - LEGITIMACY_BLEED * depth).max(0.0);
            }

            // P0.2: governance failure → collapse. Crises sustained past the
            // limit with legitimacy exhausted end the camp.
            let gov = &self.camp_governance[camp_id];
            let governance_failed = stressed
                && gov.crisis_hours >= CRISIS_LIMIT_HOURS
                && gov.legitimacy <= LEGITIMACY_EXHAUSTED;
            if governance_failed {
                self.mark_collapsed(camp_id, CollapseCause::GovernanceFailure);
            }
        }
    }

    fn mark_collapsed(&mut self, camp_id: usize, cause: CollapseCause) {
        self.camp_collapse[camp_id] = Some(cause);
        self.world_history.push(WorldHistoryEntry {
            day: self.day,
            hour: self.hour,
            camp_id,
            cause,
        });
        // Physical remnant: convert the camp's structures into decaying ruins.
        self.grid.place_ruins_for_camp(camp_id, self.day, self.hour);
        // Folklore: record a story about the fall.
        let camp_label = self.camps[camp_id].faction.name.to_string();
        self.culture
            .record_collapse_lore(&camp_label, cause.label());
    }
}

// ---------------------------------------------------------------------------
// Governance v2 (P0.0): endogenous governance forms + legitimacy meters.
//
// Design decision (goals.md / card 1): stressors (starvation, depletion, and
// later war/disease/migration) must only collapse a camp when governance
// fails — well-governed populations survive stressors. P0.0 added the data
// model and legitimacy dynamics; P0.1–P0.2 (above) re-routed `evaluate_collapse`
// so camps collapse only through governance failure.
// ---------------------------------------------------------------------------

/// One endogenous governance form a camp can adopt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GovernanceForm {
    ElderCouncil,
    ShamanTheocracy,
    WarChief,
    CampConfederation,
    HouseholdAutonomy,
}

impl GovernanceForm {
    pub fn label(self) -> &'static str {
        match self {
            Self::ElderCouncil => "Elder Council",
            Self::ShamanTheocracy => "Shaman-Theocracy",
            Self::WarChief => "War Chief",
            Self::CampConfederation => "Camp Confederation",
            Self::HouseholdAutonomy => "Household Autonomy",
        }
    }

    pub fn kind(self) -> &'static str {
        match self {
            Self::ElderCouncil => "elder_council",
            Self::ShamanTheocracy => "shaman_theocracy",
            Self::WarChief => "war_chief",
            Self::CampConfederation => "camp_confederation",
            Self::HouseholdAutonomy => "household_autonomy",
        }
    }
}

/// Per-camp governance state (one slot per camp on `Simulation`).
/// `holder` is the human id of the camp member with the best leadership
/// score (age + reputation + reasoning), recomputed each hour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CampGovernance {
    pub form: GovernanceForm,
    pub legitimacy: f32,
    pub holder: Option<u32>,
    /// Consecutive hours under active stress while legitimacy is low.
    /// Later phases consume this for governance-failure collapse and
    /// crisis-driven form transitions.
    pub crisis_hours: u32,
    /// True while a crisis-driven transition holds the camp in its new form
    /// (P0.3). Cleared when the camp is under no pressure again, so the
    /// demographic (founding) form resumes.
    pub reformed: bool,
}

/// Upper bound of the legitimacy meter.
pub const LEGITIMACY_MAX: f32 = 100.0;
/// Baseline cohesion a camp drifts toward when nothing pushes it.
const LEGITIMACY_BASELINE: f32 = 55.0;
/// Legitimacy below this while a stressor is active ticks crisis hours.
pub const LEGITIMACY_CRISIS_THRESHOLD: f32 = 30.0;
/// How fast legitimacy drifts toward its hourly target (per hour).
const LEGITIMACY_DRIFT: f32 = 0.02;
/// Legitimacy bled per hour while a pressure signal (starvation/depletion
/// hours) is active — sustained stress erodes governance (P0.1).
const LEGITIMACY_BLEED: f32 = 0.35;
/// Legitimacy at or below this counts as exhausted (P0.2).
pub const LEGITIMACY_EXHAUSTED: f32 = 0.0;
/// Consecutive crisis hours past which an exhausted camp collapses (P0.2).
pub const CRISIS_LIMIT_HOURS: u32 = 360; // 15 days

/// Legitimacy that makes a camp receptive to a change of governance (P0.3).
/// The holder keeps power until legitimacy sinks this far in sustained crisis.
pub const LEGITIMACY_UNSTABLE: f32 = 25.0;
/// Consecutive crisis hours past which an unstable camp reconsiders its form.
pub const REFORM_AFTER_HOURS: u32 = 48; // 2 days of sustained crisis
/// Legitimacy a crisis-driven transition lifts a camp back to (P0.3): the new
/// form earns a measure of trust, but never a free pass — the stressor keeps
/// biting and crisis hours keep ticking from here on.
pub const REFORM_LEGITIMACY_FLOOR: f32 = 25.0;

/// Deterministically pick the initial governance form from founding-camp
/// stats (P0.0): piety first, then elder years, then warlike reputation,
/// then population size, defaulting to household autonomy for small camps.
pub fn derive_initial_form(
    mean_piety: f32,
    mean_age: f32,
    mean_reputation: f32,
    population: usize,
) -> GovernanceForm {
    let pressure = if mean_piety >= 60.0 {
        GovernancePressure::Ritual
    } else if mean_age >= 25.0 {
        GovernancePressure::Continuity
    } else if mean_reputation >= 55.0 {
        GovernancePressure::Strength
    } else if population >= 12 {
        GovernancePressure::Coordination
    } else {
        GovernancePressure::Autonomy
    };
    pressure.form()
}

/// The endogenous pressure a camp feels under crisis — what the population
/// would need a new form of governance to solve (P0.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GovernancePressure {
    Ritual,
    Continuity,
    Strength,
    Coordination,
    Autonomy,
}

impl GovernancePressure {
    /// Same precedence as the founding rule: ritual, continuity, strength,
    /// coordination, autonomy.
    fn form(self) -> GovernanceForm {
        match self {
            Self::Ritual => GovernanceForm::ShamanTheocracy,
            Self::Continuity => GovernanceForm::ElderCouncil,
            Self::Strength => GovernanceForm::WarChief,
            Self::Coordination => GovernanceForm::CampConfederation,
            Self::Autonomy => GovernanceForm::HouseholdAutonomy,
        }
    }
}

/// Why a camp changed its governance form (P0.3), logged with every switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GovernanceChangeCause {
    /// Sustained legitimacy crisis forced the camp to reconsider its form.
    LegitimacyCrisis,
    /// Gradual demographic drift (piety, elder years, reputation, size)
    /// shifted what the camp's situation demands.
    DemographicDrift,
}

impl GovernanceChangeCause {
    pub fn label(self) -> &'static str {
        match self {
            Self::LegitimacyCrisis => "legitimacy crisis",
            Self::DemographicDrift => "demographic drift",
        }
    }
}

/// One governance-form transition, appended to `Simulation::governance_history`
/// (P0.3) and surfaced by tools reporting (P0.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GovernanceChange {
    pub day: u32,
    pub hour: u32,
    pub camp_id: usize,
    pub from: GovernanceForm,
    pub to: GovernanceForm,
    pub cause: GovernanceChangeCause,
}

impl Simulation {
    /// Evaluate governance for every living camp. Called at Stage 6 of
    /// `step_hour`, before `evaluate_collapse`. Legitimacy drifts toward a
    /// target built from leadership fit, camp diplomacy and food security,
    /// and is dragged down directly while a stressor is active. Camps with
    /// low legitimacy under active stress accumulate `crisis_hours`.
    pub fn evaluate_governance(&mut self) {
        let camp_count = self.camps.len();
        for camp_id in 0..camp_count {
            if self.camp_collapse[camp_id].is_some() {
                continue;
            }

            // Camp demographics — living members only.
            let mut count = 0_u32;
            let mut kcal = 0.0_f32;
            let mut piety = 0_u32;
            let mut age = 0_u32;
            let mut rep = 0_u32;
            let mut holder: Option<u32> = None;
            let mut holder_score = f32::NEG_INFINITY;
            for (i, camp) in self.humans.camp_id.iter().enumerate() {
                if *camp != camp_id || !self.humans.alive[i] {
                    continue;
                }
                count += 1;
                kcal += self.humans.kcal[i];
                piety += self.humans.piety[i] as u32;
                age += self.humans.age_years[i] as u32;
                rep += self.humans.reputation[i] as u32;
                let score = self.humans.age_years[i] as f32 * 0.5
                    + self.humans.reputation[i] as f32 * 0.5
                    + self.humans.iq[i].v as f32 * 0.25;
                if score > holder_score {
                    holder_score = score;
                    holder = Some(self.humans.ids[i]);
                }
            }
            if count == 0 {
                continue;
            }
            let mean_kcal = kcal / count as f32;
            let mean_piety = piety as f32 / count as f32;
            let mean_age = age as f32 / count as f32;
            let mean_rep = rep as f32 / count as f32;

            // Leadership fit: does the camp contain the globally best shaman
            // or elder? A recognized leader strengthens governance.
            let mut leader_at_home = false;
            for leader in [self.culture.shaman_id, self.culture.elder_id]
                .into_iter()
                .flatten()
            {
                if let Some(i) = self.humans.index_of(leader) {
                    if self.humans.camp_id[i] == camp_id && self.humans.alive[i] {
                        leader_at_home = true;
                    }
                }
            }

            // Diplomacy with every other living camp.
            let others: Vec<usize> = (0..camp_count)
                .filter(|&o| o != camp_id && self.camp_collapse[o].is_none())
                .collect();
            let mean_diplomacy = if others.is_empty() {
                60.0
            } else {
                others
                    .iter()
                    .map(|&o| self.culture.camp_relation(camp_id, o))
                    .sum::<f32>()
                    / others.len() as f32
            };

            // Hourly legitimacy target: baseline + leadership + diplomacy +
            // food security, minus a direct drag while a stressor is active.
            let stressed = mean_kcal < STARVATION_KCAL_THRESHOLD
                || self.starvation_hours[camp_id] > 0
                || self.depletion_hours[camp_id] > 0;
            let mut target = LEGITIMACY_BASELINE;
            if leader_at_home {
                target += 15.0;
            }
            target += (mean_diplomacy - 60.0) * 0.20;
            target += ((mean_kcal - STARVATION_KCAL_THRESHOLD) / 50.0).clamp(-15.0, 10.0);
            if stressed {
                target -= 20.0;
                // Deeper deficits hurt governance more: an extra drag scaling
                // with how far the camp sits below the starvation threshold.
                let deficit = (STARVATION_KCAL_THRESHOLD - mean_kcal).max(0.0);
                target -= (deficit / 50.0).clamp(0.0, 15.0);
            }
            let target = target.clamp(0.0, LEGITIMACY_MAX);

            let gov = &mut self.camp_governance[camp_id];
            if !stressed {
                // A camp under no pressure no longer holds its crisis form.
                gov.reformed = false;
            }
            let reform = stressed
                && gov.legitimacy < LEGITIMACY_UNSTABLE
                && gov.crisis_hours >= REFORM_AFTER_HOURS;
            let wanted_form = if reform || gov.reformed {
                // P0.3 crisis reform: under sustained legitimacy crisis the
                // camp reconsiders its form. Piety is crisis-resistant, and
                // elder years barely move during a crisis; the levers a camp
                // can actually pull are strength (war reputation while being
                // starved out), coordination (many people left), or autonomy
                // (small camp).
                if mean_piety >= 60.0 {
                    GovernancePressure::Ritual
                } else if mean_rep >= 55.0 && mean_kcal < STARVATION_KCAL_THRESHOLD {
                    GovernancePressure::Strength
                } else if count >= 12 {
                    GovernancePressure::Coordination
                } else {
                    GovernancePressure::Autonomy
                }
                .form()
            } else {
                derive_initial_form(mean_piety, mean_age, mean_rep, count as usize)
            };
            if wanted_form != gov.form {
                let from = gov.form;
                gov.form = wanted_form;
                let cause = if reform {
                    // P0.3: a crisis-driven transition lifts legitimacy back to
                    // the unstable band — partial relief, never a free pass;
                    // the stressor keeps biting and crisis hours keep ticking.
                    gov.legitimacy = gov.legitimacy.max(REFORM_LEGITIMACY_FLOOR);
                    gov.reformed = true;
                    GovernanceChangeCause::LegitimacyCrisis
                } else {
                    GovernanceChangeCause::DemographicDrift
                };
                self.governance_history.push(GovernanceChange {
                    day: self.day,
                    hour: self.hour,
                    camp_id,
                    from,
                    to: gov.form,
                    cause,
                });
            }
            gov.holder = holder;
            gov.legitimacy = (gov.legitimacy + (target - gov.legitimacy) * LEGITIMACY_DRIFT)
                .clamp(0.0, LEGITIMACY_MAX);
            if stressed && gov.legitimacy < LEGITIMACY_CRISIS_THRESHOLD {
                gov.crisis_hours += 1;
            } else {
                gov.crisis_hours = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Simulation;

    /// Starve camp 0's humans with no leader at home and run the governance
    /// and collapse evaluators directly (one call per hour, in `step_hour`
    /// Stage 6 order). Stressors are pressure signals only since P0.1: the
    /// camp must fail *through* governance — sustained crisis hours with
    /// legitimacy exhausted — never from the starvation counter itself.
    #[test]
    fn camp_collapses_from_starvation() {
        let mut sim = Simulation::new(42);
        // Poorly governed scenario: no globally-best shaman or elder at home,
        // so starvation pressure is buffered by weak ties alone.
        sim.culture.shaman_id = None;
        sim.culture.elder_id = None;
        for i in 0..sim.humans.len() {
            if sim.humans.camp_id[i] == 0 {
                sim.humans.kcal[i] = 300.0;
            }
        }
        let mut collapsed = false;
        for _ in 0..(CRISIS_LIMIT_HOURS as usize + 240) {
            sim.evaluate_governance();
            sim.evaluate_collapse();
            if sim.camp_collapse[0].is_some() {
                collapsed = true;
                break;
            }
        }
        assert!(collapsed, "starved camp never collapsed through governance");
        assert_eq!(sim.camp_collapse[0], Some(CollapseCause::GovernanceFailure));
        assert!(sim
            .world_history
            .iter()
            .any(|e| e.camp_id == 0 && e.cause == CollapseCause::GovernanceFailure));
        // Humans stay alive: camp 0 members still exist (not removed).
        assert!(sim.humans.camp_id.iter().filter(|&&c| c == 0).count() > 0);
    }

    /// Governance v2: a fed camp drifts toward high legitimacy with no crisis;
    /// the same camp under sustained starvation drains legitimacy and ticks
    /// crisis hours. Deterministic — no rng involvement.
    #[test]
    fn governance_legitimacy_diverges_under_stress() {
        let mut sim = Simulation::new(42);
        // Camp 0: well-fed. Camp 1: starved.
        for i in 0..sim.humans.len() {
            match sim.humans.camp_id[i] {
                0 => sim.humans.kcal[i] = 1800.0,
                1 => sim.humans.kcal[i] = 300.0,
                _ => {}
            }
        }
        for _ in 0..240 {
            // Stressor signals: camp 1's kcal is below the starvation threshold.
            sim.evaluate_governance();
        }
        let well = sim.camp_governance[0];
        let stressed = sim.camp_governance[1];
        assert!(
            well.legitimacy > stressed.legitimacy,
            "well-fed camp should out-legitimize the starving one"
        );
        assert!(
            well.crisis_hours == 0,
            "well-fed camp must not tick crisis hours"
        );
        assert!(
            stressed.crisis_hours > 0,
            "starving camp must accumulate crisis hours"
        );
    }

    /// P0.3 acceptance: a camp whose legitimacy sinks in sustained crisis
    /// reconsiders its governance form — a starving camp with a warlike
    /// reputation turns to a War Chief — and the switch is recorded as a
    /// governance-change event caused by the legitimacy crisis.
    #[test]
    fn sustained_crisis_triggers_governance_reform() {
        let mut sim = Simulation::new(7);
        sim.culture.shaman_id = None;
        sim.culture.elder_id = None;
        // Starve camp 0 and skew its demographics so the demographic form
        // (Elder Council: elder years dominate, low piety, low reputation)
        // differs from what a starvation crisis demands (War Chief: warlike
        // reputation with empty stores) — the reform switch is observable.
        for i in 0..sim.humans.len() {
            if sim.humans.camp_id[i] == 0 {
                sim.humans.kcal[i] = 300.0;
                sim.humans.piety[i] = 10;
                sim.humans.reputation[i] = 70;
                sim.humans.age_years[i] = 30;
            }
        }
        for _ in 0..(REFORM_AFTER_HOURS as usize + 120) {
            sim.evaluate_governance();
            sim.evaluate_collapse();
        }
        let gov = sim.camp_governance[0];
        assert_eq!(
            gov.form,
            GovernanceForm::WarChief,
            "sustained starvation with a warlike reputation must reform toward a War Chief"
        );
        assert!(
            gov.reformed,
            "the crisis-driven form must be held while the camp stays stressed"
        );
        assert!(
            sim.governance_history
                .iter()
                .any(|e| e.camp_id == 0 && e.cause == GovernanceChangeCause::LegitimacyCrisis),
            "form switch must be recorded as a governance-change event"
        );
    }

    /// Initial form derivation is deterministic and covers all five forms.
    #[test]
    fn derive_initial_form_is_deterministic() {
        assert_eq!(
            derive_initial_form(70.0, 20.0, 30.0, 10),
            GovernanceForm::ShamanTheocracy
        );
        assert_eq!(
            derive_initial_form(40.0, 30.0, 30.0, 10),
            GovernanceForm::ElderCouncil
        );
        assert_eq!(
            derive_initial_form(40.0, 20.0, 60.0, 10),
            GovernanceForm::WarChief
        );
        assert_eq!(
            derive_initial_form(40.0, 20.0, 30.0, 12),
            GovernanceForm::CampConfederation
        );
        assert_eq!(
            derive_initial_form(40.0, 20.0, 30.0, 5),
            GovernanceForm::HouseholdAutonomy
        );
        assert_eq!(
            derive_initial_form(70.0, 20.0, 30.0, 10),
            derive_initial_form(70.0, 20.0, 30.0, 10)
        );
    }
}
