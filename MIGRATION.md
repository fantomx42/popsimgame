# Migration — from the single-file HTML prototype to this Rust workspace

This document records where `popsimgame` came from and how the original program maps onto the current three-crate workspace. The starting point was one self-contained HTML file — *"Neolithic to Iron Age — 201,600-Cell Embodied Civilization Simulation"* — preserved as the source PDF (`201,600-Cell Neolithic to Iron Age Simulation.pdf`). This workspace is its deterministic, testable, native rewrite.

---

## 1. The original program

- **One file, everything inline**: CSS, the full simulation, and a Canvas 2D renderer in a single `<script>` (an IIFE with `"use strict"`, plus a global `window.onerror` banner).
- **Mobile-first hardware target**: a `HardwareRuntime` module guarded DPR/canvas sizing for a Tensor G5 (1+5+2) + PowerVR class device (`safeDPR`).
- **World**: `ROWS = 360`, `COLS = 560` → 201,600 macro-cells (~12.9M 1-meter micro-cells), 5 founding camps, `MAX_STRUCTURES_PER_CAMP = 10`, `MIN_STRUCTURE_SPACING = 4` (32 m clearance).
- **Simulation**: plain ES6 classes — `EnvironmentSystem`, `PathNetworkSystem`, `DiscoverySystem`, `CognitiveSystem`, `HistoricalEraSystem`, `OralTraditionSystem`, `ReligionAndMoralitySystem`, `SocialMemorySystem`, `GovernanceSystem`, `EntitySystem`, `HumanSim`, wild fauna.
- **Off-main-thread atmosphere**: `A725AtmosphereWorkerBridge` — a Web Worker receiving `Float32Array` copies of moisture/temp/precip fields via `postMessage` with transferable buffers.
- **Rendering**: a power-safe batched Canvas 2D renderer — crisp silhouettes, shaman/elder diamond crowns, floating name tags for the selected sim and spouse at zoom ≥ 2.2, day/night tint overlay, camera pan/zoom.
- **UI**: top bar clock + era/IQ badges, speed controls (pause / 1× / 2×), a layer strip, and a 6-tab bottom sheet (Biomes, Faith/Clan, Mind/Era, Craft, Build, Inspect).
- **Clock**: 1 hour = 1 tick, 24 h = 1 day, every 30 days aged everyone +1 year; a `requestAnimationFrame` accumulator loop (`dt × simSpeed × 2.5`) with UI refresh every 2 ticks.

## 2. Why migrate

| Problem in the prototype | What the rewrite provides |
|---|---|
| No reproducibility contract — randomness order was implicit | Explicit `FastRng` seeded from `u64`; same seed → same world, enforced by tests |
| Simulation tangled with DOM/canvas; impossible to run headless | `sim-core` has zero graphics dependencies; `tools` runs the world with no UI at all |
| Single-threaded JS ticks over 201,600 cells | SoA layouts + `rayon`-parallel atmosphere in `sim-core` |
| Invariants (structure spacing) only checked by eyeball | `tools` verifies the spacing invariant every run and exits non-zero on violations |
| No machine-readable output | `tools --json` + `tools/src/report.rs` (`TickSnapshot`, `RunReport`, `SpacingViolation`) |
| Mobile DPR workarounds | Pre-baked topography texture (`bake_topography_rgba`) + Vulkan dynamic rendering |

## 3. Section-by-section mapping

| Original (JS, PDF section) | Original class / function | Now (Rust) |
|---|---|---|
| §1 World constants & `HardwareRuntime` | `ROWS/COLS/TOTAL_CELLS`, `MAX_STRUCTURES_PER_CAMP`, `MIN_STRUCTURE_SPACING`, `clamp`/`lerp` | `sim-core/src/grid.rs` — same constants, same values, typed as `usize`/`i32` |
| §2 Atmosphere worker bridge | `A725AtmosphereWorkerBridge` (Web Worker, transferable buffers) | `WorldGrid::step_atmosphere` — rayon-parallel, no worker boundary needed |
| §3 Eras, discovery & cognition | `HISTORICAL_ERAS`, `HistoricalEraSystem`, `DiscoverySystem`, `CognitiveSystem`, `CLAN_FACTIONS` | `social.rs` (`HistoricalEra`, `MILESTONES`, `DiscoveryState`, `CognitiveProfile`) · `sim.rs` (`CLAN_FACTIONS` — all 5 factions kept) |
| §4–5 Culture, faith, memory, governance | `ReligionAndMoralitySystem`, `OralTraditionSystem`, `SocialMemorySystem`, `GovernanceSystem` | `social.rs` (`FaithTradition` ×4, `MoralProfile` 9 axes, `SocialBond`, `CultureAndPolitics`) · `sim.rs` (`evaluate_leadership_and_faith`, `hold_sacred_rite`, `hold_elder_council`) |
| §5 Path network | `PathNetworkSystem` (`roadLevel`, speed multipliers 1.15 / 1.35 / 1.65) | `grid.rs` — 8×8 sub-cell bitmask footpaths/tracks/roads, `road_speed_multiplier`, `record_step` |
| §6 Environment & terrain | `EnvironmentSystem` (`Float32Array` fields, 5 resource fields, `structureGrid`, `topoCanvas` 2× cache) | `grid.rs` (`WorldGrid` SoA terrain, `ResourceTotals`, O(1) `structure_grid`, `bake_topography_rgba`) |
| §7 Humans, fauna & entities | `HumanSim`, `WildFauna`, `EntitySystem` (`humanById` Map, `syncSoABuffers` 128-slot cap) | `sim.rs` — dense SoA `HumanPopulation` & `WildFauna`, `spawn`, `index_of`, no sync-buffer cap |
| §8 System initialization | 11 `new …System()` constructions | `Simulation::new(seed)` in `sim.rs` |
| §9 Canvas renderer | batched 2D renderer, silhouettes, crowns, name tags, night tint | `render/src/main.rs` — winit + Vulkan (`ash`) + egui, `VkState`, map layers, tabbed InspectorTab |
| §10 Telemetry UI | `updateTelemetryUI()`, 6 tabs | egui inspector/map layers in `render`; JSON/text telemetry in `tools/src/report.rs` |
| §11 Event wiring | tab buttons, `btn-council`, roster-chip delegation, zoom | native event handling in `render/src/main.rs` |
| §12 Tick & RAF loop | `stepSimulation()`, `frameLoop()` accumulator | `Simulation::step_hour()` — explicit 6-stage hourly tick; frame pacing lives in `render` |

## 4. Kept as-is (deliberately)

- Grid geometry: 360 × 560 = 201,600 macro-cells.
- Camp count and structure rules: 5 founding camps, 10 structures/camp, 4-cell (32 m) minimum spacing.
- The five clan factions (River-Bend Guild, Timber-Hearth Clan, Flint-Ridge Folk, Red-Loam Kin, Star-Cairn Band).
- The 8 milestones and the 4 historical eras (Neolithic → Copper → Bronze → Iron Age) with the same era-gating thresholds (discovery counts, clay, millet blueprint, road count, population ≥ 64).
- Time model: 1 hour = 1 tick, 24 h = 1 day, 30 days = +1 year, 1 year = 8,760 hours.
- Road speed multipliers (1.15 / 1.35 / 1.65 by road level).

## 5. Changed or dropped intentionally

- **`HardwareRuntime` DPR safety** — dropped; native desktop with a pre-baked topography texture replaces the canvas-size workarounds.
- **Web Worker atmosphere bridge** — replaced by in-process rayon parallelism; simpler and faster at this scale.
- **`syncSoABuffers` (first 128 humans/fauna only)** — the renderer now reads the full SoA population directly.
- **`humanById: Map`** — replaced by stable `u32` ids and `index_of` lookups.
- **Global `error` banner** — replaced by exit codes (`0` clean, `1` violations, `2` bad args) and tests.
- **6-tab HTML bottom sheet** — re-implemented as egui map layers + a 6-tab InspectorTab (same tab set).

## 6. New — no counterpart in the original

- `sim-core/src/collapse.rs` — collapse emergence: starvation (< 500 kcal for 240 h), resource depletion (radius 10, 240 h limit), `CollapseCause`, and an append-only `WorldHistoryEntry` log.
- Ruins — `place_ruins_for_camp` / `decay_ruins` with a 2-year decay horizon.
- `tools/` crate — headless runs, `--seed/--years/--trace/--json/--out`, spacing-invariant verification, benchmarking (~14k ticks/s), and `tests/cli.rs` integration tests (4 tests; 13 across the workspace).
- Determinism as a contract — `FastRng` seeded per run; `cargo test` guards it.

## 7. Verifying the migration

```bash
cargo test --workspace            # 13 tests across the workspace
cargo run --release -p tools      # 1-year run + spacing invariant check
cargo run --release -p render     # desktop frontend
```

Example (seed 42, 1 year): Bronze Age, pop 84, 27 structures, 368 footpaths, 1,011 tracks, 0 spacing violations, ~13.9k ticks/s.

---

*Companion diagram: [`simgame-architecture.svg`](simgame-architecture.svg) shows the current three-crate architecture.*
