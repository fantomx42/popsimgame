# `popsimgame` — Workspace File Tree & Architecture

Human-facing layout doc, synced with the shipped tree (Dec 2026). `AGENTS.md` is the
authoritative agent-facing guide (exploration rules, build & test commands); this file
mirrors the same reality. Source of truth for *status* is `TODO.md`.

```text
popsimgame/
├── AGENTS.md                    # Authoritative agent guide: rules, workspace map, build/test commands
├── Cargo.toml                   # Workspace manifest (members: sim-core, render, tools); release profile: opt-level 3, lto = "thin", codegen-units = 1
├── Cargo.lock                   # Committed lockfile
├── .gitignore                   # target/, logs, OS/editor cruft, .env, .hermes/
├── README.md                    # User-facing intro: crates, quick start, features, verification
├── goals.md                     # Vision + player-experience goals (attachment, legible causality, restraint, grief & legacy, anti-goals)
├── IDEAS.md                     # High-level ideas & status notes (Done / In work / Not started)
├── TODO.md                      # Priority-ordered to-do list with the full verification log (current truth)
├── PROJECT_STRUCTURE.md         # This file
├── popsimgame-architecture.html # Standalone architecture-diagram page
├── drafts/                      # 12 pre-implementation design drafts & sketches — historical, not compiled, not source of truth
├── sim-core/                    # Pure deterministic simulation crate (zero graphics deps; rayon 1.10)
│   ├── Cargo.toml
│   ├── examples/
│   │   ├── terrain_probe.rs     # Per-seed terrain-layer stats (water/high/mid/reed/timber/clay/stone/fertile)
│   │   ├── demography_probe.rs  # 60-year demography probe on seed 42 (survival / extinction check)
│   │   └── birth_pipeline.rs    # 70-year birth census (births fill vacancies 1:1 at the 84 cap)
│   └── src/
│       ├── lib.rs               # Public re-exports for grid, sim, social, collapse
│       ├── grid.rs              # WorldGrid: 360×560 macro-cell SoA terrain, parallel atmosphere, 8×8 bitmask paths, O(1) structure grid; Ruins + RUIN_DECAY_HOURS (2 years); FastRng, ResourceTotals, StructureKind, RoadLevel
│       ├── sim.rs               # Simulation: 6-stage hourly tick (step_hour); HumanPopulation dense SoA (physiology, crafting, kinship, governance); WildFauna; FoundingCamp; ClanFaction (5); whispers (3/day, ±5 cap); 14 unit tests
│       ├── social.rs            # CultureAndPolitics: HistoricalEra, MILESTONES (8), DiscoveryState bitmask, CognitiveProfile (4-factor IQ), FaithTradition, MoralAxis (9-axis), SocialBond, lore & stories
│       └── collapse.rs          # Governance-buffered collapse: stressors (starvation, resource depletion, raids, fever, crowding) drain legitimacy but never collapse a camp directly; collapse happens only via governance failure; five GovernanceForms (Elder Council, Shaman-Theocracy, War Chief, Camp Confederation, Household Autonomy) with legitimacy meters + hysteresis; WorldHistoryEntry; legacy (ruins, cultural effects, knowledge fade); 12 unit tests
├── render/                      # Native desktop frontend (winit 0.30 + Vulkan via ash 0.38 + egui 0.29)
│   ├── Cargo.toml
│   └── src/
│       └── main.rs              # VulkanApp/VkState: dynamic-rendering swapchain, pre-baked topography texture; MapLayer (Main, ClanBonds, Religion, PathsRoads, Resources, Elevation); InspectorTab (Biomes, FaithClan, MindEra, Craft, Build, Governance, Inspect); whisper buttons; corpse-skip hygiene (the dead are never drawn or averaged)
└── tools/                       # Headless CLI verification & benchmarking binary
    ├── Cargo.toml
    ├── src/
    │   ├── main.rs              # CLI: --seed --years --trace --json --out --whisper --hours --progress --help; exit 0 clean / 1 spacing violations / 2 bad args or write failure
    │   └── report.rs            # TickSnapshot, diff(), TimelineEvent/EventKind, SpacingViolation, check_new_structures(), RunReport, to_json()/to_human(); 9 tests
    └── tests/
        └── cli.rs               # 12 integration tests: default run exits 0, --json validity, whisper usage errors, …
```

## Tests

47 tests, all green under `cargo test --workspace`: **26** in `sim-core` (14 in `sim.rs`,
12 in `collapse.rs`) and **21** in `tools` (9 in `report.rs`, 12 in `tests/cli.rs`).

## Quick Start Commands

```bash
cargo fmt && cargo clippy --workspace --all-targets   # hygiene: format + lints (currently clean)
cargo test --workspace                                # 47 tests
cargo run --release -p tools                          # 1-year run + spacing check (default seed 42)
cargo run --release -p tools -- --seed 1337 --years 1000 --json --out report.json
cargo run --release -p render                         # desktop frontend (live world + inspector)
cargo run --release -p sim-core --example demography_probe
```
