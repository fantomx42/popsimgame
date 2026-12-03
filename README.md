# popsimgame

An early-human population simulation — a deterministic, seeded world of 360×560 macro-cells (~12.9M 1-meter cells) where tribal people live, build, worship, travel and change over time.

The workspace has three crates:

| Crate | Purpose |
|-------|---------|
| `sim-core` | Pure, deterministic simulation — terrain, humans, wild fauna, culture, discovery, religion, lore. Zero graphics dependencies. |
| `render` | Native desktop frontend (winit + Vulkan via `ash` + `egui`) — live map, map layers, tabbed inspector. |
| `tools` | Headless CLI for verification, benchmarking and JSON reports. |

## Quick start

```bash
# Headless 1-year simulation + structure spacing invariant check (default 1 year)
cargo run --release -p tools

# Native desktop simulation
cargo run --release -p render
```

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
| `--help` | — | Show usage |

Exit codes: `0` on success (no spacing violations), `1` if structure-spacing violations were detected, `2` on bad arguments or a write failure.

### Examples

```bash
# Deterministic 3-year run, human-readable, straight to stdout
cargo run --release -p tools -- --seed 1337 --years 3

# Machine-readable report saved to a file
cargo run --release -p tools -- --json --out report.json

# Per-hour trace
cargo run --release -p tools -- --trace --years 1
```

## What the simulation models

- **World grid** — SoA terrain (360×560 macro-cells), parallel atmosphere, 8×8 bitmask paths, O(1) structure grid.
- **Humans** — dense SoA population with physiology, crafting and kinship; 6-stage hourly tick loop.
- **Wild fauna** — dense SoA wild fauna layer.
- **Culture** — 4-factor IQ profiles, 9-axis morality, religion (faith traditions), bitmask discovery state, historical eras, lore and milestones.
- **Structures** — hearth pits, shelters, cisterns, millet plots, standing stones, kilns — with a spacing invariant enforced by `tools`.

## Project structure

```text
├── Cargo.toml          # Workspace manifest & release LTO profile
├── sim-core/           # Simulation crate (grid, sim, social)
├── render/             # Vulkan + egui desktop frontend
└── tools/              # Headless verification CLI + integration tests
```

See [`PROJECT_STRUCTURE.md`](PROJECT_STRUCTURE.md) for the full architecture overview.

## Development

```bash
# Run all tests
cargo test --workspace

# Build release binaries
cargo build --release --workspace
```

The `tools` CLI exits with code `1` when structure spacing violations are detected, which is what CI/invariant checks rely on.

## License

Not yet specified.
