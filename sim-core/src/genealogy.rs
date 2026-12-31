//! Genealogy: family trees and long-lost-kin recognition.
//!
//! Every birth records its parents, so ancestry can be traced on demand
//! (family trees via [`Simulation::ancestors_of`]) and, when two strangers
//! from different camps meet and share a recent ancestor, *recognised* —
//! a kin bond re-forms, the two camps warm toward each other, and the
//! shared blood enters both humans' lore. Recognition is bounded to
//! [`REUNION_MAX_GENERATIONS`] generations of common ancestry so a
//! millennia-scale run stays cheap and the reunion stays meaningful rather
//! than genealogical trivia.

use crate::sim::Simulation;

/// How deep the shared-ancestor search goes: a reunion requires a common
/// ancestor within this many generations of *both* strangers.
pub const REUNION_MAX_GENERATIONS: u32 = 3;

/// One recorded long-lost-kin reunion (card: genealogy).
#[derive(Clone, Debug)]
pub struct KinReunion {
    pub day: u32,
    pub hour: u32,
    /// The two strangers who met.
    pub id_a: u32,
    pub id_b: u32,
    pub camp_a: usize,
    pub camp_b: usize,
    /// Common ancestor's name and how many generations back they sit from
    /// *both* strangers (1 = siblings' children, 2 = first cousins, ...).
    pub ancestor_name: String,
    pub ancestor_id: u32,
    pub generations_apart: u32,
}

impl Simulation {
    /// One human's family-tree trail: `(generation depth, human id, name)`,
    /// self at depth 0, ancestors deeper — never exceeding `max_gen` steps.
    /// Follows the first recorded parent's trail; deterministic by
    /// convention, not by search.
    pub fn ancestors_of(&self, id: u32, max_gen: u32) -> Vec<(u32, u32, String)> {
        let mut out = Vec::new();
        let mut current = id;
        let mut depth = 0;
        while let Some(idx) = self.humans.index_of(current) {
            out.push((depth, current, self.humans.names[idx].clone()));
            let Some(pa) = self.humans.parent_ids[idx][0] else {
                break;
            };
            current = pa;
            depth += 1;
            if depth >= max_gen {
                break;
            }
        }
        out
    }

    /// Check whether two strangers share a common ancestor within
    /// `max_gen` generations of each. Returns the ancestor id and its depth
    /// (max of both trails) when they do.
    fn shared_recent_ancestor(
        &self,
        idx_a: usize,
        idx_b: usize,
        max_gen: u32,
    ) -> Option<(u32, u32)> {
        let trail_a: Vec<(u32, u32)> = self
            .ancestors_of(self.humans.ids[idx_a], max_gen)
            .into_iter()
            .map(|(d, i, _)| (d, i))
            .collect();
        let trail_b: Vec<(u32, u32)> = self
            .ancestors_of(self.humans.ids[idx_b], max_gen)
            .into_iter()
            .map(|(d, i, _)| (d, i))
            .collect();
        for (depth, ancestor) in &trail_a {
            if let Some((_, depth_b)) = trail_b.iter().find(|(_, a)| a == ancestor) {
                return Some((*ancestor, (*depth).max(*depth_b)));
            }
        }
        None
    }

    /// Long-lost-kin recognition (card: genealogy). Two strangers — different
    /// camps, not already kin, no blood bond recorded — who share a common
    /// ancestor within `REUNION_MAX_GENERATIONS` generations recognise each
    /// other: a kin bond re-forms on both sides, both camps warm toward
    /// each other, and the shared ancestor's name enters both humans' lore.
    pub fn check_kin_recognition(&mut self) {
        let mut pending: Vec<(usize, usize, (u32, u32))> = Vec::new();

        let len = self.humans.len();
        for a in 0..len {
            if !self.humans.alive[a] {
                continue;
            }
            let camp_a = self.humans.camp_id[a];
            for b in (a + 1)..len {
                if !self.humans.alive[b] {
                    continue;
                }
                let id_b = self.humans.ids[b];
                if self.humans.camp_id[b] == camp_a {
                    continue; // same camp: kin are already known
                }
                if self.humans.bonds[a].contains_key(&id_b) {
                    continue; // already acquainted (kin or otherwise)
                }
                // Proximity: recognition happens in passing — close cells.
                if (self.humans.r[a] - self.humans.r[b]).abs() > 2
                    || (self.humans.c[a] - self.humans.c[b]).abs() > 2
                {
                    continue;
                }
                let Some((ancestor, depth)) =
                    self.shared_recent_ancestor(a, b, REUNION_MAX_GENERATIONS)
                else {
                    continue;
                };
                pending.push((a, b, (ancestor, depth)));
            }
        }

        for (a, b, (ancestor_id, depth)) in pending {
            let name = self
                .humans
                .index_of(ancestor_id)
                .and_then(|idx| self.humans.names.get(idx).cloned())
                .unwrap_or_else(|| "an unknown ancestor".to_string());
            self.humans.ensure_bond(a, ancestor_id, true).kin = true;
            self.humans.ensure_bond(b, ancestor_id, true).kin = true;
            // The reunion itself: kin bond between the two strangers.
            let mut bond = self.humans.ensure_bond(a, self.humans.ids[b], true);
            bond.kin = true;
            bond.trust = (bond.trust + 40.0).min(100.0);
            bond.affinity = (bond.affinity + 40.0).min(100.0);
            bond = self.humans.ensure_bond(b, self.humans.ids[a], true);
            bond.kin = true;
            bond.trust = (bond.trust + 40.0).min(100.0);
            bond.affinity = (bond.affinity + 40.0).min(100.0);

            // The two camps warm toward each other.
            let camp_a = self.humans.camp_id[a];
            let camp_b = self.humans.camp_id[b];
            self.culture.adjust_camp_relation(camp_a, camp_b, 4.0);

            // Shared blood enters both humans' lore.
            let lore_line = format!(
                "shares blood with {name} — a long-lost relative, found alive among strangers"
            );
            self.humans.remember_story(a, &lore_line);
            self.humans.remember_story(b, &lore_line);

            self.kin_reunions.push(KinReunion {
                day: self.day,
                hour: self.hour,
                id_a: self.humans.ids[a],
                id_b: self.humans.ids[b],
                camp_a,
                camp_b,
                ancestor_name: name,
                ancestor_id,
                generations_apart: depth,
            });
        }
    }

    /// Recognition at the doorstep: a household that migrated into a camp
    /// meets strangers — but camps sit far apart and never intermingle in
    /// passing, so migration is the world's only cross-camp contact. A
    /// migrant whose blood matches a resident's within
    /// [`REUNION_MAX_GENERATIONS`] generations has found long-lost relatives
    /// among the strangers: kin bonds re-form on both sides, the migrant's
    /// home camp and the camp that received them warm toward each other, and
    /// the shared ancestor's name enters both humans' lore. `exclude` lists
    /// humans who moved in the same hour — household-mates are not *long-lost*.
    ///
    /// In the recorded [`KinReunion`], `camp_a` is the migrant's camp of
    /// origin and `camp_b` the camp that received them (the migrant's new
    /// home): the two camps warm through the returned blood.
    pub fn recognise_arriving_kin(
        &mut self,
        migrant: usize,
        camp: usize,
        origin: usize,
        exclude: &[usize],
    ) {
        for j in 0..self.humans.len() {
            if j == migrant
                || exclude.contains(&j)
                || !self.humans.alive[j]
                || self.humans.camp_id[j] != camp
            {
                continue;
            }
            if self.humans.bonds[migrant].contains_key(&self.humans.ids[j]) {
                continue; // already acquainted
            }
            let Some((ancestor_id, depth)) =
                self.shared_recent_ancestor(migrant, j, REUNION_MAX_GENERATIONS)
            else {
                continue;
            };
            let name = self
                .humans
                .index_of(ancestor_id)
                .and_then(|idx| self.humans.names.get(idx).cloned())
                .unwrap_or_else(|| "an unknown ancestor".to_string());
            let mut bond = self.humans.ensure_bond(migrant, self.humans.ids[j], true);
            bond.kin = true;
            bond.trust = (bond.trust + 40.0).min(100.0);
            bond.affinity = (bond.affinity + 40.0).min(100.0);
            bond = self.humans.ensure_bond(j, self.humans.ids[migrant], true);
            bond.kin = true;
            bond.trust = (bond.trust + 40.0).min(100.0);
            bond.affinity = (bond.affinity + 40.0).min(100.0);

            // The migrant's home camp and the camp that received them warm
            // toward each other through the returned blood.
            self.culture.adjust_camp_relation(origin, camp, 4.0);

            let lore_line = format!(
                "shares blood with {name} — a long-lost relative, found alive among strangers"
            );
            self.humans.remember_story(migrant, &lore_line);
            self.humans.remember_story(j, &lore_line);

            self.kin_reunions.push(KinReunion {
                day: self.day,
                hour: self.hour,
                id_a: self.humans.ids[migrant],
                id_b: self.humans.ids[j],
                camp_a: origin,
                camp_b: camp,
                ancestor_name: name,
                ancestor_id,
                generations_apart: depth,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a small simulation with a known pedigree: two founders of camp
    /// 0 have a child; that child is moved (as a stranger) into camp 1's
    /// territory next to a camp-0 cousin of the founders' line. The two
    /// cousins must recognise each other.
    #[test]
    fn long_lost_relatives_recognise_each_other() {
        let mut sim = Simulation::new(7);
        let h0 = sim.humans.ids[0];
        let h1 = sim.humans.ids[1];
        // A child of the founders, placed in camp 1's territory.
        let (r, c) = (sim.camps[1].r, sim.camps[1].c);
        sim.humans.spawn(
            &mut sim.rng,
            "Testchild".to_string(),
            r,
            c,
            1,
            1,
            Some((0, 1)),
            "a story".into(),
        );
        let child_idx = sim.humans.len() - 1;
        let child = sim.humans.ids[child_idx];
        assert_eq!(sim.humans.parent_ids[child_idx][0], Some(h0));
        assert_eq!(sim.humans.parent_ids[child_idx][1], Some(h1));

        // A camp-0 cousin of the founders' line — also a child of the
        // founders — spawned next to the founders.
        sim.humans.spawn(
            &mut sim.rng,
            "Cousin".to_string(),
            sim.humans.r[0],
            sim.humans.c[0],
            0,
            0,
            Some((0, 1)),
            "a story".into(),
        );
        let cousin_idx = sim.humans.len() - 1;
        let cousin = sim.humans.ids[cousin_idx];

        // Move the camp-1 child adjacent to the camp-0 cousin.
        sim.humans.r[child_idx] = sim.humans.r[0];
        sim.humans.c[child_idx] = sim.humans.c[0] + 1;
        sim.humans.camp_id[child_idx] = 1;

        // Clear any pre-existing bond so recognition is the only path.
        sim.humans.bonds[child_idx].clear();
        sim.humans.bonds[cousin_idx].clear();

        sim.check_kin_recognition();

        assert!(
            sim.kin_reunions
                .iter()
                .any(|r| (r.id_a == cousin && r.id_b == child)
                    || (r.id_a == child && r.id_b == cousin)),
            "two camp-strangers sharing a parent must reunite: {:?}",
            sim.kin_reunions
        );
        // The lore of both strangers remembers the shared blood.
        assert!(sim.humans.lore[child_idx]
            .iter()
            .any(|s| s.contains("long-lost relative")));
        assert!(sim.humans.lore[cousin_idx]
            .iter()
            .any(|s| s.contains("long-lost relative")));
    }

    #[test]
    fn ancestor_trail_depth_is_bounded() {
        let mut sim = Simulation::new(3);
        // A child of the founders: trail = child + one parent (founders have
        // no recorded parents), bounded by max_gen.
        sim.humans.spawn(
            &mut sim.rng,
            "Trailchild".to_string(),
            sim.humans.r[0],
            sim.humans.c[0],
            0,
            0,
            Some((0, 1)),
            "a story".into(),
        );
        let child_idx = sim.humans.len() - 1;
        let trail = sim.ancestors_of(sim.humans.ids[child_idx], REUNION_MAX_GENERATIONS);
        assert_eq!(trail.len(), 2, "child + one recorded parent");
        assert_eq!(trail[0].0, 0, "self is depth 0");
        assert_eq!(trail[0].1, sim.humans.ids[child_idx]);
        assert_eq!(trail[1].0, 1);
        assert_eq!(trail[1].1, sim.humans.ids[0]);
    }

    /// Migration is the world's only cross-camp contact: a migrant arriving
    /// in a camp where long-lost relatives already live must be recognised
    /// at the doorstep — while household-mates who moved in the same hour
    /// (excluded) are not *long-lost*.
    #[test]
    fn arriving_migrants_are_recognised_at_the_doorstep() {
        let mut sim = Simulation::new(7);
        let h0 = sim.humans.ids[0] as usize;
        let h1 = sim.humans.ids[1] as usize;
        let spawn_child = |sim: &mut Simulation, name: &str, camp: usize| {
            sim.humans.spawn(
                &mut sim.rng,
                name.to_string(),
                sim.camps[camp].r,
                sim.camps[camp].c,
                camp,
                1,
                Some((h0, h1)),
                "a story".into(),
            );
            sim.humans.len() - 1
        };
        // A migrant child of the founders, still in camp 0...
        let a_idx = spawn_child(&mut sim, "Migrant", 0);
        // ...a resident child of the founders already living in camp 1...
        let b_idx = spawn_child(&mut sim, "Host", 1);
        // ...and a household-mate who moved into camp 1 the same hour.
        let c_idx = spawn_child(&mut sim, "Housemate", 1);
        // The migrant moves into camp 1 (as the crowding migration does).
        sim.humans.camp_id[a_idx] = 1;
        sim.humans.r[a_idx] = sim.camps[1].r;
        sim.humans.c[a_idx] = sim.camps[1].c;

        let before = sim.culture.camp_relation(0, 1);
        sim.recognise_arriving_kin(a_idx, 1, 0, &[c_idx]);

        let migrant = sim.humans.ids[a_idx];
        let host = sim.humans.ids[b_idx];
        let housemate = sim.humans.ids[c_idx];
        assert!(
            sim.kin_reunions.iter().any(|r| {
                (r.id_a == migrant && r.id_b == host) || (r.id_a == host && r.id_b == migrant)
            }),
            "the migrant must recognise the resident relative"
        );
        assert!(
            !sim.kin_reunions.iter().any(|r| {
                (r.id_a == migrant && r.id_b == housemate)
                    || (r.id_a == housemate && r.id_b == migrant)
            }),
            "same-hour movers are household-mates, not long-lost"
        );
        assert!(
            sim.culture.camp_relation(0, 1) > before,
            "the two camps warm through the returned blood"
        );
        assert!(
            sim.humans.lore[a_idx]
                .iter()
                .any(|s| s.contains("long-lost relative")),
            "the shared blood enters the migrant's lore"
        );
        assert!(
            sim.humans.lore[b_idx]
                .iter()
                .any(|s| s.contains("long-lost relative")),
            "the shared blood enters the host's lore"
        );
    }
}
