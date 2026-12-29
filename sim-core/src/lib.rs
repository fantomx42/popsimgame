pub mod collapse;
pub mod grid;
pub mod sim;
pub mod social;

pub use collapse::{
    CampGovernance, CampStress, CollapseCause, GovernanceChange, GovernanceChangeCause,
    GovernanceForm, WorldHistoryEntry, CRISIS_LIMIT_HOURS, DEPLETION_LIMIT_HOURS,
    LEGITIMACY_CRISIS_THRESHOLD, LEGITIMACY_EXHAUSTED, LEGITIMACY_MAX, LEGITIMACY_UNSTABLE,
    REFORM_AFTER_HOURS, REFORM_LEGITIMACY_FLOOR, RESOURCE_DEPLETION_RADIUS,
    STARVATION_KCAL_THRESHOLD, STARVATION_LIMIT_HOURS,
};
pub use grid::{
    FastRng, ResourceTotals, RoadLevel, Ruin, Structure, StructureKind, WorldGrid, COLS,
    MAX_STRUCTURES_PER_CAMP, MIN_STRUCTURE_SPACING, ROWS, RUIN_DECAY_HOURS, TOTAL_CELLS,
};
pub use sim::{
    ActionKind, ClanFaction, FaunaKind, FoundingCamp, Gear, HumanPopulation, Inventory, Simulation,
    WhisperKind, WhisperLog, WildFauna, CLAN_FACTIONS, WHISPERS_PER_DAY, WHISPER_MAGNITUDE,
};
pub use social::{
    CognitiveProfile, CultureAndPolitics, DiscoveryState, FaithTradition, HistoricalEra,
    LegacyEntry, LegacyKind, MoralAxis, MoralProfile, RecipeKind, ResourceKind, SocialBond,
    KNOWLEDGE_FADE_HOURS, LEGACY_FADE_HOURS, MILESTONES,
};
