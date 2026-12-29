# popsimgame

An early-human population simulation — a deterministic, seeded world of 360×560 macro-cells (~12.9M 1-meter cells) where tribal people live, build, worship, travel and change over time.

The workspace is three crates:

| Crate | Purpose |
|-------|---------|
| `sim-core` | Pure, deterministic simulation — terrain, humans, wild fauna, culture, discovery, religion, lore. Zero graphics dependencies. |
| `render` | Native desktop frontend (winit + Vulkan via `ash` + `egui`) — live map, map layers, tabbed inspector. |
| `tools` | Headless CLI for verification, benchmarking and JSON reports. |

The same seed produces the same world — every run is fully reproducible.

## Quick start

```bash
# Headless 1-year simulation + structure spacing invariant check (default 1 year)
cargo run --release -p tools

# Native desktop simulation
cargo run --release -p render
```

## What the simulation models

- **World grid** — SoA terrain (360×560 macro-cells), parallel atmosphere, 8×8 bitmask paths, O(1) structure grid.
- **Humans** — dense SoA population with physiology, crafting, kinship and a starvation-death mechanic (health drain below 800 kcal, death log); 6-stage hourly tick loop.
- **Wild fauna** — dense SoA wild fauna layer.
- **Culture** — 4-factor IQ profiles, 9-axis morality, religion (faith traditions), bitmask discovery state, historical eras, lore and milestones; cultural legacy that outlives the camp that made it, and knowledge that fades when nobody remembers it.
- **Governance-buffered collapse** — five governance forms with legitimacy meters; stressors (raids, fever, crowding, starvation) only collapse a camp when governance fails to buffer them, and crises can force reforms.
- **Ruins & memory** — collapsed camps leave structures that decay into visible ruins; taboos, traditions and recipes persist, then fade over decades of unremembered culture.
- **Observer whispers** — bounded nudges (3/day, ±5 per meter, audited): steady counsel, encouraged kinship, quiet honor.
- **Structures** — hearth pits, shelters, cisterns, millet plots, standing stones, kilns — with a spacing invariant enforced by `tools`.

## Verifying it works

```bash
cargo test --workspace                  # 39 tests across the workspace
cargo run --release -p tools            # 1-year run + spacing check
```

Example output (seed 42, 1 year; long sections abbreviated):

```text
Simulated 366 days (8760 hours) in 0.76s (11478 ticks/sec)
Era: Bronze Age (~4,200 BP) | Pop: 84 (Births: 36, Marriages: 22, Quarrels: 39391)
Structures: 13 | Footpaths: 293 | Tracks: 385 | Stone Roads: 0
Mean piety: 59 | Mean diplomacy: 74

Violations (0):
  (none)

World history (3 entries):
  day 13, hour 8 — Camp 2 collapsed: Starvation
  day 15, hour 7 — Camp 0 collapsed: Starvation
  day 16, hour 3 — Camp 4 collapsed: Starvation

Ruins (6 remaining):
  Camp 2 — Cob & Hearth Pit at (241, 303), collapsed day 13, integrity 52%
  …

Timeline (8725 events):
  day 1, hour 7 — Marriage
  …
  ... (+8705 more events — full timeline in --json)
```

`tools` exits with code `0` when the run is clean, `1` if structure-spacing violations are detected, `2` on bad arguments or a write failure.

### `tools` CLI

```bash
tools [--seed <u64>] [--years <u32>] [--trace] [--json] [--out <path>] [--help]
```

| Flag | Default | Description |
|------|---------|-------------|
| `--seed <u64>` | `42` | RNG seed — the same seed produces the same world |
| `--years <u32>` | `1` | Years to simulate (24×365 hours per year) |
| `--trace` | off | Print a per-hour event line (births, marriages, quarrels, era changes, structure placements) |
| `--json` | off | Emit a machine-readable JSON report instead of human-readable text |
| `--out <path>` | off | Write the report to a file instead of stdout (same format as stdout) |
| `--whisper <spec>` | — | Repeatable observer nudge: `counsel:<id>`, `kinship:<id>:<partner>`, `honor:<id>` (3/day, ±5 cap) |
| `--hours <u64>` | — | Exact run length in in-world hours; overrides `--years` for millennia-scale runs |
| `--progress` | off | stderr heartbeat every in-world 30 days |
| `--help` | — | Show usage |

### Examples

```bash
# Deterministic 3-year run, human-readable, straight to stdout
cargo run --release -p tools -- --seed 1337 --years 3

# Machine-readable report saved to a file
cargo run --release -p tools -- --json --out report.json

# Per-hour trace
cargo run --release -p tools -- --trace --years 1
```

## Architecture

```text
├── Cargo.toml          # Workspace manifest & release LTO profile
├── sim-core/           # Simulation crate (grid, sim, social)
├── render/             # Vulkan + egui desktop frontend
└── tools/              # Headless verification CLI + integration tests
```

The simulation is split deliberately: `sim-core` holds the pure, deterministic world model and knows nothing about graphics; `render` is the desktop frontend over that model; `tools` is a headless runner and invariant checker over the same core. See [`PROJECT_STRUCTURE.md`](PROJECT_STRUCTURE.md) for the full architecture overview, [`MIGRATION.md`](MIGRATION.md) for how this workspace evolved from the original single-file HTML prototype, and [`simgame-architecture.svg`](simgame-architecture.svg) for the architecture diagram.

## Development

```bash
# Run all tests
cargo test --workspace

# Build release binaries
cargo build --release --workspace
```

## Status

Early-stage simulation project — no released game, no license yet, no screenshots. The desktop frontend is functional (including observer-whisper buttons); the headless `tools` CLI is the most reliable way to see the world evolve, now up to unbounded lengths via `--hours`. The experience target lives in [`goals.md`](goals.md) under *Player experience*.

## License

Not yet specified.
