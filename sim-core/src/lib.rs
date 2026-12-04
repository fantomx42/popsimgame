pub mod grid;
pub mod sim;
pub mod social;
pub mod collapse;

pub use grid::{
    FastRng, ResourceTotals, RoadLevel, Ruin, Structure, StructureKind, WorldGrid, COLS,
    MAX_STRUCTURES_PER_CAMP, MIN_STRUCTURE_SPACING, ROWS, RUIN_DECAY_HOURS, TOTAL_CELLS,
};
pub use sim::{
    ActionKind, ClanFaction, FaunaKind, FoundingCamp, Gear, HumanPopulation, Inventory,
    Simulation, WildFauna, CLAN_FACTIONS,
};
pub use social::{
    CognitiveProfile, CultureAndPolitics, DiscoveryState, FaithTradition, HistoricalEra,
    MoralAxis, MoralProfile, RecipeKind, ResourceKind, SocialBond, MILESTONES,
};
pub use collapse::{
    CollapseCause, WorldHistoryEntry, STARVATION_KCAL_THRESHOLD, STARVATION_LIMIT_HOURS,
    RESOURCE_DEPLETION_RADIUS, DEPLETION_LIMIT_HOURS,
};