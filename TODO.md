# popsimgame — to-do list

## Vision (from goals.md)

> A living, deterministic universe where stories *emerge* — a civilization grows, thrives,
> fragments, collapses, or is reborn. Nothing is scripted; every turn is a consequence of the
> world's rules. You're the observer — no omnipotent control — just watching from a remove
> and being able to say *why*. Time is unbounded.

- Player role: Observer, not director. Small "whispers" — tiny interventions, like a nudge in the ear — never omnipotent control. The "win" is the insight and the story, not a score.
- Emergent collapse: must emerge naturally from the rules (starvation, conflict, disease, fragmentation, resource depletion, etc.), not be triggered. Collapsed societies leave a legacy:
  - **Ruins** (physical, visible on the map)
  - **Cultural effects** (traditions, taboos, folklore that persist after the fall)
  - **Knowledge** that fades over time (tech/skills decay; what is remembered vs. forgotten)
- Open questions: What collapse mechanisms do we model first? How long should runs be — years, centuries, millennia? Whisper-intervention scope: what can the player nudge, and how strong can a nudge be? How should ruins/knowledge-fade work mechanically (decay rate, visible decay, persistence)?

## Done

- [x] Deterministic seeded world (same seed → same world)
- [x] 360×560 macro-cell SoA terrain grid + parallel atmosphere + 8×8 paths + O(1) structure grid
- [x] Humans: dense SoA, physiology, crafting, kinship, 6-stage hourly tick loop
- [x] Wild fauna SoA layer
- [x] Culture: 4-factor IQ, 9-axis morality, religion (faith traditions), discovery bitmask, eras, lore, milestones
- [x] Structures: hearth pits, shelters, cisterns, millet plots, standing stones, kilns — with spacing invariant checked by `tools`
- [x] `tools` headless CLI: `--seed`, `--years`, `--trace`, `--json`, `--out`, 1-year + spacing check, exit codes 0/1/2
- [x] `render` desktop frontend (winit + Vulkan + egui) — live map, layers, tabbed inspector
- [x] Starvation-death mechanic — health drain below 800 kcal, death log, camp-collapse world history + ruins in `tools` report
- [x] 20 workspace tests; release build with LTO
- [x] Survival bundle (`18c56cf`): habitable camp placement, sidestep movement with position-derived rotation, shelter warmth, health recovery; CLI divergence test relaxed to the calm world
- [x] Foraging survival loop (`8646535`): committed foraging/water targets that survive social-stage action overwrites (hunger outranks Quarrelling/WeddedMate), plus widowhood remarriage (`clear_spouse_refs` at both death sites) so births don't collapse when old age takes a spouse. Seed-42 demography probe: extinct by year 32 → survives 60 years at 30–84 living, mean kcal ~1500, warmth 100
- [x] 21 sim-core tests (regression pins: committed foraging target + widowhood frees survivor)
- [x] Spouse-priority pairing (`sim.rs` stage_social_and_kinship): the first-neighbour rule paired each human with the *lowest-index* human in range, so spouses (higher-index, born later) were almost never each other's peer and the childbirth check never fired for co-located couples — seed 42 aged out to extinction by ~year 68. Now a human whose spouse is within social range spends the hour with them (dedup via `a < b` so both sides don't double-record a conception). Birth pipeline census (`examples/birth_pipeline.rs`): population now stable at the 84 cap for 70 straight years, births fill every vacancy 1:1 (generational turnover working as designed)
- [x] 22 sim-core tests (regression pin: spouse-priority lets a couple whose spouses are not each other's first neighbour reproduce)

## In work

- 200-year boundedness verification (`tools --seed 42 --years 200`) — running after the spouse-priority fix

## Not started (priority order — see "Suggested order" below)

1. **Emergent collapse mechanisms** (starvation, war, disease, migration, resource depletion, …) — the key open question
   - Touches: `sim-core/src/sim.rs`, `sim-core/src/grid.rs`, `sim-core/src/social.rs`
2. **Ruins** left by collapsed societies (physical, visible on the map)
   - Touches: `sim-core/src/grid.rs`, `sim-core/src/social.rs`, `render/src/main.rs`, `tools/src/report.rs`
3. **Cultural effects persisting after collapse** (traditions, taboos, folklore)
   - Touches: `sim-core/src/social.rs`
4. **Knowledge that fades over time** (tech/skills decay; what is remembered vs. forgotten)
   - Touches: `sim-core/src/social.rs`, `sim-core/src/sim.rs`
5. **Small "whisper" interventions** (observer + tiny nudges, not omnipotence)
   - Touches: `sim-core/src/sim.rs`, `render/src/main.rs`, `tools/src/main.rs`
6. **Unbounded-time runs + performance** (millennia-scale)
   - Touches: `sim-core/src/grid.rs`, `sim-core/src/sim.rs`, `tools/src/main.rs`, `tools/src/report.rs`
7. **Goal doc for the player experience** (see `goals.md`)
   - Touches: `goals.md`, `README.md`

## Suggested order

1 (collapse mechanisms) → 2 (ruins) → 3 (cultural effects) → 4 (knowledge fade) → 5 (whispers) → 6 (unbounded runs) → 7 (player-experience goal doc)

Reasoning: collapse mechanisms is the key open question in `goals.md`; ruins / knowledge-fade / cultural effects are the consequences of collapse and depend on it; whispers need a collapsed-vs-living state to nudge; unbounded runs is a scale/performance pass that comes once mechanisms exist; the goal doc is the last piece of the vision story.

## Ideas (append here as they come up)

- (none yet)

## Verification

- `grep -c '^- ' TODO.md` is ≥ 10 (vision quote + done checklist + not-started + ideas); all 7 not-started items present.
- `tools` still exits 0 after any changes: `cargo run --release -p tools` → exit 0, ending with `Violations (0): (none)`.
