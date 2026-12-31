# AGENTS.md — popsimgame

Deterministic, seeded early-human population simulation: a 360×560 macro-cell
world (~12.9M 1-meter cells) where tribal people live, build, worship, travel
and change. Same seed → same world. Workspace of three crates (edition 2021,
version 0.1.0, resolver 2):

- `sim-core` — pure deterministic simulation, zero graphics dependencies.
- `render` — native desktop frontend (winit + Vulkan via `ash` + `egui`).
- `tools` — headless CLI for verification, benchmarking and JSON reports.

## Design direction — the god player (decided 2026-12-31)
The player *is* the god, but influence-only: whispers (3/day, ±5/meter) and
forewarnings (the Noah pattern), never direct control. The god is perceivable only
through the **seer** of a camp that has reached organised faith (`god.rs`:
camp mean piety ≥ 70 from hardship + a standing stone + ≥ 6 members). Whispers and
prophetic warnings are refused in unorganised camps. A prophetic warning prepares a
camp: halved legitimacy drain while it lasts, and flood foraging protection. Floods
are periodic (every 120 days) for low-lying flood-prone camps
(`FoundingCamp::flood_prone`). People are named by a deterministic syllable
generator (`names.rs`); births record parentage, and cross-camp strangers sharing a
common ancestor within three generations re-form kin bonds (`genealogy.rs`). Keep
all of it deterministic and seeded — same seed → same names, same reunions, same
faith. Full design rationale: goals.md "Player role".

## Tool & Exploration Rules

- Do NOT run exploratory `find`, `fd`, `rg`, `grep`, `tree`, or recursive `ls`
  searches when a path is already mapped in this file (or in
  `PROJECT_STRUCTURE.md`). Use targeted reads (`read_file`) on the named file.
- Exclude `target/` and `.git/` from all reads and searches. They are build
  artifacts and VCS internals, never source.
- `.hermes/` is agent state (plans/notes), not project architecture — do not
  treat it as source of truth for the repo.

## Preservation & Edit Scope Rules

- Existing filenames, crate/module boundaries, structs and functions are the
  source of truth. Do not reorganize, rename or restructure anything that
  already exists.
- Do not rewrite existing files from scratch. Require minimal, targeted
  patches (`patch`-style edits) to existing code.
- Additive changes only when the task requires them; never reformat or
  restyle unrelated code as a side effect of a change.
- Only `AGENTS.md` is expected to be created/edited for docs-only tasks.

## Workspace / Directory Map

```text
popsimgame/
├── Cargo.toml                  # Workspace manifest & release profile (LTO thin, codegen-units 1, opt-level 3)
├── Cargo.lock                  # Workspace lockfile (committed)
├── .gitignore                  # target/, logs, OS/editor cruft, .env
├── README.md                   # User-facing intro: crates, quick start, tools CLI, status
├── PROJECT_STRUCTURE.md        # Workspace layout doc (STALE — does not list collapse.rs, examples/, report.rs, tests/, ruins/world history; treat this file as authoritative instead)
├── goals.md                    # Vision: emergent collapse, ruins, cultural effects, knowledge decay, whispers
├── IDEAS.md                    # Status/ideas notes (Done / In work / Not started)
├── TODO.md                     # Priority-ordered to-do list (collapse mechanisms = #1)
├── sim-core/                   # Pure deterministic simulation crate (zero graphics deps)
│   ├── Cargo.toml              # [dependencies] rayon = "1.10"
│   ├── examples/
│   │   └── terrain_probe.rs    # Prints per-seed terrain-layer stats (water/high/mid/reed/timber/clay/stone/fertile) for seeds 42, 7, 1337
│   └── src/
│       ├── lib.rs              # Public re-exports (grid/sim/social/collapse)
│       ├── grid.rs            # WorldGrid: SoA terrain (360×560), parallel atmosphere, 8×8 bitmask paths, O(1) structure grid, Ruins, FastRng, ResourceTotals, StructureKind, RoadLevel, ruins decay (RUIN_DECAY_HOURS = 2*365*24)
│       ├── sim.rs              # Simulation (6-stage hourly tick: step_hour), HumanPopulation (dense SoA: physiology, crafting, kinship), WildFauna, FoundingCamp, ClanFaction (CLAN_FACTIONS, 5 factions), Inventory, Gear, ActionKind, CLAN_FACTIONS
│       ├── social.rs           # Culture: HistoricalEra, MILESTONES (8), ResourceKind, RecipeKind, DiscoveryState (bitmask), CognitiveProfile (4-factor IQ), FaithTradition, MoralAxis (9-axis), MoralProfile, SocialBond, CultureAndPolitics (eras, stories, milestones, collapse lore)
│       └── collapse.rs         # Emergent camp collapse: starvation + resource depletion (STARVATION_KCAL_THRESHOLD 500 kcal / 240h, RESOURCE_DEPLETION_RADIUS 10 cells / 240h), CollapseCause, WorldHistoryEntry (append-only world history log)
├── render/                     # Native desktop frontend (winit + Vulkan via ash + egui)
│   ├── Cargo.toml              # [dependencies] ash 0.38, ash-window 0.13, egui 0.29, egui-winit 0.29, egui-ash-renderer 0.6 (dynamic-rendering), raw-window-handle 0.6, winit 0.30
│   └── src/
│       └── main.rs            # VulkanApp / VkState: Vulkan dynamic-rendering swapchain, pre-baked topography texture, MapLayer (Main, ClanBonds, Religion, PathsRoads, Resources, Elevation), InspectorTab (Biomes, FaithClan, MindEra, Craft, Build, Inspect), egui UI
└── tools/                      # Headless CLI verification & benchmarking binary
    ├── Cargo.toml              # [dependencies] sim-core (path)
    ├── src/
    │   ├── main.rs             # CLI arg parsing (--seed --years --trace --json --out --help), runs simulation, prints report; exit 0 clean, 1 spacing violations, 2 bad args/write failure
    │   └── report.rs           # TickSnapshot, diff(), TimelineEvent/EventKind, SpacingViolation, check_new_structures(), RunReport, to_json()/to_human(), 8 #[test]s
    └── tests/
        └── cli.rs              # Integration tests: default run exits 0, --json validates via python3 json.tool, etc. (4 #[test]s)
```

Not tracked / not source of truth: `.hermes/` (agent plans, untracked), `target/`
(build artifacts, gitignored). `PROJECT_STRUCTURE.md` is stale relative to the
current tree (it omits `collapse.rs`, `examples/`, `report.rs`, `tests/`, and the
ruins/world-history features) — prefer this file.

## Build & Test Commands

```bash
# Format check / apply (rust-toolchain.toml pins stable + rustfmt/clippy/rust-analyzer;
# rustfmt.toml pins edition 2021)
cargo fmt --check          # verify formatting
cargo fmt                  # apply formatting

# Lints (default clippy level)
cargo clippy --workspace

# All tests (workspace)
cargo test --workspace

# Headless 1-year run + structure-spacing check (default seed 42, 1 year)
cargo run --release -p tools

# Headless with flags: --seed <u64> --years <u32> --trace --json --out <path> --help
cargo run --release -p tools -- --seed 1337 --years 3 --json --out report.json

# Native desktop frontend
cargo run --release -p render

# Terrain probe (per-seed terrain-layer stats)
cargo run --release -p sim-core --example terrain_probe

# Release build
cargo build --release --workspace
```

Exit codes for `tools`: `0` clean, `1` structure-spacing violations, `2` bad
arguments or a write failure. Tests live in `sim-core/src/collapse.rs` (1),
`tools/src/report.rs` (8) and `tools/tests/cli.rs` (4) — 13 `#[test]`
attributes (the README's "12 tests" claim is slightly stale).
