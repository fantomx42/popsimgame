//! Emergent camp collapse: starvation + resource depletion.
//!
//! Each camp is tracked for consecutive hours in which its mean kcal falls
//! below the starvation threshold or no harvestable resource remains within
//! the depletion radius. When either counter crosses its limit, the camp is
//! marked collapsed exactly once and a `WorldHistoryEntry` is appended.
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
}

impl CollapseCause {
    pub fn label(self) -> &'static str {
        match self {
            Self::Starvation => "Starvation",
            Self::ResourceDepletion => "Resource depletion",
        }
    }

    pub fn kind(self) -> &'static str {
        match self {
            Self::Starvation => "starvation",
            Self::ResourceDepletion => "resource_depletion",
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

            if self.starvation_hours[camp_id] >= STARVATION_LIMIT_HOURS {
                self.mark_collapsed(camp_id, CollapseCause::Starvation);
            } else if self.depletion_hours[camp_id] >= DEPLETION_LIMIT_HOURS {
                self.mark_collapsed(camp_id, CollapseCause::ResourceDepletion);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Simulation;

    /// Starve camp 0's humans and run the collapse evaluator directly (one
    /// call per hour). After the starvation limit, camp 0 must be marked
    /// collapsed with the Starvation cause, and a world-history entry appended.
    #[test]
    fn camp_collapses_from_starvation() {
        let mut sim = Simulation::new(42);
        for i in 0..sim.humans.len() {
            if sim.humans.camp_id[i] == 0 {
                sim.humans.kcal[i] = 300.0;
            }
        }
        for _ in 0..(STARVATION_LIMIT_HOURS as usize + 5) {
            sim.evaluate_collapse();
        }
        assert_eq!(sim.camp_collapse[0], Some(CollapseCause::Starvation));
        assert!(sim
            .world_history
            .iter()
            .any(|e| e.camp_id == 0 && e.cause == CollapseCause::Starvation));
        // Humans stay alive: camp 0 members still exist (not removed).
        assert!(sim.humans.camp_id.iter().filter(|&&c| c == 0).count() > 0);
    }
}
