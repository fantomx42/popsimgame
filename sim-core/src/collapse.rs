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

#[cfg(test)]
use crate::grid::RUIN_DECAY_HOURS;
use crate::grid::{StructureKind, WorldGrid, COLS, ROWS};
use crate::sim::{Disease, DiseaseKind, FoundingCamp, Simulation};
use crate::LegacyKind;
#[cfg(test)]
use crate::{
    RecipeKind, WhisperKind, KNOWLEDGE_FADE_HOURS, LEGACY_FADE_HOURS, WHISPERS_PER_DAY,
    WHISPER_MAGNITUDE,
};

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

            // P0.2/P0.4: governance failure → collapse. Any sustained crisis —
            // food stress, raids, fevers or crowding — with legitimacy
            // exhausted past the limit ends the camp.
            let stress = self.camp_stress[camp_id];
            let under_pressure = stressed || stress.raiding || stress.sick > 0 || stress.crowded;
            let gov = &self.camp_governance[camp_id];
            let governance_failed = under_pressure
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
        // Cultural legacy (card 3): taboos and traditions outlive the camp.
        // Computed while the camp's structures still stand — the dominant
        // craft becomes the tradition the fallen camp seeds.
        let camp_label = self.camps[camp_id].faction.name.to_string();
        let mut kind_counts: Vec<(StructureKind, usize)> = Vec::new();
        for st in &self.grid.structures {
            if st.camp_id != camp_id {
                continue;
            }
            match kind_counts.iter_mut().find(|(kind, _)| *kind == st.kind) {
                Some(entry) => entry.1 += 1,
                None => kind_counts.push((st.kind, 1)),
            }
        }
        kind_counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.label().cmp(b.0.label())));
        let taboo = match cause {
            CollapseCause::Starvation => "Taboo of the Empty Granary — the fallen starved beside standing cisterns; share every harvest",
            CollapseCause::ResourceDepletion => "Taboo of the Stripped Ground — the fallen burned the last grove; leave one grove standing",
            CollapseCause::GovernanceFailure => "Taboo of the Hollow Council — the fallen spoke and no answer came; every voice must be heard",
        };
        self.culture
            .record_legacy(LegacyKind::Taboo, camp_id, self.day, self.hour, taboo);
        if let Some((kind, _)) = kind_counts.first() {
            let tradition = format!(
                "Tradition of the {} — the {} craft endures in the children's hands",
                camp_label,
                kind.label()
            );
            self.culture.record_legacy(
                LegacyKind::Tradition,
                camp_id,
                self.day,
                self.hour,
                &tradition,
            );
        }
        // Physical remnant: convert the camp's structures into decaying ruins.
        self.grid.place_ruins_for_camp(camp_id, self.day, self.hour);
        // Folklore: record a story about the fall.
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
/// Mean diplomacy with living camps below this means neighbours turn to raids.
pub const RAID_DYN_THRESHOLD: f32 = 40.0;
/// Legitimacy bled per hour while a camp is raided and ungarrisoned. Must
/// out-pull the legitimacy drift toward baseline, or the bleed stalls at an
/// equilibrium above the crisis threshold instead of exhausting the camp.
pub const RAID_BLEED: f32 = 1.2;
/// Legitimacy bled per hour while raided but deterred (War Chief or
/// Confederation hold the raids at the border).
pub const RAID_DETERRED_BLEED: f32 = 0.10;
/// Hourly chance a food-stressed camp seeds a fever case.
pub const OUTBREAK_CHANCE: f32 = 1.0 / 24.0;
/// Hours a fever case lasts before the patient recovers.
pub const FEVER_HOURS: u32 = 72;
/// Legitimacy bled per hour, scaled by the sick fraction (sick / count).
pub const DISEASE_BLEED: f32 = 1.5;
/// Ritual buffer: Shaman Theocracy shrinks the disease drain to this fraction.
pub const DISEASE_RITUAL_BUFFER: f32 = 0.25;
/// Living count above which a camp is crowded and households migrate out.
pub const CROWDING_CAPACITY: usize = 24;
/// Legitimacy bled per hour while a camp is over crowding capacity.
pub const CROWDING_BLEED: f32 = 0.35;
/// Planning buffer: Elder Council shrinks the crowding drain to this fraction.
pub const CROWDING_PLANNING_BUFFER: f32 = 0.25;
/// Households moved per overcrowded camp per hour.
pub const MIGRATION_BATCH: usize = 3;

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

/// Schmitt-trigger hysteresis for governance forms (P0.3 follow-up).
///
/// `derive_initial_form` is a hard-threshold cascade; re-evaluating it every
/// hour makes a camp flip forms whenever its demographics hover on a
/// threshold — seed 42 churned 438 form changes in 200 years, three quarters
/// of them after year 50. A camp changing governance twice a year is not a
/// story. With a band, a camp keeps its form unless another pressure's
/// driving statistic moves a clear margin past the threshold: adopting a
/// form requires exceeding the threshold by the band, while leaving the
/// current form requires its own statistic to fall below the threshold minus
/// the band. Once a form is adopted, its (lower) stay-threshold holds it
/// until the drift is unambiguous.
const FORM_HYSTERESIS: f32 = 5.0;
const AGE_HYSTERESIS: f32 = 3.0;
const POP_HYSTERESIS: usize = 2;

fn derive_form_hysteretic(
    current: GovernanceForm,
    mean_piety: f32,
    mean_age: f32,
    mean_rep: f32,
    population: usize,
) -> GovernanceForm {
    let ritual = GovernancePressure::Ritual.form();
    let continuity = GovernancePressure::Continuity.form();
    let strength = GovernancePressure::Strength.form();
    let coordination = GovernancePressure::Coordination.form();

    let piety_threshold = if current == ritual {
        60.0 - FORM_HYSTERESIS
    } else {
        60.0 + FORM_HYSTERESIS
    };
    let age_threshold = if current == continuity {
        25.0 - AGE_HYSTERESIS
    } else {
        25.0 + AGE_HYSTERESIS
    };
    let rep_threshold = if current == strength {
        55.0 - FORM_HYSTERESIS
    } else {
        55.0 + FORM_HYSTERESIS
    };
    let pop_threshold = if current == coordination {
        12usize.saturating_sub(POP_HYSTERESIS)
    } else {
        12 + POP_HYSTERESIS
    };

    if mean_piety >= piety_threshold {
        GovernancePressure::Ritual.form()
    } else if mean_age >= age_threshold {
        GovernancePressure::Continuity.form()
    } else if mean_rep >= rep_threshold {
        GovernancePressure::Strength.form()
    } else if population >= pop_threshold {
        GovernancePressure::Coordination.form()
    } else {
        GovernancePressure::Autonomy.form()
    }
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

/// Per-camp stressor state, recomputed hourly by `evaluate_stressors` (P0.4)
/// and read by `evaluate_governance`. Each stressor is a pressure signal:
/// it drains legitimacy and ticks crisis hours, buffered by the governance
/// form that answers it — war by War Chief / Confederation, disease by
/// Shaman Theocracy, crowding by Elder Council.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CampStress {
    /// Camp is being raided (mean diplomacy with living camps too low).
    pub raiding: bool,
    /// Living members currently sick with a fever.
    pub sick: u32,
    /// Living count above crowding capacity this hour.
    pub crowded: bool,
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
            let stress = self.camp_stress[camp_id];
            // Food stress is not the only pressure: raids, fevers and
            // crowding all count as crises a governance must answer (P0.4).
            let under_pressure = stressed || stress.raiding || stress.sick > 0 || stress.crowded;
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
            // Raids burn stores and trade: a raided camp loses food headroom.
            if stress.raiding {
                target -= 15.0;
            }
            let target = target.clamp(0.0, LEGITIMACY_MAX);

            let gov = &mut self.camp_governance[camp_id];
            if !stressed {
                // A camp under no pressure no longer holds its crisis form.
                gov.reformed = false;
            }
            let reform = under_pressure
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
                // Calm drift uses the hysteretic rule so a camp whose
                // demographics hover on a threshold keeps its form instead of
                // flip-flopping every hour.
                derive_form_hysteretic(gov.form, mean_piety, mean_age, mean_rep, count as usize)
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
            if under_pressure && gov.legitimacy < LEGITIMACY_CRISIS_THRESHOLD {
                gov.crisis_hours += 1;
            } else {
                gov.crisis_hours = 0;
            }

            // P0.4: each active stressor bleeds legitimacy, buffered by the
            // governance form that answers it — the same stressor sinks an
            // ungoverned camp and leaves a well-governed one standing.
            let mut drain = 0.0_f32;
            if stress.raiding {
                drain += if matches!(
                    gov.form,
                    GovernanceForm::WarChief | GovernanceForm::CampConfederation
                ) {
                    RAID_DETERRED_BLEED
                } else {
                    RAID_BLEED
                };
            }
            if stress.sick > 0 && count > 0 {
                let base = DISEASE_BLEED * (stress.sick as f32 / count as f32);
                drain += if gov.form == GovernanceForm::ShamanTheocracy {
                    base * DISEASE_RITUAL_BUFFER
                } else {
                    base
                };
            }
            if stress.crowded {
                drain += if gov.form == GovernanceForm::ElderCouncil {
                    CROWDING_BLEED * CROWDING_PLANNING_BUFFER
                } else {
                    CROWDING_BLEED
                };
            }
            if drain > 0.0 {
                gov.legitimacy = (gov.legitimacy - drain).max(0.0);
            }
        }
    }

    /// Recompute per-camp stressors (P0.4): raids from diplomatic collapse,
    /// fever outbreaks in food-stressed camps, and crowding migration. Called
    /// at Stage 6 of `step_hour` before `evaluate_governance`, which drains
    /// legitimacy for each active stressor — buffered by the governance form
    /// that answers it, so the same stressor bites differently governed camps
    /// at different rates.
    pub fn evaluate_stressors(&mut self) {
        let camp_count = self.camps.len();

        // Fever cases run their course and recover. Corpses are skipped —
        // the dead do not convalesce.
        for i in 0..self.humans.len() {
            if !self.humans.alive[i] {
                continue;
            }
            if let Some(d) = &mut self.humans.disease[i] {
                d.remaining_hours = d.remaining_hours.saturating_sub(1);
                if d.remaining_hours == 0 {
                    self.humans.disease[i] = None;
                }
            }
        }

        let mut counts = vec![0usize; camp_count];
        for i in 0..self.humans.len() {
            if self.humans.alive[i] {
                counts[self.humans.camp_id[i]] += 1;
            }
        }
        // Humans who migrated into each camp during this hour — the doorstep
        // kin recognition excludes same-hour movers: household-mates are not
        // *long-lost* relatives.
        let mut moved_this_hour = vec![0usize; camp_count];

        for camp_id in 0..camp_count {
            if self.camp_collapse[camp_id].is_some() {
                continue;
            }
            let mut members: Vec<usize> = Vec::new();
            let mut kcal_sum = 0.0_f32;
            for i in 0..self.humans.len() {
                if self.humans.camp_id[i] == camp_id && self.humans.alive[i] {
                    members.push(i);
                    kcal_sum += self.humans.kcal[i];
                }
            }
            let count = members.len();
            let mean_kcal = if count == 0 {
                0.0
            } else {
                kcal_sum / count as f32
            };
            let food_stressed = mean_kcal < STARVATION_KCAL_THRESHOLD
                || self.starvation_hours[camp_id] > 0
                || self.depletion_hours[camp_id] > 0;

            // Fever outbreak: food-stressed camps seed illness at a steady
            // hourly chance; cases last FEVER_HOURS before recovery.
            if food_stressed && count > 0 && self.rng.f32() < OUTBREAK_CHANCE {
                let pick = members[self.rng.range_usize(0, count)];
                self.humans.disease[pick] = Some(Disease {
                    kind: DiseaseKind::Fever,
                    onset_day: self.day,
                    remaining_hours: FEVER_HOURS,
                });
            }
            let sick = members
                .iter()
                .filter(|&&i| self.humans.disease[i].is_some())
                .count() as u32;

            // Raiding: diplomatic collapse means neighbours turn to raids.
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
            let raiding = mean_diplomacy < RAID_DYN_THRESHOLD;

            // Crowding: past capacity, households migrate out to the least
            // crowded living camp (MIGRATION_BATCH per hour).
            let crowded = counts[camp_id] > CROWDING_CAPACITY;
            if crowded {
                let mut moved = 0;
                for &m in &members {
                    if moved >= MIGRATION_BATCH {
                        break;
                    }
                    let target = (0..camp_count)
                        .filter(|&o| o != camp_id && self.camp_collapse[o].is_none())
                        .filter(|&o| counts[o] < CROWDING_CAPACITY)
                        .min_by_key(|&o| counts[o]);
                    let Some(target) = target else { break };
                    // Place the household on a passable cell near the target.
                    let mut placed = false;
                    for _ in 0..8 {
                        let pr = self.camps[target].r + self.rng.range_i32(-6, 7);
                        let pc = self.camps[target].c + self.rng.range_i32(-6, 7);
                        if self.grid.is_passable(pr, pc) {
                            self.humans.camp_id[m] = target;
                            self.humans.r[m] = pr;
                            self.humans.c[m] = pc;
                            placed = true;
                            break;
                        }
                    }
                    if placed {
                        counts[camp_id] -= 1;
                        counts[target] += 1;
                        moved += 1;
                        moved_this_hour[target] += 1;
                        // Doorstep recognition: camps sit far apart and never
                        // intermingle in passing, so migration is the world's
                        // only cross-camp contact — a migrant arriving among
                        // long-lost relatives is recognised the moment they
                        // arrive (same-hour movers are household-mates, not
                        // long-lost).
                        self.recognise_arriving_kin(m, target, camp_id, &moved_this_hour);
                    }
                }
            }

            self.camp_stress[camp_id] = CampStress {
                raiding,
                sick,
                crowded,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Simulation;

    /// Forces a camp to organized religion: pious members, a standing stone
    /// and critical mass — so its seer can hear the god's whispers (the god
    /// is unseen until believed, goals.md "Player role").
    fn organize_camp(sim: &mut Simulation, camp: usize) {
        for i in 0..sim.humans.len() {
            if sim.humans.alive[i] && sim.humans.camp_id[i] == camp {
                sim.humans.piety[i] = 90;
            }
        }
        let c = &sim.camps[camp];
        let mut placed = false;
        for (dr, dc) in [(7, 7), (8, 6), (6, 8), (9, 9), (7, 9), (9, 7), (10, 10)] {
            if sim
                .grid
                .place_structure(
                    crate::grid::StructureKind::StandingStone,
                    c.r + dr,
                    c.c + dc,
                    camp,
                    "seer",
                )
                .is_some()
            {
                placed = true;
                break;
            }
        }
        assert!(placed, "could not place a standing stone");
        sim.evaluate_faith();
        for i in 0..sim.humans.len() {
            if sim.humans.alive[i] && sim.humans.camp_id[i] == camp {
                sim.humans.piety[i] = 90;
            }
        }
        sim.evaluate_faith();
        assert!(sim.is_organized(camp), "camp {camp} should be organized");
    }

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

    /// Hysteresis regression pin: a camp whose demographics hover on a
    /// threshold keeps its form instead of flip-flopping every hour. The old
    /// hard-threshold cascade churned 438 form changes in a 200y run, 75% of
    /// them after year 50 — governance drift that no observer could follow.
    #[test]
    fn hysteresis_stops_threshold_flip_flopping() {
        // A shamanic camp whose piety drifts down to 58 (inside the stay band,
        // ≥ 55) keeps its form instead of flipping to ElderCouncil.
        assert_eq!(
            derive_form_hysteretic(GovernanceForm::ShamanTheocracy, 58.0, 30.0, 40.0, 20),
            GovernanceForm::ShamanTheocracy,
            "a camp keeps its form while its driver stays inside the band"
        );
        // An elder-council camp with piety 62 (below the adopt band of 65) is
        // not dragged into shamanic rule by a borderline driver.
        assert_eq!(
            derive_form_hysteretic(GovernanceForm::ElderCouncil, 62.0, 30.0, 40.0, 20),
            GovernanceForm::ElderCouncil,
            "adopting a new form needs a clear margin past the threshold"
        );
        // The same demographics at 66 clear the adopt band: the form does
        // change when the drift is unambiguous.
        assert_eq!(
            derive_form_hysteretic(GovernanceForm::ElderCouncil, 66.0, 30.0, 40.0, 20),
            GovernanceForm::ShamanTheocracy,
            "unambiguous drift still changes the form"
        );
    }

    /// P0.4 acceptance: raids from diplomatic collapse. A War Chief camp
    /// deters the raids and survives; an ungoverned camp of the same seed
    /// fails through governance.
    #[test]
    fn raids_sink_ungoverned_but_war_chief_deters() {
        let mut sim = Simulation::new(42);
        sim.culture.shaman_id = None;
        sim.culture.elder_id = None;
        // Collapse relations between the two test camps and every living
        // camp below the raid threshold.
        for o in 0..sim.camps.len() {
            for &p in &[0usize, 1usize] {
                if o != p {
                    sim.culture.adjust_camp_relation(p, o, -100.0);
                    sim.culture.adjust_camp_relation(o, p, -100.0);
                }
            }
        }
        // Shape each camp's demographics so the founding form matches the
        // form under test (demographic drift re-derives form every hour):
        // warlike reputation, young and un-pious → War Chief for camp 0;
        // same but unwarlike → Household Autonomy for camp 1.
        for i in 0..sim.humans.len() {
            match sim.humans.camp_id[i] {
                0 => {
                    sim.humans.piety[i] = 40;
                    sim.humans.age_years[i] = 20;
                    sim.humans.reputation[i] = 70;
                }
                1 => {
                    sim.humans.piety[i] = 40;
                    sim.humans.age_years[i] = 20;
                    sim.humans.reputation[i] = 40;
                }
                _ => {}
            }
        }
        for _ in 0..500 {
            sim.evaluate_stressors();
            sim.evaluate_governance();
            sim.evaluate_collapse();
        }
        assert!(sim.camp_stress[0].raiding, "diplomatic collapse must raid");
        assert!(
            sim.camp_collapse[0].is_none(),
            "a War Chief camp must deter raids and survive the stressor"
        );
        assert!(
            sim.camp_collapse[1].is_some(),
            "an ungoverned camp must fail through governance"
        );
    }

    /// P0.4 acceptance: fever outbreaks in food-stressed camps drain
    /// legitimacy; Shaman Theocracy ritual buffering keeps a ritually governed
    /// camp far healthier than the same stressor elsewhere.
    #[test]
    fn fever_outbreaks_drain_unless_shaman_theocracy() {
        let mut sim = Simulation::new(7);
        sim.culture.shaman_id = None;
        sim.culture.elder_id = None;
        for i in 0..sim.humans.len() {
            if sim.humans.camp_id[i] == 0 || sim.humans.camp_id[i] == 1 {
                sim.humans.kcal[i] = 300.0;
            }
        }
        // Demographics matching the forms under test: pious camp → Shaman
        // Theocracy (ritual buffers disease); un-pious young camp →
        // Household Autonomy (no buffer).
        for i in 0..sim.humans.len() {
            match sim.humans.camp_id[i] {
                0 => sim.humans.piety[i] = 70,
                1 => {
                    sim.humans.piety[i] = 40;
                    sim.humans.age_years[i] = 20;
                    sim.humans.reputation[i] = 40;
                }
                _ => {}
            }
        }
        let mut saw_sick = false;
        for _ in 0..120 {
            sim.evaluate_stressors();
            sim.evaluate_governance();
            sim.evaluate_collapse();
            saw_sick |= sim.camp_stress[0].sick > 0 || sim.camp_stress[1].sick > 0;
        }
        assert!(saw_sick, "starved camps must produce fever outbreaks");
        assert!(
            sim.camp_governance[0].legitimacy > sim.camp_governance[1].legitimacy,
            "ritual governance must buffer the disease drain"
        );
    }

    /// P0.4 acceptance: crowding pushes households out. A camp packed past
    /// capacity migrates MIGRATION_BATCH households per hour to the least
    /// crowded living camp.
    #[test]
    fn crowding_migrates_households_out() {
        let mut sim = Simulation::new(42);
        // Pack camp 0 two households past crowding capacity.
        let mut packed = 0;
        let packed_to = CROWDING_CAPACITY + 2;
        for i in 0..sim.humans.len() {
            if packed >= packed_to {
                break;
            }
            let in_camp0 = (0..sim.humans.len())
                .filter(|&j| sim.humans.alive[j] && sim.humans.camp_id[j] == 0)
                .count();
            if sim.humans.camp_id[i] != 0 && sim.humans.alive[i] && in_camp0 < packed_to {
                sim.humans.camp_id[i] = 0;
                packed += 1;
            }
        }
        let count_in = |sim: &Simulation, camp: usize| -> usize {
            (0..sim.humans.len())
                .filter(|&i| sim.humans.alive[i] && sim.humans.camp_id[i] == camp)
                .count()
        };
        let before = count_in(&sim, 0);
        sim.evaluate_stressors();
        let after = count_in(&sim, 0);
        assert!(
            after == before - MIGRATION_BATCH,
            "an overcrowded camp must shed exactly MIGRATION_BATCH households"
        );
        assert!(
            sim.camp_stress[0].crowded,
            "still-over-capacity camp keeps the crowding pressure"
        );
        let recipients: Vec<usize> = (1..sim.camps.len())
            .filter(|&c| count_in(&sim, c) > 0)
            .collect();
        assert!(
            !recipients.is_empty(),
            "migrated households must land in a living camp"
        );
    }

    /// Card 2: the ruin lifecycle follows collapse — a collapsed camp's
    /// structures become ruins (cells freed, ruins indexed), and the ruins
    /// fade away once RUIN_DECAY_HOURS have passed.
    #[test]
    fn ruins_follow_collapse_and_fade_away() {
        let mut sim = Simulation::new(42);
        sim.culture.shaman_id = None;
        sim.culture.elder_id = None;
        for i in 0..sim.humans.len() {
            if sim.humans.camp_id[i] == 1 {
                sim.humans.piety[i] = 40;
                sim.humans.age_years[i] = 20;
                sim.humans.reputation[i] = 40;
            }
        }
        for o in 0..sim.camps.len() {
            if o != 1 {
                sim.culture.adjust_camp_relation(1, o, -100.0);
            }
        }
        for _ in 0..500 {
            sim.evaluate_stressors();
            sim.evaluate_governance();
            sim.evaluate_collapse();
        }
        assert!(sim.camp_collapse[1].is_some(), "camp 1 must collapse");
        assert!(
            !sim.grid.ruins.is_empty(),
            "a collapsed camp must leave ruins"
        );
        assert!(
            !sim.grid.structures.iter().any(|s| s.camp_id == 1),
            "collapsed camp structures must be freed"
        );
        // Card 3: the fall leaves cultural legacy behind, and it persists
        // beyond the physical decay window (knowledge fade is card 4).
        let legacy_before = sim.culture.legacy.len();
        assert!(legacy_before >= 2, "collapse must leave legacy entries");
        assert!(
            sim.culture.legacy.iter().all(|e| e.camp_id == 1),
            "legacy entries must carry their camp's provenance"
        );
        assert!(
            sim.culture
                .legacy
                .iter()
                .any(|e| e.kind == LegacyKind::Taboo),
            "collapse must leave a taboo"
        );
        assert!(
            sim.culture
                .legacy
                .iter()
                .any(|e| e.kind == LegacyKind::Tradition),
            "collapse must leave the camp's tradition"
        );
        for _ in 0..RUIN_DECAY_HOURS {
            sim.grid.decay_ruins();
        }
        assert!(
            sim.grid.ruins.is_empty(),
            "ruins must fade away after the decay window"
        );
        assert_eq!(
            sim.culture.legacy.len(),
            legacy_before,
            "cultural legacy must persist past the ruin decay window"
        );
    }

    /// Card 5: whispers are bounded nudges — the daily budget caps spend,
    /// the magnitude caps the nudge, invalid targets are refused, and every
    /// spend lands in the audit log.
    #[test]
    fn whispers_are_bounded_nudges() {
        let mut sim = Simulation::new(11);
        // The god is unseen until believed: organize the camp so its seer
        // can hear the whispers.
        let camp0 = sim.humans.camp_id[0];
        organize_camp(&mut sim, camp0);
        // Find a bonded pair for the kinship whisper.
        let pair: Option<(u32, u32)> = (0..sim.humans.len()).find_map(|i| {
            sim.humans.bonds[i]
                .keys()
                .next()
                .map(|peer_id| (sim.humans.ids[i], *peer_id))
        });
        let (a, b) = pair.expect("founding humans start bonded");
        let ia = sim.humans.index_of(a).unwrap();
        let ib = sim.humans.index_of(b).unwrap();
        let camp = sim.humans.camp_id[ia];
        let leg0 = sim.camp_governance[camp].legitimacy;
        let rep0 = sim.humans.reputation[ia];
        let trust0 = sim.humans.bonds[ia][&sim.humans.ids[ib]].trust;

        assert!(sim.apply_whisper(WhisperKind::SteadyCounsel, a, a));
        assert!(sim.apply_whisper(WhisperKind::EncourageKinship, a, b));
        assert!(sim.apply_whisper(WhisperKind::QuietHonor, a, a));
        assert!(
            !sim.apply_whisper(WhisperKind::QuietHonor, a, a),
            "daily budget must cap spend"
        );
        assert!(
            !sim.apply_whisper(WhisperKind::QuietHonor, 99_999, 99_999),
            "invalid targets must be refused"
        );

        assert!(
            (sim.camp_governance[camp].legitimacy - leg0 - WHISPER_MAGNITUDE).abs() < 1e-4,
            "counsel nudges legitimacy by exactly the cap"
        );
        assert_eq!(
            sim.humans.reputation[ia],
            (rep0 + WHISPER_MAGNITUDE as u8).min(100),
            "honor nudges reputation by the cap"
        );
        let bond = &sim.humans.bonds[ia][&sim.humans.ids[ib]];
        assert!(
            (bond.trust - trust0 - WHISPER_MAGNITUDE).abs() < 1e-4,
            "kinship nudges trust by the cap"
        );
        assert_eq!(sim.whisper_log.len(), 3, "every spend is logged");

        // The budget refills at the next in-world day.
        for _ in 0..24 {
            sim.step_hour();
        }
        assert_eq!(sim.whisper_budget, WHISPERS_PER_DAY);
    }

    /// Card 4: memory fades — a legacy entry reaches the forgotten list
    /// after LEGACY_FADE_HOURS, and an unpracticed recipe loses its mask
    /// bit until it is re-learned.
    #[test]
    fn memory_fades_and_recovers() {
        let mut sim = Simulation::new(7);
        sim.culture
            .record_legacy(LegacyKind::Taboo, 0, sim.day, sim.hour, "test taboo");
        sim.culture.decay_legacy(LEGACY_FADE_HOURS);
        assert!(sim.culture.legacy.is_empty());
        assert_eq!(sim.culture.forgotten_legacy.len(), 1);
        assert_eq!(sim.culture.forgotten_legacy[0].integrity, 0.0);

        sim.discovery.unlock_recipe(RecipeKind::ReedCloak);
        assert!(sim.discovery.has_recipe(RecipeKind::ReedCloak));
        sim.discovery.decay_knowledge(KNOWLEDGE_FADE_HOURS);
        assert!(
            !sim.discovery.has_recipe(RecipeKind::ReedCloak),
            "an unpracticed recipe must be forgotten"
        );
        assert!(sim
            .discovery
            .forgotten_recipes
            .contains(&RecipeKind::ReedCloak));
        sim.discovery.unlock_recipe(RecipeKind::ReedCloak);
        assert!(
            sim.discovery.has_recipe(RecipeKind::ReedCloak),
            "a re-learned recipe must return"
        );
        assert_eq!(sim.discovery.knowledge[RecipeKind::ReedCloak as usize], 1.0);
    }

    /// P0.6 dual acceptance: same stressor seed, divergent governance.
    /// Camps 0 and 1 receive the identical raid stressor and differ only in
    /// governance form (shaped through the reputation knob). The war-chief
    /// camp survives while the autonomous camp collapses; the counterfactual
    /// run — camp 0 autonomous too — collapses camp 0 as well, attributing
    /// the divergence to governance rather than the stressor.
    #[test]
    fn dual_run_governance_divergence_attribution() {
        let run = |rep0: u8| -> (bool, bool) {
            let mut sim = Simulation::new(42);
            sim.culture.shaman_id = None;
            sim.culture.elder_id = None;
            for i in 0..sim.humans.len() {
                if sim.humans.camp_id[i] == 0 || sim.humans.camp_id[i] == 1 {
                    sim.humans.piety[i] = 40;
                    sim.humans.age_years[i] = 20;
                    sim.humans.reputation[i] = if sim.humans.camp_id[i] == 0 { rep0 } else { 40 };
                }
            }
            // Identical raid stressor on both test camps and every neighbour.
            for o in 0..sim.camps.len() {
                for &p in &[0usize, 1usize] {
                    if o != p {
                        sim.culture.adjust_camp_relation(p, o, -100.0);
                        sim.culture.adjust_camp_relation(o, p, -100.0);
                    }
                }
            }
            for _ in 0..500 {
                sim.evaluate_stressors();
                sim.evaluate_governance();
                sim.evaluate_collapse();
            }
            (
                sim.camp_collapse[0].is_some(),
                sim.camp_collapse[1].is_some(),
            )
        };
        let (c0_war_chief, c1_autonomy) = run(70);
        assert!(
            !c0_war_chief && c1_autonomy,
            "well-governed camp must survive the raids, poorly governed must collapse"
        );
        let (c0_autonomy, _) = run(40);
        assert!(
            c0_autonomy,
            "counterfactual: same stressor on an autonomous camp must collapse it —
             the divergence is attributable to governance"
        );
    }
}
