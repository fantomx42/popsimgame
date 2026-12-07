# `sim_pop_game` — Workspace File Tree & Architecture

```text
sim_pop_game/
├── Cargo.toml                  # Workspace manifest & release LTO profile
├── PROJECT_STRUCTURE.md        # Workspace directory layout & architecture overview
├── sim-core/                   # Pure deterministic simulation crate (zero graphics dependencies)
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs              # Public re-exports for grid, sim, and social modules
│       ├── grid.rs             # 201,600-cell (360×560) SoA terrain, parallel atmosphere, 8×8 bitmask paths & O(1) structure grid
│       ├── sim.rs              # Dense SoA HumanPopulation & WildFauna, 6-stage hourly tick loop, physiology, crafting & kinship
│       └── social.rs           # Bitmask discovery state, 4-factor IQ profiles, 9-axis morality, religion, lore & historical eras
├── render/                     # Native desktop frontend (winit + Vulkan via ash + egui)
│   ├── Cargo.toml
│   └── src/
│       └── main.rs             # Vulkan dynamic rendering swapchain, pre-baked topography texture, solo map layers & tabbed inspector
└── tools/                      # Headless CLI verification & benchmarking binary
    ├── Cargo.toml
    └── src/
        └── main.rs             # Runs a 1-year (8,760-hour) headless simulation & verifies structure spacing invariants
```

## Quick Start Commands

* **Run the 1-year headless benchmark & invariant check:**
  ```bash
  cargo run --release -p tools
  ```
* **Launch the Vulkan + egui desktop simulation:**
  ```bash
  cargo run --release -p render
  ```