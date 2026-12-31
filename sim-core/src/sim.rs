use crate::collapse::{
    CampGovernance, CampStress, CollapseCause, GovernanceChange, GovernanceForm, WorldHistoryEntry,
};
use crate::genealogy::KinReunion;
use crate::god::{
    CampProphecy, FloodEvent, FLOOD_FIRST_DAY, FLOOD_INTERVAL_DAYS, FLOOD_WARNING_HOURS,
};
use crate::grid::{FastRng, StructureKind, WorldGrid, COLS, ROWS};
use crate::names;
use crate::social::{
    CognitiveProfile, CultureAndPolitics, DiscoveryState, FaithTradition, MoralAxis, MoralProfile,
    RecipeKind, ResourceKind, SocialBond,
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct ClanFaction {
    pub id: usize,
    pub name: &'static str,
    pub color_rgba: [u8; 4],
}

pub const CLAN_FACTIONS: [ClanFaction; 5] = [
    ClanFaction {
        id: 0,
        name: "River-Bend Guild",
        color_rgba: [56, 189, 248, 255],
    },
    ClanFaction {
        id: 1,
        name: "Timber-Hearth Clan",
        color_rgba: [52, 211, 153, 255],
    },
    ClanFaction {
        id: 2,
        name: "Flint-Ridge Folk",
        color_rgba: [251, 191, 36, 255],
    },
    ClanFaction {
        id: 3,
        name: "Red-Loam Kin",
        color_rgba: [251, 113, 133, 255],
    },
    ClanFaction {
        id: 4,
        name: "Star-Cairn Band",
        color_rgba: [167, 139, 250, 255],
    },
];

const FIRST_NAMES: [&str; 24] = [
    "Ayla", "Tor", "Kael", "Mira", "Oren", "Sora", "Bran", "Lina", "Daro", "Vesper", "Niam",
    "Talia", "Corin", "Mael", "Eira", "Ronan", "Yara", "Fen", "Bram", "Kira", "Sol", "Thalia",
    "Alden", "Nora",
];

/// Roman numerals for birth-name serials — era-appropriate and unique per
/// first name (serial 3 → "III", 4 → "IV", …). Returns "" for 0, which
/// never happens: birth serials start at 3.
fn roman_numeral(mut n: u32) -> String {
    const TABLE: &[(u32, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (value, symbol) in TABLE {
        while n >= *value {
            out.push_str(symbol);
            n -= value;
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct FoundingCamp {
    pub id: usize,
    pub r: i32,
    pub c: i32,
    pub faction: ClanFaction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    SeekingWater,
    Foraging,
    BuildingVillage,
    ClanExchange,
    Gathering,
    Quarrelling,
    WeddedMate,
}

impl ActionKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::SeekingWater => "Seeking Water",
            Self::Foraging => "Foraging",
            Self::BuildingVillage => "Building Village",
            Self::ClanExchange => "Clan Exchange",
            Self::Gathering => "Gathering",
            Self::Quarrelling => "Quarrelling",
            Self::WeddedMate => "Wedded Mate",
        }
    }
}

/// A disease in progress. `remaining_hours` counts down; at 0 the human recovers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disease {
    pub kind: DiseaseKind,
    pub onset_day: u32,
    pub remaining_hours: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiseaseKind {
    Fever,
}

/// Why a human died. Deaths are recorded in the append-only `Simulation::deaths`
/// log (same pattern as `world_history`); the human stays in the SoA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathCause {
    Starvation,
    Dehydration,
    Cold,
    OldAge,
    Disease,
}

impl DeathCause {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Starvation => "Starvation",
            Self::Dehydration => "Dehydration",
            Self::Cold => "Cold",
            Self::OldAge => "Old age",
            Self::Disease => "Disease",
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Starvation => "starvation",
            Self::Dehydration => "dehydration",
            Self::Cold => "cold",
            Self::OldAge => "old_age",
            Self::Disease => "disease",
        }
    }
}

/// One death event, recorded in the append-only deaths log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeathEntry {
    pub day: u32,
    pub hour: u32,
    pub id: u32,
    pub camp_id: usize,
    pub cause: DeathCause,
}

impl DeathEntry {
    /// Human-readable one-liner.
    pub fn text(&self) -> String {
        format!(
            "Day {} — Human #{} (Camp {}) died: {}",
            self.day,
            self.id,
            self.camp_id,
            self.cause.label()
        )
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Inventory {
    pub timber: u8,
    pub reed: u8,
    pub clay: u8,
    pub stone: u8,
    pub food: u8,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Gear {
    pub tool: bool,
    pub cloak: bool,
    pub pottery: bool,
    pub metal: bool,
}

/// Structure-of-Arrays (SoA) storage for all clan members.
#[derive(Default)]
pub struct HumanPopulation {
    pub ids: Vec<u32>,
    pub names: Vec<String>,
    pub r: Vec<i32>,
    pub c: Vec<i32>,
    pub sub_x: Vec<u8>,
    pub sub_y: Vec<u8>,
    pub target_r: Vec<i32>,
    pub target_c: Vec<i32>,
    pub camp_id: Vec<usize>,
    pub faction_idx: Vec<usize>,
    pub age_years: Vec<u16>,
    pub alive: Vec<bool>,
    pub max_age: Vec<u16>,
    pub iq: Vec<CognitiveProfile>,
    pub faith: Vec<FaithTradition>,
    pub piety: Vec<u8>,
    pub morals: Vec<MoralProfile>,
    pub reputation: Vec<u8>,
    pub kcal: Vec<f32>,
    pub hydration: Vec<f32>,
    pub warmth: Vec<f32>,
    pub health: Vec<f32>,
    pub disease: Vec<Option<Disease>>,
    pub action: Vec<ActionKind>,
    pub inv: Vec<Inventory>,
    pub gear: Vec<Gear>,
    pub spouse_id: Vec<Option<u32>>,
    pub parent_ids: Vec<[Option<u32>; 2]>,
    pub children_ids: Vec<Vec<u32>>,
    pub home_structure_id: Vec<Option<u32>>,
    pub bonds: Vec<HashMap<u32, SocialBond>>,
    pub lore: Vec<Vec<String>>,
    pub births: u32,
    /// How many children have carried each first name. Birth names take a
    /// roman-numeral serial so no two humans ever share a name: with 24
    /// first names and unbounded births, a fixed "X III" suffix collided
    /// (two living humans were both "Alden III" and both held camp office).
    pub name_serials: [u32; FIRST_NAMES.len()],
    next_id: u32,
}

impl HumanPopulation {
    #[inline]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Number of *living* humans. The SoA keeps corpses for index stability,
    /// so capacity gates (births, population reports) must use this, not len().
    #[inline]
    pub fn living(&self) -> usize {
        self.alive.iter().filter(|&&a| a).count()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.ids.binary_search(&id).ok()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        &mut self,
        rng: &mut FastRng,
        name: String,
        r: i32,
        c: i32,
        camp_id: usize,
        faction_idx: usize,
        parents: Option<(usize, usize)>,
        default_story: String,
    ) -> u32 {
        self.next_id += 1;
        let id = self.next_id;

        let (age, iq, faith, p_ids) = match parents {
            Some((pa, pb)) => (
                1,
                CognitiveProfile::generate(rng, Some((self.iq[pa], self.iq[pb]))),
                self.faith[pa],
                [Some(self.ids[pa]), Some(self.ids[pb])],
            ),
            None => (
                18 + rng.range_i32(0, 26) as u16,
                CognitiveProfile::generate(rng, None),
                FaithTradition::ALL[camp_id % FaithTradition::ALL.len()],
                [None, None],
            ),
        };

        self.ids.push(id);
        self.names.push(name);
        self.r.push(r);
        self.c.push(c);
        self.sub_x.push(4);
        self.sub_y.push(4);
        self.target_r.push(r);
        self.target_c.push(c);
        self.camp_id.push(camp_id);
        self.faction_idx.push(faction_idx);
        self.age_years.push(age);
        // Deterministic age-at-death roll: every human gets a fixed lifespan
        // cap (65..=89 years) drawn from the seeded RNG at spawn time, so the
        // same seed always produces the same death-age rolls.
        let max_age = 65 + rng.range_i32(0, 25) as u16;
        self.max_age.push(max_age);
        self.alive.push(true);
        self.iq.push(iq);
        self.faith.push(faith);
        self.piety.push(45 + rng.range_i32(0, 35) as u8);
        self.morals.push(MoralProfile::generate(rng));
        self.reputation.push(70 + rng.range_i32(0, 20) as u8);
        self.kcal.push(1650.0);
        self.hydration.push(82.0);
        self.warmth.push(85.0);
        self.health.push(100.0);
        self.disease.push(None);
        self.action.push(ActionKind::Foraging);
        self.inv.push(Inventory {
            timber: 1,
            reed: 0,
            clay: 0,
            stone: 0,
            // Children start with a packed food store so a long first foraging
            // walk cannot starve them outright.
            food: if parents.is_some() { 4 } else { 2 },
        });
        self.gear.push(Gear::default());
        self.spouse_id.push(None);
        self.parent_ids.push(p_ids);
        self.children_ids.push(Vec::new());
        self.home_structure_id.push(None);
        self.bonds.push(HashMap::new());
        self.lore.push(vec![default_story]);

        id
    }

    /// Record a story in this human's lore, bounded to the 8 most recent.
    pub fn remember_story(&mut self, idx: usize, story: &str) {
        let l = &mut self.lore[idx];
        l.push(story.to_string());
        if l.len() > 8 {
            l.remove(0);
        }
    }

    pub fn ensure_bond(&mut self, idx_a: usize, id_b: u32, is_kin: bool) -> &mut SocialBond {
        let same_camp = self
            .index_of(id_b)
            .map(|ib| self.camp_id[idx_a] == self.camp_id[ib])
            .unwrap_or(false);

        self.bonds[idx_a].entry(id_b).or_insert(SocialBond {
            trust: if is_kin {
                92.0
            } else if same_camp {
                68.0
            } else {
                48.0
            },
            affinity: if is_kin {
                88.0
            } else if same_camp {
                62.0
            } else {
                45.0
            },
            kin: is_kin,
            barter_count: 0,
            rival: false,
        })
    }

    /// Mean IQ of the *living* clan. The SoA keeps corpses for index
    /// stability, so an unfiltered average would drift toward the dead as
    /// generations turn over — the same trap the capacity gates avoid.
    pub fn mean_iq(&self) -> i16 {
        let mut sum = 0_i32;
        let mut n = 0_i32;
        for (ix, p) in self.iq.iter().enumerate() {
            if self.alive[ix] {
                sum += p.g as i32;
                n += 1;
            }
        }
        if n == 0 {
            return 100;
        }
        (sum / n) as i16
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaunaKind {
    Aurochs,
    Bee,
}

#[derive(Default)]
pub struct WildFauna {
    pub ids: Vec<u32>,
    pub kind: Vec<FaunaKind>,
    pub r: Vec<i32>,
    pub c: Vec<i32>,
}

impl WildFauna {
    pub fn step_all(&mut self, rng: &mut FastRng, grid: &WorldGrid) {
        for i in 0..self.ids.len() {
            let nr = self.r[i] + rng.range_i32(-1, 2);
            let nc = self.c[i] + rng.range_i32(-1, 2);
            if grid.is_passable(nr, nc) {
                self.r[i] = nr;
                self.c[i] = nc;
            }
        }
    }
}

/// A small nudge from the observer (card 5). Whispers are bounded three ways
/// — a daily budget, a small magnitude cap, and an audit log — so the player
/// can nudge the world without ever commanding it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhisperKind {
    /// Steady counsel: a sliver of legitimacy for one camp's governance.
    SteadyCounsel,
    /// Encouraged kinship: a sliver of trust and affinity on one existing bond.
    EncourageKinship,
    /// Quiet honor: a sliver of reputation for one human.
    QuietHonor,
    /// Prophecy (the Noah pattern): forewarn the camp's own seer of the next
    /// flood; the warned camp shelters and rations through it.
    Prophecy {
        /// The camp the warning prepares — must be the seer's own camp.
        camp: usize,
    },
}

impl WhisperKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::SteadyCounsel => "steady counsel",
            Self::EncourageKinship => "encouraged kinship",
            Self::QuietHonor => "quiet honor",
            Self::Prophecy { .. } => "prophecy",
        }
    }
}

/// Whispers the observer may spend per in-world day (card 5).
pub const WHISPERS_PER_DAY: u32 = 3;
/// How far a single nudge may move a meter (card 5: never omnipotent).
pub const WHISPER_MAGNITUDE: f32 = 5.0;

/// One spent whisper, for the audit log and reproducible runs.
#[derive(Clone, Debug)]
pub struct WhisperLog {
    pub day: u32,
    pub hour: u32,
    pub kind: WhisperKind,
    pub target_a: u32,
    pub target_b: u32,
}

pub struct Simulation {
    pub day: u32,
    pub hour: u32,
    pub rng: FastRng,
    pub grid: WorldGrid,
    pub camps: Vec<FoundingCamp>,
    pub humans: HumanPopulation,
    pub fauna: WildFauna,
    pub discovery: DiscoveryState,
    pub culture: CultureAndPolitics,
    pub world_history: Vec<WorldHistoryEntry>,
    pub camp_collapse: Vec<Option<CollapseCause>>,
    pub starvation_hours: Vec<u32>,
    pub depletion_hours: Vec<u32>,
    pub deaths: Vec<DeathEntry>,
    pub camp_governance: Vec<CampGovernance>,
    /// Whispers left today (card 5); refilled each in-world day.
    pub whisper_budget: u32,
    /// Audit log of spent whispers (card 5) — makes runs reproducible.
    pub whisper_log: Vec<WhisperLog>,
    /// Append-only log of governance-form transitions (P0.3), with causes.
    pub governance_history: Vec<GovernanceChange>,
    /// Per-camp stressor state, recomputed hourly by `evaluate_stressors`
    /// (P0.4) and read by `evaluate_governance` for legitimacy drain.
    pub camp_stress: Vec<CampStress>,
    /// Every recorded long-lost-kin reunion (card: genealogy).
    pub kin_reunions: Vec<KinReunion>,
    /// Camps that have reached organized religion: their seers are the god's
    /// only audible channel (design: goals.md "Player role"). Recomputed
    /// daily by `evaluate_faith`.
    pub organized_faith: Vec<bool>,
    /// Hours of prophetic flood warning remaining per camp (Noah pattern);
    /// a warned camp shelters and rations through the flood.
    pub warned_hours: Vec<u32>,
    /// True while a flood is raging (set by `spawn_flood`, ended by the
    /// next daily `evaluate_faith`).
    pub flood_active: bool,
    /// Day the current flood started (0 when none has).
    pub flood_start_day: u32,
    /// Day the next periodic flood strikes.
    pub flood_next_day: u32,
    /// Prophetic warnings the god sent, for the audit trail.
    pub prophecies: Vec<CampProphecy>,
    /// Every flood the world has seen, warned or not.
    pub floods: Vec<FloodEvent>,
}

impl Simulation {
    pub fn new(seed: u64) -> Self {
        let mut rng = FastRng::new(seed);
        let camp_count = 5;
        let mut grid = WorldGrid::generate(seed, camp_count);
        let mut camps = Vec::with_capacity(camp_count);

        // Place 5 well-separated founding camps on habitable, watered, timbered
        // sites. A camp founded on bare high ground starves in its first winter
        // — that is a placement failure, not a governance failure, and the
        // design requires well-governed populations to survive stressors.
        while camps.len() < camp_count {
            let mut best: Option<(i32, i32)> = None;
            let mut best_score = i32::MIN;
            for _ in 0..800 {
                let r = rng.range_i32(45, ROWS as i32 - 45);
                let c = rng.range_i32(55, COLS as i32 - 55);
                if !grid.is_passable(r, c) {
                    continue;
                }
                let far_enough = camps.iter().all(|existing: &FoundingCamp| {
                    ((existing.r - r) as f32).hypot((existing.c - c) as f32) >= 85.0
                });
                if !far_enough {
                    continue;
                }
                let idx = WorldGrid::idx(r, c);
                if grid.elevation[idx] > 0.60 || grid.moisture[idx] < 0.40 {
                    continue;
                }
                let score = (grid.timber[idx] * 10.0
                    + grid.freshwater[idx] * 6.0
                    + grid.moisture[idx] * 2.0) as i32;
                if score > best_score {
                    best_score = score;
                    best = Some((r, c));
                }
            }
            let (r, c) = match best {
                Some(site) => site,
                None => {
                    // Pathological seed: fall back to any passable far cell.
                    let mut site = None;
                    while site.is_none() {
                        let r = rng.range_i32(45, ROWS as i32 - 45);
                        let c = rng.range_i32(55, COLS as i32 - 55);
                        if grid.is_passable(r, c)
                            && camps
                                .iter()
                                .all(|e| ((e.r - r) as f32).hypot((e.c - c) as f32) >= 85.0)
                        {
                            site = Some((r, c));
                        }
                    }
                    site.unwrap()
                }
            };
            {
                let camp_id = camps.len();
                let faction = CLAN_FACTIONS[camp_id % CLAN_FACTIONS.len()];
                camps.push(FoundingCamp {
                    id: camp_id,
                    r,
                    c,
                    faction,
                });
                grid.place_structure(StructureKind::Hearth, r, c, camp_id, faction.name);
                grid.place_structure(StructureKind::Shelter, r + 5, c + 4, camp_id, faction.name);
            }
        }

        let mut humans = HumanPopulation::default();
        let culture = CultureAndPolitics::default();

        // Cluster 48 initial clan members across the 5 founding camps
        for i in 0..48 {
            let camp = &camps[i % camps.len()];
            let mut sr = camp.r;
            let mut sc = camp.c;
            for _ in 0..12 {
                let tr = camp.r + rng.range_i32(-7, 8);
                let tc = camp.c + rng.range_i32(-7, 8);
                if grid.is_passable(tr, tc) {
                    sr = tr;
                    sc = tc;
                    break;
                }
            }
            // Everyone is named by the deterministic syllable generator,
            // flavoured by the camp's clan faction; a collision with an
            // already-founded human earns a roman-numeral serial.
            let faction_idx = camp.id % CLAN_FACTIONS.len();
            let mut name = names::generate_name(&mut rng, faction_idx);
            while humans.names.contains(&name) {
                let serial = humans.name_serials[faction_idx];
                humans.name_serials[faction_idx] += 1;
                name = format!("{name} {}", roman_numeral(serial + 1));
            }
            let story = culture.stories[camp.id % culture.stories.len()].clone();
            humans.spawn(
                &mut rng,
                name,
                sr,
                sc,
                camp.id,
                camp.id % CLAN_FACTIONS.len(),
                None,
                story,
            );
        }

        // Pre-seed intra-camp trust bonds
        for i in 0..humans.len() {
            for j in (i + 1)..humans.len() {
                if humans.camp_id[i] == humans.camp_id[j] {
                    let id_i = humans.ids[i];
                    let id_j = humans.ids[j];
                    humans.ensure_bond(i, id_j, false);
                    humans.ensure_bond(j, id_i, false);
                }
            }
        }

        // Spawn 36 wild fauna (aurochs & golden honeybees)
        let mut fauna = WildFauna::default();
        for i in 0..36 {
            let mut fr = rng.range_i32(40, ROWS as i32 - 40);
            let mut fc = rng.range_i32(40, COLS as i32 - 40);
            if !grid.is_passable(fr, fc) {
                let fallback = &camps[i % camps.len()];
                fr = fallback.r + 12;
                fc = fallback.c + 12;
            }
            fauna.ids.push((i + 1) as u32);
            fauna.kind.push(if i % 3 == 0 {
                FaunaKind::Bee
            } else {
                FaunaKind::Aurochs
            });
            fauna.r.push(fr);
            fauna.c.push(fc);
        }

        let mut sim = Self {
            day: 1,
            hour: 6,
            rng,
            grid,
            camps: camps.clone(),
            humans,
            fauna,
            discovery: DiscoveryState::default(),
            culture,
            world_history: Vec::new(),
            camp_collapse: vec![None; camp_count],
            starvation_hours: vec![0; camp_count],
            depletion_hours: vec![0; camp_count],
            deaths: Vec::new(),
            whisper_budget: WHISPERS_PER_DAY,
            whisper_log: Vec::new(),
            kin_reunions: Vec::new(),
            organized_faith: vec![false; camp_count],
            warned_hours: vec![0; camp_count],
            flood_active: false,
            flood_start_day: 0,
            flood_next_day: FLOOD_FIRST_DAY,
            prophecies: Vec::new(),
            floods: Vec::new(),
            camp_governance: (0..camp_count)
                .map(|_| CampGovernance {
                    form: GovernanceForm::HouseholdAutonomy,
                    legitimacy: 60.0,
                    holder: None,
                    crisis_hours: 0,
                    reformed: false,
                })
                .collect(),
            governance_history: Vec::new(),
            camp_stress: vec![CampStress::default(); camp_count],
        };
        sim.evaluate_leadership_and_faith();
        sim.evaluate_governance();
        sim
    }

    /// Spend one whisper from the daily budget (card 5). Returns false when
    /// the budget is spent or the target is invalid — a whisper nudges,
    /// it never forces anything into existence.
    pub fn apply_whisper(&mut self, kind: WhisperKind, a: u32, b: u32) -> bool {
        if self.whisper_budget == 0 {
            return false;
        }
        let Some(ia) = self.humans.index_of(a) else {
            return false;
        };
        // The god is unseen until believed: a whisper reaches a camp only
        // through the seer of a camp with organized religion. Before a camp
        // is organized, the god is silent everywhere (goals.md "Player role").
        let camp = self.humans.camp_id[ia];
        match kind {
            WhisperKind::Prophecy { camp: warned } => {
                // Only the camp's own seer can carry the warning.
                if warned != camp || self.seer_of(camp) != Some(a) {
                    return false;
                }
            }
            _ => {
                if self.seer_of(camp).is_none() {
                    return false;
                }
            }
        }
        match kind {
            WhisperKind::SteadyCounsel => {
                let camp = self.humans.camp_id[ia];
                if camp >= self.camp_governance.len() {
                    return false;
                }
                self.camp_governance[camp].legitimacy =
                    (self.camp_governance[camp].legitimacy + WHISPER_MAGNITUDE).clamp(0.0, 100.0);
            }
            WhisperKind::EncourageKinship => {
                let Some(ib) = self.humans.index_of(b) else {
                    return false;
                };
                let Some(bond) = self.humans.bonds[ia].get_mut(&self.humans.ids[ib]) else {
                    return false;
                };
                bond.trust = (bond.trust + WHISPER_MAGNITUDE).clamp(0.0, 100.0);
                bond.affinity = (bond.affinity + WHISPER_MAGNITUDE).clamp(0.0, 100.0);
            }
            WhisperKind::QuietHonor => {
                self.humans.reputation[ia] =
                    (self.humans.reputation[ia] as u32 + WHISPER_MAGNITUDE as u32).min(100) as u8;
            }
            WhisperKind::Prophecy { camp } => {
                // The warning lands: the seer hears the god and the camp
                // prepares — the Noah pattern (warnings, not wonders).
                self.warned_hours[camp] = FLOOD_WARNING_HOURS;
                self.prophecies.push(CampProphecy {
                    day: self.day,
                    hour: self.hour,
                    camp,
                    seer_id: a,
                    flood_day: self.flood_next_day,
                });
            }
        }
        self.whisper_budget -= 1;
        self.whisper_log.push(WhisperLog {
            day: self.day,
            hour: self.hour,
            kind,
            target_a: a,
            target_b: b,
        });
        true
    }

    /// Executes one full deterministic hourly simulation tick across 6 explicit stages.
    pub fn step_hour(&mut self) {
        self.hour += 1;
        if self.hour >= 24 {
            self.hour = 0;
            self.day += 1;
            self.whisper_budget = WHISPERS_PER_DAY;
            if self.day.is_multiple_of(30) {
                for i in 0..self.humans.len() {
                    self.humans.age_years[i] += 1;
                    // Fixed lifespan cap drawn at spawn: once a human reaches
                    // it they die of old age, freeing a slot under the
                    // population cap so births can resume (generational
                    // turnover — millennia-scale runs need it).
                    if self.humans.alive[i] && self.humans.age_years[i] >= self.humans.max_age[i] {
                        self.humans.alive[i] = false;
                        self.humans.health[i] = 0.0;
                        self.clear_spouse_refs(self.humans.ids[i]);
                        self.deaths.push(DeathEntry {
                            day: self.day,
                            hour: self.hour,
                            id: self.humans.ids[i],
                            camp_id: self.humans.camp_id[i],
                            cause: DeathCause::OldAge,
                        });
                    }
                }
            }

            // Periodic floods: the god's warning system has something to warn
            // about. The flood is the world's disaster, not the god's tool —
            // only a prophetic warning (the Noah pattern) prepares a camp.
            if self.day >= self.flood_next_day {
                self.spawn_flood();
                self.flood_next_day = self.day + FLOOD_INTERVAL_DAYS;
            }
            // Daily faith: hardship feeds piety, plenty erodes it, and
            // organized camps gain seers the god can speak through.
            self.evaluate_faith();
        }

        // Stage 1: Atmosphere & Hydrology (parallel over 201,600 cells)
        self.grid.step_atmosphere(self.hour);

        // Stage 2: Movement & 8x8 Sub-Cell Path Wear
        self.stage_movement_and_paths();

        // Stage 3: Embodied Physiology & Sustenance
        self.stage_physiology();

        // Stage 4: Discovery, Gathering, Crafting & Spaced Village Construction
        self.stage_work_and_construction();

        // Stage 5: Social Memory, Barter, Lore, Courtship & Childbirth
        self.stage_social_and_kinship();

        // Stage 5b: Genealogy — long-lost kin recognise each other in passing.
        self.check_kin_recognition();

        // Stage 6: Fauna, Faith, Governance & Historical Era Evaluation
        self.fauna.step_all(&mut self.rng, &self.grid);
        self.evaluate_leadership_and_faith();
        self.evaluate_stressors();
        self.evaluate_governance();
        self.culture.evaluate_era(
            &self.discovery,
            self.humans.len(),
            self.grid.stone_road_count,
        );

        self.evaluate_collapse();

        // Stage 7: Ruins decay — collapsed-camp remnants fade over time.
        self.grid.decay_ruins();

        // Stage 8: Memory decay (card 4) — culture and recipe knowledge fade
        // over years; forgotten entries are kept as provenance.
        self.culture.decay_legacy(1);
        self.discovery.decay_knowledge(1);
    }

    fn stage_movement_and_paths(&mut self) {
        let has_stone = self.discovery.has_resource(ResourceKind::Stone);
        for i in 0..self.humans.len() {
            // The dead stay dead: corpses keep their last target and would
            // otherwise shuffle toward it every hour.
            if !self.humans.alive[i] {
                continue;
            }
            let speed_mult = self
                .grid
                .road_speed_multiplier(self.humans.r[i], self.humans.c[i]);
            let warmth = self.humans.warmth[i];
            let hydration = self.humans.hydration[i];
            let kcal = self.humans.kcal[i];
            let mut steps = if speed_mult > 1.3 && self.rng.f32() < 0.45 {
                2
            } else {
                1
            };
            if warmth < 40.0 || hydration < 45.0 || kcal < 1000.0 {
                steps = steps.min(1);
            }

            for _ in 0..steps {
                let dr = (self.humans.target_r[i] - self.humans.r[i]).signum();
                let dc = (self.humans.target_c[i] - self.humans.c[i]).signum();
                // Diagonal-first, then the two orthogonal steps, then a rotated
                // sidestep. Diagonal-only greedy movement pins humans against
                // impassable bands (rivers, rock slopes) forever: they starve
                // at the bank with a food target one cell beyond it.
                // Rotation derived from the human's own state, NOT the global
                // RNG: drawing here would shift the tick-to-tick RNG stream and
                // change road-sprint rolls for every human after this one.
                let rot =
                    ((i as i32 + self.humans.r[i] + self.humans.c[i]) % 4).rem_euclid(4) as usize;
                let sidesteps = [(1i32, 0i32), (0, 1), (-1, 0), (0, -1)];
                let candidates: [(i32, i32); 7] = [
                    (dr, dc),
                    (dr, 0),
                    (0, dc),
                    sidesteps[rot],
                    sidesteps[(rot + 1) % 4],
                    sidesteps[(rot + 2) % 4],
                    sidesteps[(rot + 3) % 4],
                ];
                for &(sr, sc) in &candidates {
                    if sr == 0 && sc == 0 {
                        continue;
                    }
                    let nr = self.humans.r[i] + sr;
                    let nc = self.humans.c[i] + sc;
                    if self.grid.is_passable(nr, nc) {
                        self.humans.r[i] = nr;
                        self.humans.c[i] = nc;
                        self.humans.sub_x[i] =
                            ((self.humans.sub_x[i] as i8 + sc as i8 + 8) & 7) as u8;
                        self.humans.sub_y[i] =
                            ((self.humans.sub_y[i] as i8 + sr as i8 + 8) & 7) as u8;
                        self.grid.record_step(
                            nr,
                            nc,
                            self.humans.sub_x[i],
                            self.humans.sub_y[i],
                            has_stone,
                        );
                        break;
                    }
                }
            }
        }
    }

    /// Warmth bonus from camp buildings within one cell: a shelter blocks most
    /// of the chill, a hearth roughly half as much. Structures must matter —
    /// otherwise every camp freezes beside its own hearth, and the warmth gate
    /// (>= 40 for births/marriage) blocks reproduction forever.
    fn shelter_warmth(&self, i: usize) -> f32 {
        let mut best: f32 = 0.0;
        let r = self.humans.r[i];
        let c = self.humans.c[i];
        for dr in -1..=1 {
            for dc in -1..=1 {
                let rr = r + dr;
                let cc = c + dc;
                if rr < 0 || cc < 0 || rr >= ROWS as i32 || cc >= COLS as i32 {
                    continue;
                }
                let sid = self.grid.structure_grid[WorldGrid::idx(rr, cc)];
                if sid < 0 {
                    continue;
                }
                let bonus = match self.grid.structures[sid as usize].kind {
                    StructureKind::Shelter => 7.0,
                    StructureKind::Hearth => 3.5,
                    StructureKind::Kiln => 2.0,
                    _ => 0.0,
                };
                best = best.max(bonus);
            }
        }
        best
    }

    fn stage_physiology(&mut self) {
        for i in 0..self.humans.len() {
            // Corpses do not metabolise.
            if !self.humans.alive[i] {
                continue;
            }
            let idx = WorldGrid::idx(self.humans.r[i], self.humans.c[i]);
            let slope_cost = 1.0 + self.grid.slope_deg[idx] * 0.035;

            self.humans.kcal[i] = (self.humans.kcal[i] - 18.0 * slope_cost).clamp(300.0, 2400.0);
            let pottery_mult = if self.humans.gear[i].pottery {
                0.7
            } else {
                1.0
            };
            self.humans.hydration[i] =
                (self.humans.hydration[i] - 2.4 * slope_cost * pottery_mult).clamp(0.0, 100.0);

            let eff_temp = self.grid.effective_temp[idx];
            let cloak_bonus = if self.humans.gear[i].cloak { 6.5 } else { 0.0 };
            let shelter_bonus = self.shelter_warmth(i);
            if eff_temp + cloak_bonus + shelter_bonus < 10.0 {
                let chill = (10.0 - (eff_temp + cloak_bonus + shelter_bonus)) * 0.45;
                self.humans.warmth[i] = (self.humans.warmth[i] - chill).clamp(10.0, 100.0);
            } else {
                self.humans.warmth[i] = (self.humans.warmth[i] + 2.5).clamp(10.0, 100.0);
            }

            if self.humans.kcal[i] < 1200.0 && self.humans.inv[i].food > 0 {
                self.humans.inv[i].food -= 1;
                self.humans.kcal[i] = (self.humans.kcal[i] + 620.0).clamp(0.0, 2400.0);
            }
            if self.grid.moisture[idx] > 0.68 && self.humans.hydration[i] < 85.0 {
                self.humans.hydration[i] = (self.humans.hydration[i] + 32.0).clamp(0.0, 100.0);
            }
            // Starvation: health drains while kcal is critically low, and the
            // human dies once health reaches 0. Only living humans die, so a
            // death is never recorded twice.
            if self.humans.kcal[i] < 800.0 {
                self.humans.health[i] -= 1.5;
            } else if self.humans.kcal[i] >= 1200.0 && self.humans.warmth[i] >= 40.0 {
                // Recovery: a well-fed, warm human heals. Without this, one
                // acute famine episode (a long foraging walk, a birth cost)
                // chips health permanently and kills days after the famine
                // ends — every camp then starves with full bellies.
                self.humans.health[i] = (self.humans.health[i] + 0.35).min(100.0);
            }
            if self.humans.health[i] <= 0.0 && self.humans.alive[i] {
                self.humans.alive[i] = false;
                self.humans.health[i] = 0.0;
                self.clear_spouse_refs(self.humans.ids[i]);
                self.deaths.push(DeathEntry {
                    day: self.day,
                    hour: self.hour,
                    id: self.humans.ids[i],
                    camp_id: self.humans.camp_id[i],
                    cause: DeathCause::Starvation,
                });
            }
        }
    }

    fn stage_work_and_construction(&mut self) {
        for i in 0..self.humans.len() {
            // Corpses do not discover, harvest or build.
            if !self.humans.alive[i] {
                continue;
            }
            let camp_id = self.humans.camp_id[i];
            // Collapsed camps are inert: skip discovery, building & harvest.
            if self.camp_collapse[camp_id].is_some() {
                continue;
            }

            // The god's flood: foraging stops in drowned camps unless the
            // prophetic warning reached the seer — the warned camp shelters
            // and rations, the rest wade.
            if self.flood_active && self.warned_hours.get(camp_id).is_none_or(|&h| h == 0) {
                self.humans.action[i] = ActionKind::Foraging;
                continue;
            }
            let r = self.humans.r[i];
            let c = self.humans.c[i];
            let arrived = (r - self.humans.target_r[i]).abs() <= 1
                && (c - self.humans.target_c[i]).abs() <= 1;

            if arrived {
                let idx = WorldGrid::idx(r, c);
                self.attempt_discovery(i, idx);

                // Warmth/hydration/kcal gate work rate; metal adds +10%.
                let warmth = self.humans.warmth[i];
                let hydration = self.humans.hydration[i];
                let kcal = self.humans.kcal[i];
                let mut work_factor = 1.0_f32;
                if warmth < 40.0 {
                    work_factor *= 0.5;
                }
                if hydration < 45.0 {
                    work_factor *= 0.7;
                }
                if kcal < 1000.0 {
                    work_factor *= 0.5;
                }
                if self.humans.gear[i].metal {
                    work_factor = (work_factor * 1.1).min(1.0);
                }

                if self.rng.f32() < work_factor {
                    if self.humans.action[i] == ActionKind::BuildingVillage {
                        let bps = self.discovery.available_blueprints();
                        let chosen = if bps.is_empty() {
                            StructureKind::Hearth
                        } else {
                            bps[self.rng.range_usize(0, bps.len())]
                        };
                        let camp_id = self.humans.camp_id[i];
                        let builder = self.humans.names[i].clone();
                        if let Some(struct_id) =
                            self.grid.place_structure(chosen, r, c, camp_id, &builder)
                        {
                            let inv = &mut self.humans.inv[i];
                            inv.timber = inv.timber.saturating_sub(1);
                            inv.reed = inv.reed.saturating_sub(1);
                            inv.clay = inv.clay.saturating_sub(1);
                            if self.humans.home_structure_id[i].is_none()
                                && matches!(chosen, StructureKind::Shelter | StructureKind::Hearth)
                            {
                                self.humans.home_structure_id[i] = Some(struct_id);
                            }
                        }
                    } else {
                        // Harvest local resources & craft gear
                        let inv = &mut self.humans.inv[i];
                        let mut gathered_timber = false;
                        let mut gathered_reed = false;
                        let mut gathered_clay = false;
                        if self.grid.timber[idx] > 0.25 {
                            inv.timber = (inv.timber + 1).min(5);
                            inv.food = (inv.food + 1).min(5);
                            gathered_timber = true;
                        }
                        if self.discovery.has_resource(ResourceKind::Reed)
                            && self.grid.reed[idx] > 0.22
                        {
                            inv.reed = (inv.reed + 1).min(5);
                            gathered_reed = true;
                        }
                        if self.discovery.has_resource(ResourceKind::Clay)
                            && self.grid.clay[idx] > 0.22
                        {
                            inv.clay = (inv.clay + 1).min(5);
                            gathered_clay = true;
                        }
                        if self.discovery.has_resource(ResourceKind::Stone)
                            && self.grid.stone[idx] > 0.22
                        {
                            inv.stone = (inv.stone + 1).min(5);
                        }

                        // Tool gear: +1 to each resource gathered this tick.
                        if self.humans.gear[i].tool {
                            if gathered_timber {
                                inv.timber = (inv.timber + 1).min(5);
                            }
                            if gathered_reed {
                                inv.reed = (inv.reed + 1).min(5);
                            }
                            if gathered_clay {
                                inv.clay = (inv.clay + 1).min(5);
                            }
                        }

                        let gear = &mut self.humans.gear[i];
                        // Practice restores memory: attempting a recipe that
                        // knowledge fade (card 4) forgot re-learns it, so a
                        // forgotten tech can come back through use instead of
                        // being lost forever.
                        if !gear.tool && inv.stone >= 1 {
                            if self.discovery.has_recipe(RecipeKind::FlintBlade) {
                                inv.stone -= 1;
                                gear.tool = true;
                            } else if self.rng.f32() < 0.02 {
                                self.discovery.unlock_recipe(RecipeKind::FlintBlade);
                                inv.stone -= 1;
                                gear.tool = true;
                            }
                        }
                        if !gear.cloak && inv.reed >= 1 {
                            if self.discovery.has_recipe(RecipeKind::ReedCloak) {
                                inv.reed -= 1;
                                gear.cloak = true;
                            } else if self.rng.f32() < 0.02 {
                                self.discovery.unlock_recipe(RecipeKind::ReedCloak);
                                inv.reed -= 1;
                                gear.cloak = true;
                            }
                        }
                        if !gear.pottery && inv.clay >= 1 {
                            if self.discovery.has_recipe(RecipeKind::ClayAmphora) {
                                inv.clay -= 1;
                                gear.pottery = true;
                            } else if self.rng.f32() < 0.02 {
                                self.discovery.unlock_recipe(RecipeKind::ClayAmphora);
                                inv.clay -= 1;
                                gear.pottery = true;
                            }
                        }
                        if !gear.metal && inv.stone >= 2 {
                            if self.discovery.has_recipe(RecipeKind::BronzeAdze) {
                                inv.stone -= 2;
                                gear.metal = true;
                            } else if self.rng.f32() < 0.02 {
                                self.discovery.unlock_recipe(RecipeKind::BronzeAdze);
                                inv.stone -= 2;
                                gear.metal = true;
                            }
                        }
                    }
                }
            }

            self.choose_next_action(i);
        }
    }

    fn attempt_discovery(&mut self, human_idx: usize, cell_idx: usize) {
        let perceptive_chance = 0.03 + (self.humans.iq[human_idx].p - 90) as f32 * 0.0012;
        if self.rng.f32() > perceptive_chance {
            return;
        }
        if !self.discovery.has_resource(ResourceKind::Reed) && self.grid.reed[cell_idx] > 0.25 {
            self.discovery.unlock_resource(ResourceKind::Reed);
            self.discovery.unlock_recipe(RecipeKind::ReedCloak);
            return;
        }
        if !self.discovery.has_resource(ResourceKind::Clay) && self.grid.clay[cell_idx] > 0.25 {
            self.discovery.unlock_resource(ResourceKind::Clay);
            self.discovery.unlock_recipe(RecipeKind::ClayAmphora);
            self.discovery.unlock_blueprint(StructureKind::Cistern);
            return;
        }
        if !self.discovery.has_resource(ResourceKind::Stone) && self.grid.stone[cell_idx] > 0.25 {
            self.discovery.unlock_resource(ResourceKind::Stone);
            self.discovery
                .unlock_blueprint(StructureKind::StandingStone);
            return;
        }
        if self.discovery.discovered_resource_count() >= 4
            && !self.discovery.has_blueprint(StructureKind::MilletPlot)
        {
            self.discovery.unlock_blueprint(StructureKind::MilletPlot);
            return;
        }
        if self.discovery.discovered_resource_count() == 5
            && !self.discovery.has_blueprint(StructureKind::Kiln)
        {
            self.discovery.unlock_blueprint(StructureKind::Kiln);
            self.discovery.unlock_recipe(RecipeKind::BronzeAdze);
            return;
        }
        if self.discovery.has_blueprint(StructureKind::Kiln)
            && !self.discovery.has_recipe(RecipeKind::IronSickle)
        {
            self.discovery.unlock_recipe(RecipeKind::IronSickle);
        }
    }

    fn choose_next_action(&mut self, i: usize) {
        let camp_id = self.humans.camp_id[i];
        // Collapsed camps are inert: no movement, no harvest.
        if self.camp_collapse[camp_id].is_some() {
            self.humans.target_r[i] = self.humans.r[i];
            self.humans.target_c[i] = self.humans.c[i];
            return;
        }
        let camp = &self.camps[camp_id];
        let (camp_r, camp_c) = (camp.r, camp.c);

        if self.humans.hydration[i] < 45.0 {
            // Keep an existing water target while walking: re-rolling a random
            // target every hour turns the trip into a random walk that never
            // converges, and dehydration death spirals follow.
            let keep = self
                .grid
                .is_passable(self.humans.target_r[i], self.humans.target_c[i])
                && self.water_target_still_good(self.humans.target_r[i], self.humans.target_c[i]);
            if !keep {
                let (tr, tc) = self.pick_nearby_target(camp_r, camp_c, 18, |g, idx| {
                    g.freshwater[idx] > 0.2 || g.moisture[idx] > 0.65
                });
                self.humans.target_r[i] = tr;
                self.humans.target_c[i] = tc;
            }
            // Re-assert the errand label: social stages (Quarrelling,
            // WeddedMate) overwrite action between selections, so the
            // commitment must not key off the label.
            self.humans.action[i] = ActionKind::SeekingWater;
            return;
        }

        if self.humans.kcal[i] < 1150.0 && self.humans.inv[i].food == 0 {
            // Same rule for food: walk to the committed timber cell instead of
            // re-rolling one every hour. The hunger budget (18 kcal/hr basal,
            // health drain below 800) only covers a converging walk.
            let keep = self
                .grid
                .is_passable(self.humans.target_r[i], self.humans.target_c[i])
                && self.timber_target_still_good(self.humans.target_r[i], self.humans.target_c[i]);
            if !keep {
                // Timber only: reed marshes yield no food, so a hungry human
                // sent to a reed cell stands there starving with an empty pack.
                let (tr, tc) =
                    self.pick_nearby_target(camp_r, camp_c, 16, |g, idx| g.timber[idx] > 0.35);
                self.humans.target_r[i] = tr;
                self.humans.target_c[i] = tc;
            }
            // Re-assert the errand label (see SeekingWater above): hunger
            // outranks the social interlude, and an arrived-but-not-yet-fed
            // human keeps walking into the harvest roll instead of wandering
            // off mid-trip.
            self.humans.action[i] = ActionKind::Foraging;
            return;
        }

        let inv = self.humans.inv[i];
        let total_mats = inv.timber as u16 + inv.reed as u16 + inv.clay as u16 + inv.stone as u16;
        if total_mats >= 3 && self.rng.f32() < 0.22 {
            let cand_r = (camp_r + self.rng.range_i32(-11, 12)).clamp(4, ROWS as i32 - 5);
            let cand_c = (camp_c + self.rng.range_i32(-11, 12)).clamp(4, COLS as i32 - 5);
            if self.grid.can_place_structure_at(cand_r, cand_c, camp_id) {
                self.humans.action[i] = ActionKind::BuildingVillage;
                self.humans.target_r[i] = cand_r;
                self.humans.target_c[i] = cand_c;
                return;
            }
        }

        if self.rng.f32() < 0.35 {
            self.humans.action[i] = ActionKind::ClanExchange;
            self.humans.target_r[i] =
                (camp_r + self.rng.range_i32(-6, 7)).clamp(3, ROWS as i32 - 4);
            self.humans.target_c[i] =
                (camp_c + self.rng.range_i32(-6, 7)).clamp(3, COLS as i32 - 4);
        } else {
            self.humans.action[i] = ActionKind::Gathering;
            self.humans.target_r[i] =
                (camp_r + self.rng.range_i32(-12, 13)).clamp(3, ROWS as i32 - 4);
            self.humans.target_c[i] =
                (camp_c + self.rng.range_i32(-12, 13)).clamp(3, COLS as i32 - 4);
        }
    }

    /// Widow the dead: clear spouse references pointing at `dead_id` so the
    /// survivor can court again. Without this a widowed human keeps the dead
    /// spouse's id forever, the courtship gate (`spouse_id.is_none()`) never
    /// reopens, and the birth rate collapses whenever old age takes a spouse.
    fn clear_spouse_refs(&mut self, dead_id: u32) {
        for j in 0..self.humans.len() {
            if self.humans.spouse_id[j] == Some(dead_id) {
                self.humans.spouse_id[j] = None;
            }
        }
    }

    fn timber_target_still_good(&self, r: i32, c: i32) -> bool {
        self.grid.timber[WorldGrid::idx(r, c)] > 0.35
    }

    fn water_target_still_good(&self, r: i32, c: i32) -> bool {
        let idx = WorldGrid::idx(r, c);
        self.grid.freshwater[idx] > 0.2 || self.grid.moisture[idx] > 0.65
    }

    fn pick_nearby_target<F>(
        &mut self,
        origin_r: i32,
        origin_c: i32,
        radius: i32,
        predicate: F,
    ) -> (i32, i32)
    where
        F: Fn(&WorldGrid, usize) -> bool,
    {
        for _ in 0..14 {
            let rr = (origin_r + self.rng.range_i32(-radius, radius + 1)).clamp(3, ROWS as i32 - 4);
            let cc = (origin_c + self.rng.range_i32(-radius, radius + 1)).clamp(3, COLS as i32 - 4);
            if self.grid.is_passable(rr, cc) && predicate(&self.grid, WorldGrid::idx(rr, cc)) {
                return (rr, cc);
            }
        }
        (origin_r, origin_c)
    }

    fn stage_social_and_kinship(&mut self) {
        let initial_len = self.humans.len();
        let mut pending_births: Vec<(usize, usize)> = Vec::new();

        for a in 0..initial_len {
            // Corpses do not socialise: no quarrels, courtship, marriage or
            // childbirth with the dead.
            if !self.humans.alive[a] {
                continue;
            }
            let r_a = self.humans.r[a];
            let c_a = self.humans.c[a];
            let id_a = self.humans.ids[a];

            // Spouse priority: a human whose spouse is within social range
            // spends the hour with them. The plain first-neighbour rule below
            // picks the *lowest-index* human in range, and spouses (born later,
            // so higher-index) were almost never that peer — the childbirth
            // check never fired for co-located couples and the population
            // slowly aged out (births < deaths from ~year 22 on seed 42).
            let mut peer_idx = None;
            if let Some(sid) = self.humans.spouse_id[a] {
                if let Some(j) = self.humans.index_of(sid) {
                    if j != a
                        && self.humans.alive[j]
                        && (self.humans.r[j] - r_a).abs() <= 3
                        && (self.humans.c[j] - c_a).abs() <= 3
                    {
                        peer_idx = Some(j);
                    }
                }
            }
            if peer_idx.is_none() {
                for b in 0..initial_len {
                    if a != b
                        && self.humans.alive[b]
                        && (self.humans.r[b] - r_a).abs() <= 3
                        && (self.humans.c[b] - c_a).abs() <= 3
                    {
                        peer_idx = Some(b);
                        break;
                    }
                }
            }
            let Some(b) = peer_idx else { continue };
            let id_b = self.humans.ids[b];

            self.humans.ensure_bond(a, id_b, false);
            self.humans.ensure_bond(b, id_a, false);

            let is_kin = self.humans.bonds[a][&id_b].kin;
            let is_spouse = self.humans.spouse_id[a] == Some(id_b);

            let sin_pressure = (self.humans.morals[a].get(MoralAxis::Wrath)
                + self.humans.morals[a].get(MoralAxis::Envy)
                + self.humans.morals[a].get(MoralAxis::Pride)
                + self.humans.morals[b].get(MoralAxis::Wrath)
                + self.humans.morals[b].get(MoralAxis::Envy)
                + self.humans.morals[b].get(MoralAxis::Pride))
                as f32
                / 6.0;

            let camp_a = self.humans.camp_id[a];
            let camp_b = self.humans.camp_id[b];
            let camp_rel = self.culture.camp_relation(camp_a, camp_b);
            let quarrel_chance = (0.08
                + if sin_pressure > 15.0 {
                    (sin_pressure - 15.0) * 0.004
                } else {
                    0.0
                }
                + if camp_rel < 45.0 { 0.14 } else { 0.0 })
            .clamp(0.04, 0.45);

            if !is_kin && !is_spouse && self.rng.f32() < quarrel_chance {
                for (u, peer_id) in [(a, id_b), (b, id_a)] {
                    if let Some(bond) = self.humans.bonds[u].get_mut(&peer_id) {
                        bond.trust = (bond.trust - 16.0).clamp(0.0, 100.0);
                        bond.affinity = (bond.affinity - 14.0).clamp(0.0, 100.0);
                        if bond.trust < 34.0 {
                            bond.rival = true;
                        }
                    }
                    self.humans.reputation[u] = self.humans.reputation[u].saturating_sub(3);
                    self.humans.action[u] = ActionKind::Quarrelling;
                }
                self.culture.adjust_camp_relation(camp_a, camp_b, -5.0);
                self.culture.quarrels += 1;
                continue;
            }

            // Cooperative Exchange, Barter & Cultural Sharing
            let faith_mult = if self.humans.faith[a] == self.humans.faith[b] {
                1.25
            } else {
                0.85
            };
            for (u, peer_id) in [(a, id_b), (b, id_a)] {
                if let Some(bond) = self.humans.bonds[u].get_mut(&peer_id) {
                    bond.trust = (bond.trust + 7.0 * faith_mult).clamp(0.0, 100.0);
                    bond.affinity = (bond.affinity + 6.0 * faith_mult).clamp(0.0, 100.0);
                    if bond.trust >= 42.0 {
                        bond.rival = false;
                    }
                }
            }

            // Barter surplus resources
            let mut traded = false;
            if self.humans.inv[a].timber >= 2 && self.humans.inv[b].timber == 0 {
                self.humans.inv[a].timber -= 1;
                self.humans.inv[b].timber += 1;
                traded = true;
            } else if self.humans.inv[a].reed >= 2 && self.humans.inv[b].reed == 0 {
                self.humans.inv[a].reed -= 1;
                self.humans.inv[b].reed += 1;
                traded = true;
            } else if self.humans.inv[a].clay >= 2 && self.humans.inv[b].clay == 0 {
                self.humans.inv[a].clay -= 1;
                self.humans.inv[b].clay += 1;
                traded = true;
            } else if self.humans.inv[a].stone >= 2 && self.humans.inv[b].stone == 0 {
                self.humans.inv[a].stone -= 1;
                self.humans.inv[b].stone += 1;
                traded = true;
            }
            if traded {
                if let Some(ba) = self.humans.bonds[a].get_mut(&id_b) {
                    ba.barter_count = ba.barter_count.saturating_add(1);
                }
                if let Some(bb) = self.humans.bonds[b].get_mut(&id_a) {
                    bb.barter_count = bb.barter_count.saturating_add(1);
                }
                self.humans.morals[a].adjust(MoralAxis::Greed, -4);
            }

            // Share or compose oral lore
            if !self.humans.lore[a].is_empty() && self.humans.lore[b].len() < 8 {
                let s_idx = self.rng.range_usize(0, self.humans.lore[a].len());
                let story = self.humans.lore[a][s_idx].clone();
                if !self.humans.lore[b].contains(&story) {
                    self.humans.lore[b].push(story);
                }
            } else if self.rng.f32() < 0.08 {
                let author = self.humans.names[a].clone();
                if let Some(story) = self.culture.compose_story(&author) {
                    if !self.humans.lore[a].contains(&story) {
                        self.humans.lore[a].push(story);
                    }
                }
            }

            self.culture.adjust_camp_relation(camp_a, camp_b, 2.0);
            self.humans.morals[a].adjust(MoralAxis::Envy, -3);
            self.humans.morals[b].adjust(MoralAxis::Envy, -3);

            // Courtship & Marriage
            let trust_ab = self.humans.bonds[a][&id_b].trust;
            let trust_ba = self.humans.bonds[b][&id_a].trust;
            if self.humans.spouse_id[a].is_none()
                && self.humans.spouse_id[b].is_none()
                && !is_kin
                && self.humans.age_years[a] >= 18
                && self.humans.age_years[b] >= 18
                && self.humans.warmth[a] >= 40.0
                && self.humans.warmth[b] >= 40.0
                && trust_ab >= 76.0
                && trust_ba >= 76.0
            {
                self.humans.spouse_id[a] = Some(id_b);
                self.humans.spouse_id[b] = Some(id_a);
                if let Some(ba) = self.humans.bonds[a].get_mut(&id_b) {
                    ba.kin = true;
                }
                if let Some(bb) = self.humans.bonds[b].get_mut(&id_a) {
                    bb.kin = true;
                }
                if self.humans.home_structure_id[a].is_some()
                    && self.humans.home_structure_id[b].is_none()
                {
                    self.humans.home_structure_id[b] = self.humans.home_structure_id[a];
                } else if self.humans.home_structure_id[b].is_some()
                    && self.humans.home_structure_id[a].is_none()
                {
                    self.humans.home_structure_id[a] = self.humans.home_structure_id[b];
                }
                self.culture.marriages += 1;
                self.humans.action[a] = ActionKind::WeddedMate;
                self.humans.action[b] = ActionKind::WeddedMate;
                continue;
            }

            // Childbirth check for married couples. `a < b` de-duplicates:
            // with spouse-priority both spouses pair with each other every
            // co-located hour, so both would push the same conception — only
            // the lower-index side records it, once per hour.
            if self.humans.spouse_id[a] == Some(id_b)
                && a < b
                && (18..=46).contains(&self.humans.age_years[a])
                && self.humans.kcal[a] > 1100.0
                && self.humans.kcal[b] > 1100.0
                && self.humans.warmth[a] >= 40.0
                && self.humans.warmth[b] >= 40.0
                && (self.humans.living() + pending_births.len()) < 84
                && self.rng.f32() < 0.06
            {
                pending_births.push((a, b));
                // Childbirth costs energy, but never below the starvation
                // line: a birth must not be a death sentence for the parents.
                // A camp struck by flood without the god's warning cannot
                // ration — its mothers lose more of the reserve.
                let birth_floor = if self.flood_active
                    && self
                        .warned_hours
                        .get(self.humans.camp_id[a])
                        .is_none_or(|&h| h == 0)
                {
                    400.0
                } else {
                    900.0
                };
                self.humans.kcal[a] = (self.humans.kcal[a] - 260.0).max(birth_floor);
                self.humans.kcal[b] = (self.humans.kcal[b] - 220.0).max(birth_floor);
            }
        }

        // Spawn children after peer iteration so indices remain stable during loop
        for (pa, pb) in pending_births {
            // Everyone is named by the deterministic syllable generator,
            // flavoured by the clan faction; a collision with an existing
            // name earns a roman-numeral serial.
            let faction_idx = self.humans.faction_idx[pa];
            let mut name = names::generate_name(&mut self.rng, faction_idx);
            if self.humans.names.contains(&name) {
                let slot = faction_idx % self.humans.name_serials.len();
                let serial = self.humans.name_serials[slot];
                self.humans.name_serials[slot] += 1;
                name = format!("{name} {}", roman_numeral(serial + 3));
            }
            let r = self.humans.r[pa];
            let c = self.humans.c[pa];
            let camp_id = self.humans.camp_id[pa];
            let story = self.culture.stories[camp_id % self.culture.stories.len()].clone();

            let child_id = self.humans.spawn(
                &mut self.rng,
                name,
                r,
                c,
                camp_id,
                faction_idx,
                Some((pa, pb)),
                story,
            );
            let child_idx = self.humans.len() - 1;
            self.humans.births += 1;

            let id_pa = self.humans.ids[pa];
            let id_pb = self.humans.ids[pb];
            self.humans.children_ids[pa].push(child_id);
            self.humans.children_ids[pb].push(child_id);

            self.humans.ensure_bond(pa, child_id, true).kin = true;
            self.humans.ensure_bond(child_idx, id_pa, true).kin = true;
            self.humans.ensure_bond(pb, child_id, true).kin = true;
            self.humans.ensure_bond(child_idx, id_pb, true).kin = true;

            let siblings: Vec<u32> = self.humans.children_ids[pa]
                .iter()
                .copied()
                .filter(|&sid| sid != child_id)
                .collect();
            for sib_id in siblings {
                if let Some(sib_idx) = self.humans.index_of(sib_id) {
                    self.humans.ensure_bond(sib_idx, child_id, true).kin = true;
                    self.humans.ensure_bond(child_idx, sib_id, true).kin = true;
                }
            }
        }
    }

    pub fn evaluate_leadership_and_faith(&mut self) {
        if self.humans.is_empty() {
            return;
        }
        let mut piety_sum = 0_u32;
        let mut axis_sums = [0_i32; 9];
        let mut best_shaman_id = self.humans.ids[0];
        let mut best_shaman_score = -1.0_f32;
        let mut best_elder_id = self.humans.ids[0];
        let mut best_elder_score = -1.0_f32;

        for i in 0..self.humans.len() {
            // Only the living vote: a dead elder (age/rep scores favour the
            // aged) must not win the shaman or elder office, and corpses must
            // not drag the culture averages.
            if !self.humans.alive[i] {
                continue;
            }
            let p = self.humans.piety[i] as f32;
            let v = self.humans.iq[i].v as f32;
            let age = self.humans.age_years[i] as f32;
            let rep = self.humans.reputation[i] as f32;

            piety_sum += self.humans.piety[i] as u32;

            let shaman_score = p * 0.7 + v * 0.3;
            if shaman_score > best_shaman_score {
                best_shaman_score = shaman_score;
                best_shaman_id = self.humans.ids[i];
            }

            let elder_score = age * 0.5 + rep * 0.5 + v * 0.25;
            if elder_score > best_elder_score {
                best_elder_score = elder_score;
                best_elder_id = self.humans.ids[i];
            }

            for axis in MoralAxis::ALL {
                axis_sums[axis as usize] += self.humans.morals[i].get(axis) as i32;
            }
        }

        let n = self.humans.living().max(1) as i32;
        self.culture.shaman_id = Some(best_shaman_id);
        self.culture.elder_id = Some(best_elder_id);
        self.culture.mean_piety = (piety_sum as i32 / n) as u8;
        for (slot, sum) in self.culture.axis_averages.iter_mut().zip(axis_sums) {
            *slot = (sum / n) as i16;
        }
    }

    pub fn hold_sacred_rite(&mut self) {
        for i in 0..self.humans.len() {
            if !self.humans.alive[i] {
                continue;
            }
            self.humans.piety[i] = self.humans.piety[i].saturating_add(12).min(100);
            self.humans.morals[i].adjust(MoralAxis::Sacrilege, -14);
            self.humans.morals[i].adjust(MoralAxis::Wrath, -8);
            self.humans.reputation[i] = self.humans.reputation[i].saturating_add(4).min(100);
        }
        self.evaluate_leadership_and_faith();
    }

    pub fn hold_elder_council(&mut self) {
        let keys: Vec<(usize, usize)> = self.culture.camp_diplomacy.keys().copied().collect();
        for k in keys {
            if let Some(val) = self.culture.camp_diplomacy.get_mut(&k) {
                *val = (*val + 15.0).clamp(0.0, 100.0);
            }
        }
        for i in 0..self.humans.len() {
            if !self.humans.alive[i] {
                continue;
            }
            self.humans.morals[i].adjust(MoralAxis::Wrath, -12);
            self.humans.morals[i].adjust(MoralAxis::Pride, -10);
            for bond in self.humans.bonds[i].values_mut() {
                if bond.rival {
                    bond.trust = (bond.trust + 18.0).clamp(0.0, 100.0);
                    if bond.trust >= 40.0 {
                        bond.rival = false;
                    }
                }
            }
        }
        self.culture.adjust_camp_relation(0, 1, 0.0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// A human with no food, kcal pinned below the starvation threshold, and
    /// water access every hour should die of starvation (health drains at 1.5/hr
    /// below 800 kcal; ~67 hours to reach 0).
    #[test]
    fn human_dies_of_starvation() {
        let mut sim = Simulation::new(11);
        let idx = 0usize;
        sim.humans.inv[idx].food = 0;
        sim.humans.kcal[idx] = 350.0;
        sim.humans.warmth[idx] = 80.0;
        sim.humans.hydration[idx] = 80.0;
        sim.humans.age_years[idx] = 30;
        sim.humans.max_age[idx] = 70;
        for _ in 0..200 {
            if !sim.humans.alive[idx] {
                break;
            }
            sim.humans.hydration[idx] = 80.0; // human has access to water
            sim.stage_physiology();
        }
        assert!(
            !sim.humans.alive[idx],
            "human should have died of starvation"
        );
        assert!(
            sim.deaths
                .iter()
                .any(|d| d.id == sim.humans.ids[idx] && d.cause == DeathCause::Starvation),
            "death entry should record Starvation"
        );
    }

    /// Regression pin: mean IQ averages only the living. The SoA keeps
    /// corpses for index stability, so an unfiltered average would drift
    /// toward the dead as generations turn over.
    #[test]
    fn mean_iq_ignores_the_dead() {
        let mut sim = Simulation::new(13);
        // Give every human IQ 100 and kill half of them with a very high IQ.
        for i in 0..sim.humans.len() {
            sim.humans.iq[i].g = 100;
        }
        let all_living = sim.humans.mean_iq();
        assert_eq!(all_living, 100);

        for i in (0..sim.humans.len()).take(sim.humans.len() / 2) {
            sim.humans.alive[i] = false;
            sim.humans.iq[i].g = 400; // a corpse with an inflated IQ
        }
        // Living half still reads 100; the dead half is invisible.
        assert_eq!(sim.humans.mean_iq(), 100);
        // Kill everyone: fall back to the neutral default, not the corpse sum.
        for i in 0..sim.humans.len() {
            sim.humans.alive[i] = false;
        }
        assert_eq!(sim.humans.mean_iq(), 100);
    }

    /// Place human idx on a stone road cell, set its target 2 cells away in a
    /// passable direction, reset rng to a fixed seed (f32() = 0.3898 < 0.45),
    /// run the movement stage, and return (distance_moved_warm, distance_moved_cold).
    fn movement_pair(
        warm_warmth: f32,
        warm_hydration: f32,
        warm_kcal: f32,
        cold_warmth: f32,
        cold_hydration: f32,
        cold_kcal: f32,
    ) -> (i32, i32) {
        let mut warm = Simulation::new(11);
        let mut cold = Simulation::new(11);
        let idx = warm.humans.len() - 1;
        let r = warm.humans.r[idx];
        let c = warm.humans.c[idx];
        let target = find_passable_2away(&warm, r, c).expect("no passable cell 2 away");
        for sim in [&mut warm, &mut cold] {
            sim.grid.road_level[WorldGrid::idx(r, c)] = crate::grid::RoadLevel::StoneRoad;
            sim.humans.target_r[idx] = target.0;
            sim.humans.target_c[idx] = target.1;
            sim.rng = FastRng::new(7);
        }
        warm.humans.warmth[idx] = warm_warmth;
        warm.humans.hydration[idx] = warm_hydration;
        warm.humans.kcal[idx] = warm_kcal;
        cold.humans.warmth[idx] = cold_warmth;
        cold.humans.hydration[idx] = cold_hydration;
        cold.humans.kcal[idx] = cold_kcal;
        let (wr0, wc0) = (warm.humans.r[idx], warm.humans.c[idx]);
        let (cr0, cc0) = (cold.humans.r[idx], cold.humans.c[idx]);
        warm.stage_movement_and_paths();
        cold.stage_movement_and_paths();
        let warm_dist = (warm.humans.r[idx] - wr0).abs() + (warm.humans.c[idx] - wc0).abs();
        let cold_dist = (cold.humans.r[idx] - cr0).abs() + (cold.humans.c[idx] - cc0).abs();
        (warm_dist, cold_dist)
    }

    fn find_passable_2away(sim: &Simulation, r: i32, c: i32) -> Option<(i32, i32)> {
        for (dr, dc) in [
            (0, 1),
            (1, 0),
            (0, -1),
            (-1, 0),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let r1 = r + dr;
            let c1 = c + dc;
            let r2 = r + 2 * dr;
            let c2 = c + 2 * dc;
            if sim.grid.is_passable(r1, c1) && sim.grid.is_passable(r2, c2) {
                return Some((r2, c2));
            }
        }
        None
    }

    #[test]
    fn cold_human_moves_slower() {
        let (warm_dist, cold_dist) = movement_pair(90.0, 80.0, 1700.0, 15.0, 80.0, 1700.0);
        assert!(
            cold_dist < warm_dist,
            "cold human ({cold_dist}) should move slower than warm human ({warm_dist})"
        );
    }

    #[test]
    fn starved_human_moves_slower() {
        let (warm_dist, starved_dist) = movement_pair(90.0, 80.0, 1700.0, 90.0, 80.0, 400.0);
        assert!(
            starved_dist < warm_dist,
            "starved human ({starved_dist}) should move slower than full human ({warm_dist})"
        );
    }

    #[test]
    fn thirsty_human_moves_slower() {
        let (warm_dist, thirsty_dist) = movement_pair(90.0, 80.0, 1700.0, 90.0, 15.0, 1700.0);
        assert!(
            thirsty_dist < warm_dist,
            "thirsty human ({thirsty_dist}) should move slower than hydrated human ({warm_dist})"
        );
    }

    #[test]
    fn cloak_human_stays_warmer_in_cold() {
        let mut cloaked = Simulation::new(5);
        let mut bare = Simulation::new(5);
        cloaked.humans.gear[0].cloak = true;
        cloaked.humans.warmth[0] = 50.0;
        bare.humans.warmth[0] = 50.0;
        let idx = WorldGrid::idx(cloaked.humans.r[0], cloaked.humans.c[0]);
        cloaked.grid.effective_temp[idx] = 8.0;
        bare.grid.effective_temp[idx] = 8.0;
        cloaked.stage_physiology();
        bare.stage_physiology();
        assert!(
            cloaked.humans.warmth[0] > bare.humans.warmth[0],
            "cloaked human ({}) should stay warmer than bare human ({})",
            cloaked.humans.warmth[0],
            bare.humans.warmth[0]
        );
    }

    #[test]
    fn pottery_human_drains_hydration_slower() {
        let mut pot = Simulation::new(5);
        let mut nopot = Simulation::new(5);
        pot.humans.gear[0].pottery = true;
        pot.humans.hydration[0] = 60.0;
        nopot.humans.hydration[0] = 60.0;
        pot.stage_physiology();
        nopot.stage_physiology();
        assert!(
            pot.humans.hydration[0] > nopot.humans.hydration[0],
            "pottery human ({}) should drain hydration slower than non-pottery ({})",
            pot.humans.hydration[0],
            nopot.humans.hydration[0]
        );
    }

    #[test]
    fn gear_tool_increases_harvest() {
        let mut with = Simulation::new(3);
        let mut without = Simulation::new(3);
        let mut target = None;
        for r in 0..ROWS {
            for c in 0..COLS {
                if with.grid.timber[WorldGrid::idx(r as i32, c as i32)] > 0.25 {
                    target = Some((r as i32, c as i32));
                    break;
                }
            }
            if target.is_some() {
                break;
            }
        }
        let (tr, tc) = target.expect("no timber-rich cell found");
        for s in [&mut with, &mut without] {
            s.humans.r[0] = tr;
            s.humans.c[0] = tc;
            s.humans.target_r[0] = tr;
            s.humans.target_c[0] = tc;
            s.humans.action[0] = ActionKind::Gathering;
            s.humans.inv[0].timber = 0;
            s.humans.inv[0].reed = 0;
            s.humans.inv[0].clay = 0;
            s.humans.inv[0].food = 0;
        }
        with.humans.gear[0].tool = true;
        with.stage_work_and_construction();
        without.stage_work_and_construction();
        assert!(
            with.humans.inv[0].timber > without.humans.inv[0].timber,
            "tool human ({}) should harvest more timber than non-tool human ({})",
            with.humans.inv[0].timber,
            without.humans.inv[0].timber
        );
    }
    /// Generational turnover (card 6): a human who reaches their spawn-time
    /// lifespan cap dies of old age, and the living count drops so a birth
    /// slot is freed under the population cap.
    #[test]
    fn old_age_death_frees_capacity() {
        let mut sim = Simulation::new(7);
        let idx = 0;
        sim.day = 29;
        sim.hour = 23;
        let living_before = sim.humans.living();
        // Block same-hour births so the living count isolates the old-age death.
        for i in 0..sim.humans.len() {
            sim.humans.kcal[i] = 600.0;
            sim.humans.inv[i].food = 0;
        }
        sim.humans.age_years[idx] = sim.humans.max_age[idx];
        sim.step_hour(); // wraps into day 30 -> monthly ageing block runs
        assert!(!sim.humans.alive[idx], "reaching max_age must kill");
        assert_eq!(sim.deaths.last().unwrap().cause, DeathCause::OldAge);
        assert_eq!(
            sim.humans.living(),
            living_before - 1,
            "the living count must drop so births can resume"
        );
    }
}

#[cfg(test)]
mod foraging_commit_tests {
    use super::*;

    /// Regression for the "foragers never arrive" extinction: a hungry,
    /// foodless human must keep walking toward its committed foraging
    /// target instead of re-rolling one every hour (which turned the trip
    /// into a random walk), and must reach food within a bounded time.
    #[test]
    fn hungry_human_commits_to_foraging_target_and_reaches_food() {
        let mut sim = Simulation::new(99);
        // Find a living adult in a non-collapsed camp.
        let i = (0..sim.humans.len())
            .find(|&i| {
                sim.humans.alive[i]
                    && sim.camp_collapse[sim.humans.camp_id[i]].is_none()
                    && sim.humans.age_years[i] >= 15
            })
            .expect("seed 99 should start with living adults");

        // Starve them: no food, hunger below the foraging threshold, but
        // hydrated and warm so water/seek branches do not interfere.
        sim.humans.kcal[i] = 1100.0;
        sim.humans.inv[i].food = 0;
        sim.humans.hydration[i] = 100.0;
        sim.humans.warmth[i] = 90.0;

        sim.choose_next_action(i);
        assert_eq!(
            sim.humans.action[i],
            ActionKind::Foraging,
            "a hungry, foodless human should forage"
        );
        let (tr, tc) = (sim.humans.target_r[i], sim.humans.target_c[i]);
        assert!(
            sim.grid.is_passable(tr, tc),
            "foraging target must be passable"
        );
        assert!(
            sim.grid.timber[WorldGrid::idx(tr, tc)] > 0.35,
            "foraging target must hold timber"
        );

        // Simulate several hours of walking without arriving: the target
        // must stay committed (not re-rolled), even if a social stage
        // overwrote the action label in between.
        for _ in 0..5 {
            sim.humans.action[i] = ActionKind::Quarrelling; // social overwrite
            sim.choose_next_action(i);
            assert_eq!(
                (sim.humans.target_r[i], sim.humans.target_c[i]),
                (tr, tc),
                "foraging target must stay committed while walking"
            );
            assert_eq!(sim.humans.action[i], ActionKind::Foraging);
        }

        // The walk must converge: within 200 hours the human reaches food.
        let mut ate = false;
        for _ in 0..200 {
            sim.step_hour();
            if !sim.humans.alive[i] {
                break;
            }
            if sim.humans.inv[i].food > 0 || sim.humans.kcal[i] > 1150.0 {
                ate = true;
                break;
            }
        }
        assert!(
            ate,
            "a hungry human with a committed target must reach food within 200 hours"
        );
    }
}

#[cfg(test)]
mod widowhood_tests {
    use super::*;

    /// A spouse's death must free the survivor to court again: the courtship
    /// gate requires `spouse_id.is_none()`, so a stale reference to a dead
    /// spouse would make the survivor reproductively inert forever and the
    /// birth rate would collapse as old age takes spouses.
    #[test]
    fn widowhood_frees_survivor_to_remarry() {
        let mut sim = Simulation::new(7);
        let (a, b) = (0usize, 1usize);
        sim.humans.spouse_id[a] = Some(sim.humans.ids[b]);
        sim.humans.spouse_id[b] = Some(sim.humans.ids[a]);

        sim.humans.alive[b] = false;
        sim.clear_spouse_refs(sim.humans.ids[b]);

        assert_eq!(
            sim.humans.spouse_id[a], None,
            "the survivor of a spouse's death must be free to court again"
        );
        // Other humans' unrelated spouse links stay untouched.
        let mut sim2 = Simulation::new(7);
        sim2.humans.spouse_id[0] = Some(sim2.humans.ids[1]);
        sim2.humans.spouse_id[1] = Some(sim2.humans.ids[0]);
        sim2.clear_spouse_refs(sim2.humans.ids[0]);
        assert_eq!(
            sim2.humans.spouse_id[1], None,
            "the dead human's own link is cleared too"
        );
    }
}

#[cfg(test)]
mod spouse_priority_tests {
    use super::*;

    fn set_pos(sim: &mut Simulation, i: usize, r: i32, c: i32) {
        sim.humans.r[i] = r;
        sim.humans.c[i] = c;
        sim.humans.target_r[i] = r;
        sim.humans.target_c[i] = c;
    }

    /// Regression pin: a couple whose spouses are *not* each other's
    /// lowest-index neighbour still gets the childbirth check. The old
    /// first-neighbour rule paired both spouses with lower-indexed
    /// interlopers, so reproduction silently stopped and seed 42 aged out
    /// to extinction by ~year 68.
    #[test]
    fn spouse_priority_lets_couple_reproduce() {
        let mut sim = Simulation::new(42);
        // Sterilise everyone but the test couple so only their child counts.
        for i in 0..sim.humans.len() {
            if i != 5 && i != 6 {
                sim.humans.age_years[i] = 60;
            }
        }
        // Couple: indices 5 & 6, two cells apart. Interlopers: indices 0 & 1,
        // each within 3 cells of one spouse but not the other — under the old
        // rule each spouse paired with an interloper instead of their spouse,
        // and no childbirth check ever fired.
        set_pos(&mut sim, 5, 10, 10);
        set_pos(&mut sim, 6, 10, 12);
        set_pos(&mut sim, 0, 10, 8);
        set_pos(&mut sim, 1, 10, 14);
        let id_a = sim.humans.ids[5];
        let id_b = sim.humans.ids[6];
        sim.humans.spouse_id[5] = Some(id_b);
        sim.humans.spouse_id[6] = Some(id_a);
        sim.humans.age_years[5] = 25;
        sim.humans.age_years[6] = 25;

        let before = sim.humans.births;
        for _ in 0..500 {
            sim.stage_social_and_kinship();
            if sim.humans.births > before {
                break;
            }
        }
        assert!(
            sim.humans.births > before,
            "spouse-priority pairing must let the couple reproduce"
        );
    }
}

#[cfg(test)]
mod corpse_tests {
    use super::*;

    /// Regression pin: the dead do not participate. Before the alive guards,
    /// corpses walked toward their last target, metabolised, harvested and
    /// built, quarrelled (218M quarrels in a 200y run), married and could
    /// even win the shaman office — every one of those corrupted the
    /// legible-causality promise in goals.md.
    #[test]
    fn the_dead_do_not_move_metabolise_or_work() {
        let mut sim = Simulation::new(13);
        let i = 0usize;
        sim.humans.alive[i] = false;
        // A target far from the corpse's grave: movement and work stages must
        // both ignore it.
        sim.humans.target_r[i] = sim.humans.r[i] + 5;
        sim.humans.target_c[i] = sim.humans.c[i];
        let (r0, c0) = (sim.humans.r[i], sim.humans.c[i]);
        let kcal0 = sim.humans.kcal[i];
        let hyd0 = sim.humans.hydration[i];

        for _ in 0..24 {
            sim.step_hour();
        }

        assert_eq!(
            (sim.humans.r[i], sim.humans.c[i]),
            (r0, c0),
            "a corpse must not walk toward its last target"
        );
        assert_eq!(sim.humans.kcal[i], kcal0, "a corpse must not metabolise");
        assert_eq!(sim.humans.hydration[i], hyd0, "a corpse must not dehydrate");
    }

    #[test]
    fn a_corpse_cannot_win_the_shaman_office() {
        let mut sim = Simulation::new(11);
        // Give human 0 every leadership-relevant stat, then kill them: the
        // old code scored corpses too, and age*0.5 + rep*0.5 favoured the
        // dead (they die old).
        sim.humans.piety[0] = 100;
        sim.humans.age_years[0] = 600;
        sim.humans.reputation[0] = 100;
        sim.humans.alive[0] = false;

        sim.evaluate_leadership_and_faith();

        let shaman = sim.culture.shaman_id.expect("a shaman is always chosen");
        let j = sim.humans.index_of(shaman).expect("shaman id resolves");
        assert!(
            sim.humans.alive[j],
            "a corpse must not hold the shaman office"
        );
        let elder = sim.culture.elder_id.expect("an elder is always chosen");
        let k = sim.humans.index_of(elder).expect("elder id resolves");
        assert!(
            sim.humans.alive[k],
            "a corpse must not hold the elder office"
        );
    }
}
