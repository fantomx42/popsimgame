use crate::grid::{FastRng, StructureKind};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HistoricalEra {
    Neolithic = 0,
    CopperAge = 1,
    BronzeAge = 2,
    IronAge = 3,
}

impl HistoricalEra {
    pub fn name(self) -> &'static str {
        match self {
            Self::Neolithic => "Neolithic",
            Self::CopperAge => "Copper Age",
            Self::BronzeAge => "Bronze Age",
            Self::IronAge => "Iron Age",
        }
    }

    pub fn bp(self) -> &'static str {
        match self {
            Self::Neolithic => "~10,000 BP",
            Self::CopperAge => "~5,500 BP",
            Self::BronzeAge => "~4,200 BP",
            Self::IronAge => "~2,500 BP",
        }
    }
}

pub const MILESTONES: [&str; 8] = [
    "Control of Fire & Hearth",
    "Flint Knapping & Scraping",
    "Cordage & Reed Basketry",
    "Fired Clay Pottery",
    "Alluvial Millet Cultivation",
    "Stone-Paved Causeways",
    "Copper & Bronze Smelting",
    "Bloomery Iron Forging",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ResourceKind {
    Timber = 0,
    Water = 1,
    Reed = 2,
    Clay = 3,
    Stone = 4,
}

impl ResourceKind {
    pub const ALL: [ResourceKind; 5] = [
        Self::Timber,
        Self::Water,
        Self::Reed,
        Self::Clay,
        Self::Stone,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Timber => "Timber & Edible Flora",
            Self::Water => "Freshwater & Aquifers",
            Self::Reed => "Reed & Bast Fibers",
            Self::Clay => "Plastic Loam & Red Clay",
            Self::Stone => "Knappable Flint & Stone",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RecipeKind {
    FlintBlade = 0,
    ReedCloak = 1,
    ClayAmphora = 2,
    BronzeAdze = 3,
    IronSickle = 4,
}

impl RecipeKind {
    pub const ALL: [RecipeKind; 5] = [
        Self::FlintBlade,
        Self::ReedCloak,
        Self::ClayAmphora,
        Self::BronzeAdze,
        Self::IronSickle,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::FlintBlade => "Knapped Flint Blade",
            Self::ReedCloak => "Woven Reed Cloak",
            Self::ClayAmphora => "Fired Clay Amphora",
            Self::BronzeAdze => "Cast Bronze Adze",
            Self::IronSickle => "Forged Iron Sickle",
        }
    }
}

/// Bitmask-backed discovery state (zero heap allocations on hot ticks).
#[derive(Clone, Debug)]
pub struct DiscoveryState {
    pub resources_mask: u8,
    pub recipes_mask: u8,
    pub blueprints_mask: u8,
    /// Per-recipe memory (card 4): 1.0 when freshly learned, fades hourly.
    /// At zero the recipe is forgotten — the mask bit clears until someone
    /// re-learns it. Indexed by `RecipeKind`.
    pub knowledge: [f32; 5],
    /// Recipes that have been forgotten (provenance for the report).
    pub forgotten_recipes: Vec<RecipeKind>,
}

impl Default for DiscoveryState {
    fn default() -> Self {
        Self {
            resources_mask: (1 << ResourceKind::Timber as u8) | (1 << ResourceKind::Water as u8),
            recipes_mask: 1 << RecipeKind::FlintBlade as u8,
            blueprints_mask: (1 << StructureKind::Hearth as u8)
                | (1 << StructureKind::Shelter as u8),
            knowledge: [1.0, 0.0, 0.0, 0.0, 0.0],
            forgotten_recipes: Vec::new(),
        }
    }
}

/// Hours of unpracticed memory before a recipe is forgotten (card 4).
pub const KNOWLEDGE_FADE_HOURS: u32 = 5 * 365 * 24;

impl DiscoveryState {
    #[inline]
    pub fn has_resource(&self, r: ResourceKind) -> bool {
        (self.resources_mask & (1 << r as u8)) != 0
    }
    #[inline]
    pub fn unlock_resource(&mut self, r: ResourceKind) {
        self.resources_mask |= 1 << r as u8;
    }
    #[inline]
    pub fn has_recipe(&self, r: RecipeKind) -> bool {
        (self.recipes_mask & (1 << r as u8)) != 0
    }
    #[inline]
    pub fn unlock_recipe(&mut self, r: RecipeKind) {
        self.recipes_mask |= 1 << r as u8;
        self.knowledge[r as usize] = 1.0;
    }

    /// Fade every recipe's memory by `hours` (card 4). Recipes that reach
    /// zero are forgotten: their mask bit clears and they land in
    /// `forgotten_recipes` until re-learned.
    pub fn decay_knowledge(&mut self, hours: u32) {
        let step = hours as f32 / KNOWLEDGE_FADE_HOURS as f32;
        for idx in 0..self.knowledge.len() {
            if self.knowledge[idx] <= 0.0 {
                continue;
            }
            self.knowledge[idx] -= step;
            if self.knowledge[idx] <= 0.0 {
                self.knowledge[idx] = 0.0;
                self.recipes_mask &= !(1 << idx);
                let kind = match idx {
                    0 => RecipeKind::FlintBlade,
                    1 => RecipeKind::ReedCloak,
                    2 => RecipeKind::ClayAmphora,
                    3 => RecipeKind::BronzeAdze,
                    _ => RecipeKind::IronSickle,
                };
                self.forgotten_recipes.push(kind);
            }
        }
    }
    #[inline]
    pub fn has_blueprint(&self, b: StructureKind) -> bool {
        (self.blueprints_mask & (1 << b as u8)) != 0
    }
    #[inline]
    pub fn unlock_blueprint(&mut self, b: StructureKind) {
        self.blueprints_mask |= 1 << b as u8;
    }

    pub fn discovered_resource_count(&self) -> u32 {
        self.resources_mask.count_ones()
    }
    pub fn discovered_recipe_count(&self) -> u32 {
        self.recipes_mask.count_ones()
    }
    pub fn discovered_blueprint_count(&self) -> u32 {
        self.blueprints_mask.count_ones()
    }

    pub fn available_blueprints(&self) -> Vec<StructureKind> {
        StructureKind::ALL
            .iter()
            .copied()
            .filter(|&b| self.has_blueprint(b))
            .collect()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CognitiveProfile {
    pub v: i16,
    pub p: i16,
    pub w: i16,
    pub s: i16,
    pub g: i16,
}

impl CognitiveProfile {
    pub fn generate(rng: &mut FastRng, parents: Option<(Self, Self)>) -> Self {
        let mut sample = |a: Option<i16>, b: Option<i16>| -> i16 {
            let raw = match (a, b) {
                (Some(pa), Some(pb)) => {
                    ((pa + pb) as f32 * 0.5 + (rng.f32() - 0.5) * 14.0).round() as i16
                }
                _ => (100.0 + (rng.f32() - 0.5) * 28.0).round() as i16,
            };
            raw.clamp(75, 138)
        };
        let (pa, pb) = match parents {
            Some((a, b)) => (Some(a), Some(b)),
            None => (None, None),
        };
        let v = sample(pa.map(|x| x.v), pb.map(|x| x.v));
        let p = sample(pa.map(|x| x.p), pb.map(|x| x.p));
        let w = sample(pa.map(|x| x.w), pb.map(|x| x.w));
        let s = sample(pa.map(|x| x.s), pb.map(|x| x.s));
        let g = ((v as i32 + p as i32 + w as i32 + s as i32) / 4) as i16;
        Self { v, p, w, s, g }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FaithTradition {
    AncestralHearth = 0,
    LivingRiver = 1,
    SolarSkyVault = 2,
    EarthMother = 3,
}

impl FaithTradition {
    pub const ALL: [FaithTradition; 4] = [
        Self::AncestralHearth,
        Self::LivingRiver,
        Self::SolarSkyVault,
        Self::EarthMother,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::AncestralHearth => "Cult of the Ancestral Hearth",
            Self::LivingRiver => "Animism of the Living River",
            Self::SolarSkyVault => "Solar & Sky-Vault Reverence",
            Self::EarthMother => "Earth-Mother Harvest Rite",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum MoralAxis {
    Pride = 0,
    Greed = 1,
    Wrath = 2,
    Envy = 3,
    Lust = 4,
    Gluttony = 5,
    Sloth = 6,
    Deceit = 7,
    Sacrilege = 8,
}

impl MoralAxis {
    pub const ALL: [MoralAxis; 9] = [
        Self::Pride,
        Self::Greed,
        Self::Wrath,
        Self::Envy,
        Self::Lust,
        Self::Gluttony,
        Self::Sloth,
        Self::Deceit,
        Self::Sacrilege,
    ];

    pub fn labels(self) -> (&'static str, &'static str) {
        // (Sin for >= 0, Virtue for < 0)
        match self {
            Self::Pride => ("Pride", "Humility"),
            Self::Greed => ("Greed", "Generosity"),
            Self::Wrath => ("Wrath", "Patience"),
            Self::Envy => ("Envy", "Kindness"),
            Self::Lust => ("Lust", "Chastity"),
            Self::Gluttony => ("Gluttony", "Temperance"),
            Self::Sloth => ("Sloth", "Diligence"),
            Self::Deceit => ("Deceit", "Honesty"),
            Self::Sacrilege => ("Sacrilege", "Reverence"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MoralProfile {
    /// -100 = Virtue, +100 = Sin
    pub axes: [i16; 9],
}

impl MoralProfile {
    pub fn generate(rng: &mut FastRng) -> Self {
        let mut axes = [0_i16; 9];
        for slot in &mut axes {
            *slot = (((rng.f32() - 0.52) * 80.0).round() as i16).clamp(-100, 100);
        }
        Self { axes }
    }

    #[inline]
    pub fn get(&self, axis: MoralAxis) -> i16 {
        self.axes[axis as usize]
    }

    #[inline]
    pub fn adjust(&mut self, axis: MoralAxis, delta: i16) {
        let v = self.axes[axis as usize] + delta;
        self.axes[axis as usize] = v.clamp(-100, 100);
    }

    pub fn top_trait(&self) -> (&'static str, i16) {
        let mut best_axis = MoralAxis::Pride;
        let mut best_abs = -1_i16;
        for axis in MoralAxis::ALL {
            let v = self.get(axis);
            if v.abs() > best_abs {
                best_abs = v.abs();
                best_axis = axis;
            }
        }
        let v = self.get(best_axis);
        let (sin, virtue) = best_axis.labels();
        (if v >= 0 { sin } else { virtue }, v)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SocialBond {
    pub trust: f32,
    pub affinity: f32,
    pub kin: bool,
    pub barter_count: u16,
    pub rival: bool,
}

/// A cultural effect that outlives the camp that created it (card 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegacyKind {
    /// A prohibition remembered from a fall.
    Taboo,
    /// A practice the fallen camp's craft or ritual seeded elsewhere.
    Tradition,
}

impl LegacyKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Taboo => "taboo",
            Self::Tradition => "tradition",
        }
    }
}

/// One persistent cultural effect, with its provenance.
#[derive(Clone, Debug, PartialEq)]
pub struct LegacyEntry {
    pub kind: LegacyKind,
    pub camp_id: usize,
    pub day: u32,
    pub hour: u32,
    pub text: String,
    /// 1.0 while remembered; fades hourly (card 4) and the entry is
    /// forgotten once it reaches zero.
    pub integrity: f32,
}

/// Hours of unremembered culture before an entry is forgotten (card 4).
pub const LEGACY_FADE_HOURS: u32 = 10 * 365 * 24;

#[derive(Clone, Debug)]
pub struct CultureAndPolitics {
    pub current_era: HistoricalEra,
    pub unlocked_milestones: u8,
    pub stories: Vec<String>,
    pub shaman_id: Option<u32>,
    pub elder_id: Option<u32>,
    pub mean_piety: u8,
    pub axis_averages: [i16; 9],
    pub marriages: u32,
    pub quarrels: u32,
    pub camp_diplomacy: HashMap<(usize, usize), f32>,
    pub mean_diplomacy: u8,
    /// Cultural effects that outlive the camps that created them (card 3):
    /// taboos and traditions recorded when a camp falls. Nothing removes
    /// these — knowledge fade (card 4) will decay them later.
    pub legacy: Vec<LegacyEntry>,
    /// Cultural effects that have been forgotten (card 4): provenance for
    /// the report; nothing reads them for simulation.
    pub forgotten_legacy: Vec<LegacyEntry>,
}

impl Default for CultureAndPolitics {
    fn default() -> Self {
        Self {
            current_era: HistoricalEra::Neolithic,
            unlocked_milestones: 0b0000_0011, // Fire & Flint Knapping unlocked at start
            stories: vec![
                "Song of the First River Flood".into(),
                "Tale of the Flint-Maker's Spark".into(),
                "Ballad of the Five Founding Hearths".into(),
                "Chant of the Equinox Standing Stone".into(),
                "Lore of the Winter Reed-Cloak".into(),
            ],
            shaman_id: None,
            elder_id: None,
            mean_piety: 54,
            axis_averages: [0; 9],
            marriages: 0,
            quarrels: 0,
            camp_diplomacy: HashMap::new(),
            mean_diplomacy: 74,
            legacy: Vec::new(),
            forgotten_legacy: Vec::new(),
        }
    }
}

impl CultureAndPolitics {
    #[inline]
    fn camp_pair(a: usize, b: usize) -> (usize, usize) {
        if a < b {
            (a, b)
        } else {
            (b, a)
        }
    }

    pub fn camp_relation(&mut self, a: usize, b: usize) -> f32 {
        if a == b {
            return 95.0;
        }
        *self
            .camp_diplomacy
            .entry(Self::camp_pair(a, b))
            .or_insert(68.0)
    }

    pub fn adjust_camp_relation(&mut self, a: usize, b: usize, delta: f32) {
        if a == b {
            return;
        }
        let key = Self::camp_pair(a, b);
        let cur = *self.camp_diplomacy.entry(key).or_insert(68.0);
        self.camp_diplomacy
            .insert(key, (cur + delta).clamp(5.0, 100.0));
        if !self.camp_diplomacy.is_empty() {
            // Sum in sorted key order: HashMap iteration order is randomized
            // per process, and an unordered float sum would make mean
            // diplomacy (and every downstream legitimacy target) differ
            // between runs of the same seed.
            let mut keys: Vec<_> = self.camp_diplomacy.keys().copied().collect();
            keys.sort();
            let sum: f32 = keys.iter().map(|k| self.camp_diplomacy[k]).sum();
            self.mean_diplomacy = (sum / self.camp_diplomacy.len() as f32).round() as u8;
        }
    }

    pub fn compose_story(&mut self, author_name: &str) -> Option<String> {
        if self.stories.len() >= 18 {
            return None;
        }
        let title = format!("{author_name}'s Lay of the {}", self.current_era.name());
        if !self.stories.contains(&title) {
            self.stories.push(title.clone());
            Some(title)
        } else {
            None
        }
    }

    /// Record a folklore trace of a collapsed camp: a story about the fall.
    /// Returns the new title (or None if the story list is full / already present).
    pub fn record_collapse_lore(&mut self, camp_label: &str, cause_label: &str) -> Option<String> {
        if self.stories.len() >= 18 {
            return None;
        }
        let title = format!("Lay of the Fallen {camp_label} ({cause_label})");
        if !self.stories.contains(&title) {
            self.stories.push(title.clone());
            Some(title)
        } else {
            None
        }
    }

    /// Record a cultural effect that persists after a camp's fall (card 3).
    pub fn record_legacy(
        &mut self,
        kind: LegacyKind,
        camp_id: usize,
        day: u32,
        hour: u32,
        text: &str,
    ) {
        self.legacy.push(LegacyEntry {
            kind,
            camp_id,
            day,
            hour,
            text: text.to_string(),
            integrity: 1.0,
        });
    }

    /// Fade cultural memory by `hours` (card 4). Entries that reach zero are
    /// forgotten: moved out of `legacy` into `forgotten_legacy`.
    pub fn decay_legacy(&mut self, hours: u32) {
        if self.legacy.is_empty() {
            return;
        }
        let step = hours as f32 / LEGACY_FADE_HOURS as f32;
        let mut i = 0;
        while i < self.legacy.len() {
            self.legacy[i].integrity -= step;
            if self.legacy[i].integrity <= 0.0 {
                self.legacy[i].integrity = 0.0;
                let entry = self.legacy.remove(i);
                self.forgotten_legacy.push(entry);
            } else {
                i += 1;
            }
        }
    }

    pub fn evaluate_era(&mut self, disc: &DiscoveryState, pop_count: usize, stone_roads: usize) {
        let unlocked_count = disc.discovered_recipe_count() + disc.discovered_blueprint_count();
        if unlocked_count >= 4 {
            self.unlocked_milestones |= 1 << 2;
        }
        if disc.has_resource(ResourceKind::Clay) {
            self.unlocked_milestones |= 1 << 3;
        }
        if disc.has_blueprint(StructureKind::MilletPlot) {
            self.unlocked_milestones |= 1 << 4;
        }
        if stone_roads >= 8 {
            self.unlocked_milestones |= 1 << 5;
        }
        if unlocked_count >= 7 {
            self.unlocked_milestones |= 1 << 6;
        }
        if unlocked_count >= 9 && pop_count >= 64 {
            self.unlocked_milestones |= 1 << 7;
        }

        let tech = self.unlocked_milestones.count_ones();
        self.current_era = if tech >= 7 && pop_count >= 68 {
            HistoricalEra::IronAge
        } else if tech >= 5 && pop_count >= 60 {
            HistoricalEra::BronzeAge
        } else if tech >= 3 && pop_count >= 52 {
            HistoricalEra::CopperAge
        } else {
            HistoricalEra::Neolithic
        };
    }
}
