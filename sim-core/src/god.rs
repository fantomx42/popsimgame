//! The god player: organized faith, seers, and the Noah pattern.
//!
//! The player *is* the god — but a god of influence, not of power. The god
//! has no direct agency over the world; every ability is a whisper or a
//! warning (design: goals.md "Player role"). Two rules shape what the god
//! can do:
//!
//! 1. **Unseen until believed.** The god is perceivable only through the
//!    *seer* — the religious head — of a camp that has reached organized
//!    religion: hardship-born piety (camp mean >= [`FAITH_PIETY_THRESHOLD`]),
//!    a standing stone, and a critical mass of faithful
//!    ([`FAITH_MIN_MEMBERS`]). Before a camp is organized, the god is silent
//!    everywhere: whispers and prophetic warnings are refused.
//! 2. **Warnings, not wonders.** Floods are the world's periodic disaster —
//!    never the god's tool of control. The god's only power over them is
//!    *forewarning*: a prophetic warning tells the seer, the seer warns the
//!    camp, and the camp that prepares is spared. The god cannot prevent the
//!    flood; it can only prepare the faithful.

use crate::grid::{StructureKind, WorldGrid, COLS, ROWS};
use crate::sim::Simulation;

/// Mean piety (0..=100) a camp must reach to be considered organized.
pub const FAITH_PIETY_THRESHOLD: u8 = 70;
/// Minimum living members for a critical mass of faithful.
pub const FAITH_MIN_MEMBERS: usize = 6;
/// How often floods strike (in-world days).
pub const FLOOD_INTERVAL_DAYS: u32 = 120;
/// First flood of a run: early enough that a 1-year verification sees one.
pub const FLOOD_FIRST_DAY: u32 = 120;
/// How long a flood rages (in-world days).
pub const FLOOD_DURATION_DAYS: u32 = 2;
/// Hours a prophetic warning keeps a camp sheltered and rationed.
pub const FLOOD_WARNING_HOURS: u32 = 72;
/// Piety a camp gains per day of hardship (flooded-unwarned, hungry, sick).
pub const HARDSHIP_PIETY_PER_DAY: u8 = 3;
/// Piety lost per day of plenty (calm, fed, healthy camp).
pub const PLENTY_PIETY_LOSS_PER_DAY: u8 = 1;
/// Camp sentiment at which the faithful raise the covenant sign themselves:
/// once hardship-born devotion reaches STONE_SENTIMENT, the most pious member
/// raises the camp's standing stone. The sign precedes the covenant —
/// organized faith needs a stone — so belief becomes visible before the god's
/// audible channel (the seer) opens.
pub const STONE_SENTIMENT: u32 = 60;
/// Hysteresis floor: an organized camp stays organized while mean piety holds
/// at or above this, and only breaks below it. Daily plenty-erosion would
/// otherwise flicker the seer on and off around the organize threshold.
pub const FAITH_UNORGANIZED_PIETY: u32 = 60;
/// Camps under this share of hungry members count as hungry.
pub const HUNGRY_SHARE: f32 = 0.25;
/// Camps under this share of sick members count as sick.
pub const SICK_SHARE: f32 = 0.25;
/// Kcal below which a member counts as hungry for piety purposes.
pub const HUNGRY_KCAL: f32 = 1200.0;

/// A prophetic warning the god sent through a camp's seer (Noah pattern).
#[derive(Clone, Debug)]
pub struct CampProphecy {
    /// Day the warning landed.
    pub day: u32,
    /// Hour the warning landed.
    pub hour: u32,
    /// The warned camp.
    pub camp: usize,
    /// The seer who heard the god and carried the warning.
    pub seer_id: u32,
    /// The flood day foretold at the time of the warning.
    pub flood_day: u32,
}

/// Every flood the world has seen, warned or not.
#[derive(Clone, Debug)]
pub struct FloodEvent {
    /// Day the flood struck.
    pub day: u32,
    /// Hour the flood struck.
    pub hour: u32,
    /// The flood-prone camp the flood struck hardest: the one with the
    /// lowest ground. The flood itself is a world event — every camp drowns
    /// unless its seer carried a warning.
    pub camp: usize,
    /// Whether the god's prophetic warning was in force when the flood struck
    /// (the Noah pattern): at least one camp's seer had foretold it, so the
    /// faithful sheltered while the faithless waded.
    pub warned: bool,
    /// Day the flood ended (0 while still raging).
    pub ended_day: u32,
}

impl Simulation {
    /// Whether a camp has reached organized religion (its seers can hear the
    /// god). Organized faith is lost again if the camp falls back from it —
    /// apostasy is as possible as conversion.
    pub fn is_organized(&self, camp: usize) -> bool {
        self.organized_faith.get(camp).copied().unwrap_or(false)
    }

    /// The camp's religious head: the most pious living member of an
    /// organized camp — the god's only audible channel there. `None` for
    /// unorganized camps: the god is silent everywhere before belief.
    pub fn seer_of(&self, camp: usize) -> Option<u32> {
        if !self.is_organized(camp) {
            return None;
        }
        let mut best: Option<(u8, u32)> = None;
        for i in 0..self.humans.len() {
            if !self.humans.alive[i] || self.humans.camp_id[i] != camp {
                continue;
            }
            let p = self.humans.piety[i];
            // `>=` keeps the latest equally-pious member: deterministic.
            if best.is_none_or(|(best_p, _)| p >= best_p) {
                best = Some((p, self.humans.ids[i]));
            }
        }
        best.map(|(_, id)| id)
    }

    /// Daily faith evaluation: hardship feeds piety, plenty erodes it, and a
    /// camp with a critical mass of faithful, a standing stone and enough
    /// hardship-born piety reaches organized religion — and gains a seer the
    /// god can speak through. Called once per in-world day.
    pub fn evaluate_faith(&mut self) {
        let camp_count = self.camp_governance.len();
        for camp in 0..camp_count {
            let members: Vec<usize> = (0..self.humans.len())
                .filter(|&i| self.humans.alive[i] && self.humans.camp_id[i] == camp)
                .collect();
            if members.is_empty() {
                continue;
            }
            let n = members.len() as f32;

            // Hardship: a struck-and-unwarned flood, hunger, or sickness.
            let flood_struck =
                self.flood_active && self.warned_hours.get(camp).is_none_or(|&h| h == 0);
            let hungry = members
                .iter()
                .filter(|&&i| self.humans.kcal[i] < HUNGRY_KCAL)
                .count() as f32
                / n;
            let sick = members
                .iter()
                .filter(|&&i| self.humans.disease[i].is_some())
                .count() as f32
                / n;
            let under_stress = flood_struck || hungry > HUNGRY_SHARE || sick > SICK_SHARE;

            for &i in &members {
                if under_stress {
                    self.humans.piety[i] = (self.humans.piety[i] + HARDSHIP_PIETY_PER_DAY).min(100);
                } else {
                    self.humans.piety[i] =
                        self.humans.piety[i].saturating_sub(PLENTY_PIETY_LOSS_PER_DAY);
                }
            }

            // Covenant sign: devotion culminates in a visible covenant — at
            // STONE_SENTIMENT the most pious member raises the camp's standing
            // stone. The god influences; the faithful build (goals.md "Player
            // role": warnings, not wonders).
            let piety_sum: u32 = members.iter().map(|&i| self.humans.piety[i] as u32).sum();
            let mean_piety = piety_sum / members.len() as u32;
            let mut stones = self
                .grid
                .structures
                .iter()
                .filter(|s| s.kind == StructureKind::StandingStone && s.camp_id == camp)
                .count();
            if stones == 0
                && mean_piety >= STONE_SENTIMENT
                && members.len() >= FAITH_MIN_MEMBERS
                && self.raise_covenant_stone(camp, &members)
            {
                stones = 1;
            }

            // Organized faith: critical mass + standing stone + hardship-born
            // piety, with hysteresis — a camp organizes at or above
            // FAITH_PIETY_THRESHOLD and stays organized until devotion fades
            // below FAITH_UNORGANIZED_PIETY, so the god's only audible channel
            // (the seer) does not flicker with daily piety churn.
            let covenant = stones >= 1 && members.len() >= FAITH_MIN_MEMBERS;
            self.organized_faith[camp] = if self.organized_faith[camp] {
                covenant && mean_piety >= FAITH_UNORGANIZED_PIETY
            } else {
                covenant && mean_piety >= FAITH_PIETY_THRESHOLD as u32
            };
        }

        // A flood rages for FLOOD_DURATION_DAYS, then it ends.
        if self.flood_active && self.day.saturating_sub(self.flood_start_day) >= FLOOD_DURATION_DAYS
        {
            self.flood_active = false;
            if let Some(last) = self.floods.last_mut() {
                last.ended_day = self.day;
            }
        }

        // Prophetic warnings age in hours: one in-world day consumes 24 of
        // the 72, so a warning grants exactly 3 days of grace before it
        // lapses (a camp must hear the prophecy again to stay warned).
        for w in &mut self.warned_hours {
            *w = w.saturating_sub(24);
        }
    }

    /// The faithful raise the covenant sign themselves: the most pious living
    /// member of the camp carries the stone (deterministic tie-break, matching
    /// `seer_of`: the latest equally-pious member). The stone is exempt from
    /// the per-camp structure cap (faith is not a building) and is placed on
    /// free ground outside the hut cluster. Returns whether a stone was
    /// placed — a camp with no free ground simply retries next evaluation.
    fn raise_covenant_stone(&mut self, camp: usize, members: &[usize]) -> bool {
        let mut carrier: Option<usize> = None;
        for &i in members {
            match carrier {
                Some(best) if self.humans.piety[best] > self.humans.piety[i] => {}
                _ => carrier = Some(i),
            }
        }
        let Some(idx) = carrier else {
            return false;
        };
        let name = self.humans.names[idx].clone();
        let (cr, cc) = (self.camps[camp].r, self.camps[camp].c);
        // Free ground outside the hut cluster: huts and neighbours crowd the
        // cells nearest the camp centre, so the ring reaches out to radius
        // 13 and covers every octant. First free spot wins; retries are
        // daily, so a fully blocked camp simply waits for a ruin to decay.
        for (dr, dc) in [
            (6, 6),
            (7, 7),
            (8, 8),
            (9, 9),
            (10, 10),
            (11, 11),
            (12, 12),
            (6, 9),
            (9, 6),
            (6, 10),
            (10, 6),
            (7, 10),
            (10, 7),
            (8, 12),
            (12, 8),
            (9, 13),
            (13, 9),
            (7, 11),
            (11, 7),
            (8, 11),
            (11, 8),
            (6, 12),
            (12, 6),
            (7, 13),
            (13, 7),
            (5, 10),
            (10, 5),
            (13, 10),
            (10, 13),
        ] {
            if self
                .grid
                .place_structure_uncapped(
                    StructureKind::StandingStone,
                    cr + dr,
                    cc + dc,
                    camp,
                    &name,
                )
                .is_some()
            {
                self.humans.remember_story(
                    idx,
                    "raised the Ancestral Standing Stone — the covenant made visible",
                );
                return true;
            }
        }
        false
    }

    /// Strikes the periodic flood on the flood-prone camp (lowest ground).
    /// The flood is the world's disaster, not the god's tool: the god cannot
    /// prevent it — only a prophetic warning can prepare a camp for it.
    pub fn spawn_flood(&mut self) {
        if self.camps.is_empty() {
            return;
        }
        // The flood-prone camp: the one with the lowest ground nearby.
        let mut target = 0usize;
        let mut lowest = f32::MAX;
        for camp in &self.camps {
            let mut min_elev = f32::MAX;
            for dr in -2..=2 {
                for dc in -2..=2 {
                    let r = camp.r + dr;
                    let c = camp.c + dc;
                    if r >= 0 && (r as usize) < ROWS && c >= 0 && (c as usize) < COLS {
                        min_elev = min_elev.min(self.grid.elevation[WorldGrid::idx(r, c)]);
                    }
                }
            }
            if min_elev < lowest {
                lowest = min_elev;
                target = camp.id;
            }
        }
        // The flood is a world event, not one camp's flood: it rages in every
        // camp. The god's warning is likewise camp-specific — `warned` records
        // whether the prophecy system intervened at all (any camp's seer had
        // foretold the flood), which is what the faithful-protected-by-prophecy
        // story is about.
        let warned = self.warned_hours.iter().any(|&h| h > 0);
        self.flood_active = true;
        self.flood_start_day = self.day;
        self.floods.push(FloodEvent {
            day: self.day,
            hour: self.hour,
            camp: target,
            warned,
            ended_day: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{WhisperKind, WHISPERS_PER_DAY};

    /// Ensures the camp carries a standing stone: an existing one — a camp
    /// whose founding piety already reached [`STONE_SENTIMENT`] raises a
    /// natural stone — or a fresh covenant raised through the production
    /// path ([`Simulation::raise_covenant_stone`]), whose wide ring reaches
    /// past the hut cluster that the narrow southeast offsets used to
    /// crowd out on seeds where the founding piety already raised stones.
    fn place_stone(sim: &mut Simulation, camp: usize) {
        let has_stone = sim
            .grid
            .structures
            .iter()
            .any(|s| s.kind == StructureKind::StandingStone && s.camp_id == camp);
        if has_stone {
            return;
        }
        let members: Vec<usize> = (0..sim.humans.len())
            .filter(|&i| sim.humans.alive[i] && sim.humans.camp_id[i] == camp)
            .collect();
        assert!(
            sim.raise_covenant_stone(camp, &members),
            "could not raise a covenant stone near camp {camp}"
        );
    }

    /// Forces a camp to organized religion: pious members, a stone, mass.
    fn organize(sim: &mut Simulation, camp: usize) {
        for i in 0..sim.humans.len() {
            if sim.humans.alive[i] && sim.humans.camp_id[i] == camp {
                sim.humans.piety[i] = 90;
            }
        }
        place_stone(sim, camp);
        sim.evaluate_faith();
        // evaluate_faith drifts piety down in plenty; re-pin and re-evaluate.
        for i in 0..sim.humans.len() {
            if sim.humans.alive[i] && sim.humans.camp_id[i] == camp {
                sim.humans.piety[i] = 90;
            }
        }
        sim.evaluate_faith();
        assert!(sim.is_organized(camp), "camp {camp} should be organized");
    }

    #[test]
    fn whispers_are_refused_before_organized_faith() {
        let mut sim = Simulation::new(42);
        // No camp is organized at the start: the god is silent everywhere.
        assert!(!sim.is_organized(0));
        let before = sim.whisper_budget;
        assert!(!sim.apply_whisper(WhisperKind::SteadyCounsel, sim.humans.ids[0], 0));
        assert_eq!(
            sim.whisper_budget, before,
            "a refused whisper costs no budget"
        );
        assert!(sim.whisper_log.is_empty());
    }

    #[test]
    fn seer_gates_whispers_and_prophecy() {
        let mut sim = Simulation::new(42);
        organize(&mut sim, 0);
        let seer = sim.seer_of(0).expect("organized camp must have a seer");
        assert!(sim.humans.index_of(seer).is_some());

        // A whisper to the seer's camp lands.
        assert!(sim.apply_whisper(WhisperKind::SteadyCounsel, seer, 0));
        assert_eq!(sim.whisper_budget, WHISPERS_PER_DAY - 1);

        // A whisper to an unorganized camp's member is refused.
        let other = (0..sim.humans.len())
            .find(|&i| sim.humans.camp_id[i] != 0 && sim.humans.alive[i])
            .expect("some member of another camp");
        assert!(!sim.apply_whisper(WhisperKind::QuietHonor, sim.humans.ids[other], 0));
        assert_eq!(
            sim.whisper_budget,
            WHISPERS_PER_DAY - 1,
            "refusals cost nothing"
        );

        // A prophecy through the seer lands and prepares the camp.
        assert!(sim.apply_whisper(WhisperKind::Prophecy { camp: 0 }, seer, 0));
        assert_eq!(sim.prophecies.len(), 1);
        assert_eq!(sim.prophecies[0].seer_id, seer);
        assert!(sim.warned_hours[0] > 0);

        // A prophecy naming another camp is refused.
        assert!(!sim.apply_whisper(WhisperKind::Prophecy { camp: 1 }, seer, 0));
    }

    #[test]
    fn prophecy_prepares_camp_and_flood_spares_it() {
        let mut sim = Simulation::new(42);
        for camp in 0..sim.camps.len() {
            organize(&mut sim, camp);
        }
        // Warn every camp, then strike the flood. Each camp is warned on its
        // own day (the whisper budget refills daily), so top the budget up.
        for camp in 0..sim.camps.len() {
            sim.whisper_budget = WHISPERS_PER_DAY;
            let seer = sim.seer_of(camp).expect("seer");
            assert!(sim.apply_whisper(WhisperKind::Prophecy { camp }, seer, 0));
        }
        sim.flood_next_day = sim.day;
        sim.spawn_flood();
        assert!(sim.flood_active);
        assert_eq!(sim.floods.len(), 1);
        assert!(sim.floods[0].warned, "a warned camp's flood is forewarned");

        // The flood rages for FLOOD_DURATION_DAYS, then ends.
        sim.day += FLOOD_DURATION_DAYS + 1;
        sim.evaluate_faith();
        assert!(!sim.flood_active);
        assert!(sim.floods[0].ended_day > 0);
    }

    #[test]
    fn warning_grace_is_three_days_not_seventy_two() {
        let mut sim = Simulation::new(42);
        organize(&mut sim, 0);
        let seer = sim.seer_of(0).expect("seer");
        sim.whisper_budget = WHISPERS_PER_DAY;
        assert!(sim.apply_whisper(WhisperKind::Prophecy { camp: 0 }, seer, 0));
        assert_eq!(sim.warned_hours[0], FLOOD_WARNING_HOURS);

        // One in-world day consumes 24 of the 72 warning hours.
        for days in 1..=2 {
            sim.day += 1;
            sim.evaluate_faith();
            assert_eq!(
                sim.warned_hours[0],
                FLOOD_WARNING_HOURS - 24 * days,
                "day {days}: the warning ages by 24 hours"
            );
        }

        // Three days of grace, then the warning lapses: the camp must hear
        // the prophecy again to stay warned (the regression this pins is a
        // decay of 1/day, which stretched 72 hours into 72 days).
        sim.day += 1;
        sim.evaluate_faith();
        assert_eq!(sim.warned_hours[0], 0, "grace expired after 3 days");
    }

    #[test]
    fn unwarned_flood_is_not_forewarned() {
        let mut sim = Simulation::new(42);
        sim.flood_next_day = sim.day;
        sim.spawn_flood();
        assert!(sim.flood_active);
        assert!(
            !sim.floods[0].warned,
            "without a prophecy the flood strikes unannounced"
        );
    }

    #[test]
    fn hardship_feeds_faith_plenty_erodes_it() {
        let mut sim = Simulation::new(42);
        // Camp 0: hungry members → piety rises.
        let camp0: Vec<usize> = (0..sim.humans.len())
            .filter(|&i| sim.humans.camp_id[i] == 0 && sim.humans.alive[i])
            .collect();
        assert!(!camp0.is_empty());
        let start_piety: u32 = camp0
            .iter()
            .map(|&i| sim.humans.piety[i] as u32)
            .sum::<u32>()
            / camp0.len() as u32;
        for &i in &camp0 {
            sim.humans.kcal[i] = 800.0;
        }
        sim.evaluate_faith();
        let hungry_piety: u32 = camp0
            .iter()
            .map(|&i| sim.humans.piety[i] as u32)
            .sum::<u32>()
            / camp0.len() as u32;
        assert!(
            hungry_piety > start_piety.saturating_sub(PLENTY_PIETY_LOSS_PER_DAY as u32),
            "hardship should feed piety (or at least not erode it)"
        );

        // Camp 1 (untouched, fed): piety erodes in plenty.
        let camp1: Vec<usize> = (0..sim.humans.len())
            .filter(|&i| sim.humans.camp_id[i] == 1 && sim.humans.alive[i])
            .collect();
        if !camp1.is_empty() {
            let before: u32 = camp1
                .iter()
                .map(|&i| sim.humans.piety[i] as u32)
                .sum::<u32>()
                / camp1.len() as u32;
            sim.evaluate_faith();
            let after: u32 = camp1
                .iter()
                .map(|&i| sim.humans.piety[i] as u32)
                .sum::<u32>()
                / camp1.len() as u32;
            assert!(after <= before, "plenty should erode piety");
        }
    }

    #[test]
    fn seer_is_the_most_pious_living_member() {
        let mut sim = Simulation::new(42);
        organize(&mut sim, 0);
        let camp0: Vec<usize> = (0..sim.humans.len())
            .filter(|&i| sim.humans.camp_id[i] == 0 && sim.humans.alive[i])
            .collect();
        // Make the first member the most pious.
        for &i in &camp0 {
            sim.humans.piety[i] = 80;
        }
        sim.humans.piety[camp0[0]] = 99;
        let seer = sim.seer_of(0).expect("seer");
        assert_eq!(seer, sim.humans.ids[camp0[0]]);

        // A dead member, however pious, is not the seer.
        sim.humans.alive[camp0[1]] = false;
        sim.humans.piety[camp0[1]] = 100;
        let seer2 = sim.seer_of(0).expect("seer");
        assert_eq!(
            seer2, sim.humans.ids[camp0[0]],
            "the dead do not hear the god"
        );
    }

    /// Devotion raises the stone itself: no manual placement — hardship-born
    /// piety at STONE_SENTIMENT makes the most pious member raise the covenant
    /// sign, and at FAITH_PIETY_THRESHOLD the camp organizes and gains a seer.
    #[test]
    fn devotion_raises_the_covenant_stone() {
        let mut sim = Simulation::new(42);
        // Devotion at STONE_SENTIMENT (65, in plenty so it only erodes by 1):
        // the faithful raise the sign themselves.
        for i in 0..sim.humans.len() {
            if sim.humans.alive[i] && sim.humans.camp_id[i] == 0 {
                sim.humans.piety[i] = 65;
            }
        }
        sim.evaluate_faith();
        let stones: Vec<_> = sim
            .grid
            .structures
            .iter()
            .filter(|s| s.kind == StructureKind::StandingStone && s.camp_id == 0)
            .collect();
        assert_eq!(stones.len(), 1, "devotion at 65 must raise the stone");
        assert!(
            !sim.is_organized(0),
            "65 < organize threshold: not yet organized"
        );

        // Devotion reaches the threshold: the covenant completes.
        for i in 0..sim.humans.len() {
            if sim.humans.alive[i] && sim.humans.camp_id[i] == 0 {
                sim.humans.piety[i] = 80;
            }
        }
        sim.evaluate_faith();
        assert!(sim.is_organized(0), "80 + stone + mass: organized");
        assert!(sim.seer_of(0).is_some(), "the god's audible channel opens");
    }

    /// Hysteresis: an organized camp stays organized while devotion holds at
    /// or above the floor, and only breaks below it — the seer channel does
    /// not flicker around the organize threshold.
    #[test]
    fn organized_faith_has_hysteresis() {
        let mut sim = Simulation::new(42);
        organize(&mut sim, 0);

        // Devotion fades into the hysteresis band: still organized.
        for i in 0..sim.humans.len() {
            if sim.humans.alive[i] && sim.humans.camp_id[i] == 0 {
                sim.humans.piety[i] = 65;
            }
        }
        sim.evaluate_faith();
        assert!(
            sim.is_organized(0),
            "65 ≥ floor: stays organized despite plenty-erosion"
        );

        // Below the floor: the covenant breaks and the seer closes.
        for i in 0..sim.humans.len() {
            if sim.humans.alive[i] && sim.humans.camp_id[i] == 0 {
                sim.humans.piety[i] = 45;
            }
        }
        sim.evaluate_faith();
        assert!(!sim.is_organized(0), "45 < floor: covenant broken");
        assert!(sim.seer_of(0).is_none(), "the god falls silent");
    }
}
