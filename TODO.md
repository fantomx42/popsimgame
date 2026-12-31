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
- [x] The dead do not participate: alive guards on every human stage loop (movement, physiology, work/harvest/build, social/quarrel/courtship/marriage/birth, leadership voting, sacred rite, feast, fever decay). Corpses had been walking to their last target, metabolising, harvesting, quarrelling (218M quarrels in a 200y run) and could win the shaman office (age/rep scores favour the dead) — every one of those broke the legible-causality promise in goals.md. Culture averages now divide by the living count, not the corpse-inflated len
- [x] 24 sim-core tests (regression pins: corpse doesn't move/metabolise/work + corpse can't win leadership)
- [x] Governance hysteresis (Schmitt trigger): the calm path re-derived the form from a hard-threshold cascade every hour, so a camp whose demographics hovered on a threshold flip-flopped (438 form changes in 200y, 75% after year 50). Now a camp keeps its form unless another pressure's driver clears the threshold by a band (±5 piety/rep, ±3 age, ±2 pop); crisis-driven transitions stay lever-based
- [x] Unique birth names: 24 first names + fixed "III" suffix collided (two living humans were both "Alden III" and both held camp office). Children now get a roman-numeral serial per first name ("Alden III", "Alden IV", …)
- [x] 25 sim-core tests (regression pin: hysteresis stops threshold flip-flopping)
- [x] Renderer sync pass (`render/src/main.rs`): added a **Governance** inspector tab that mirrors the headless report (form, legitimacy, holder by name, crisis hours, reformed, collapsed, stress) so the observer can see the centerpiece the sim computes; fixed corpse leaks — humans, faith counts, tap-selection and bond tethers now skip the dead (the SoA keeps corpses for index stability), and `mean_iq` averages only the living; added the missing **Encourage Kinship** whisper button and a "has passed away" notice on Inspect. Verified on-screen against seed-42 live world
- [x] 26 sim-core tests (regression pin: mean IQ ignores the dead)

## In work

- (none — millennia verification complete, see Done)

## Just verified

- [x] 1000-year boundedness (`tools --seed 42 --years 1000`): **exit 0, 0 violations**, 365,000 days simulated in ~62 min. Pop held at the 84 cap (births 15,306 fill vacancies 1:1 as generations turn over); 39 structures, 668 footpaths; 40 governance changes (mostly rare demographic drift) plus one legitimate governance-failure collapse (camp 1, day 213) that leaves ruins + fading lore (2 cultural effects, 391 forgotten recipes). "Time is unbounded" holds end-to-end at millennia scale.

## Not started

All seven vision cards shipped and the full backlog is verified (see Done + git log). The Godot
decision that used to hang here is resolved — the user delegated the call (2026-12-30):

1. **Godot prototype: "Ruins & Memory" exhibit viewer** (decided; ready to build) — a read-only
   observer exhibit for *finished runs*: a Godot scene that loads a real
   `tools --json --out report.json` export and renders the camp-collapse timeline, ruin
   integrity decay and fading lore as an interactive 2D scene, where clicking a camp explains
   its collapse in one legible chain (stressor → legitimacy drain → governance failure),
   answering goals.md playtest question #1.
   - The bridge is the JSON report only: **no sim-core changes, no GDExtension binding, and no
     rewrite of the winit/Vulkan/egui renderer** — that stays the live surface; this is a
     post-hoc exhibit, not a replacement.
   - Build it through the Godot MCP workflow end-to-end: proving the MCP loop works on a real
     task is half the point of the prototype.
   - Acceptance: (a) loads the real seed-42 1000-year report (no hand-made data), (b) one
     camp's collapse is legible on screen in one sentence, (c) zero changes outside a new
     Godot project directory.
   - Prerequisite check: no Godot binary is visible from this sandbox — confirm the Godot 4
     install + MCP server are reachable before starting.
   - If the JSON lacks a field the exhibit needs (e.g. lore-fade series), file it as a
     follow-up `tools` issue rather than binding to Rust from Godot.

## Suggested order

Build the Godot "Ruins & Memory" exhibit viewer (above). Then re-evaluate: if the JSON bridge
feels too thin for an observer experience, the follow-up is richer `tools --json` exports
(timeline/lore series) — still no renderer rewrite. Everything else in the backlog (all seven
vision cards, the survival/legibility fixes, the renderer sync pass, the goals.md cleanup, and
the 200y + 1000y boundedness proofs) is done and committed.

Reasoning: the project is at a natural stopping point — a stable, unbounded, legible world that
survives a full simulated millennium. Godot is the probe for the next surface: it exercises the
new MCP workflow and the vision's grief-and-legacy card without betting on replacing the
working renderer, and the JSON report is already a stable contract.

## Ideas (append here as they come up)

- (none yet)

## Verification

- `cargo test --workspace` green (47 tests: 26 sim-core, 9 report.rs, 12 cli.rs).
- `tools` still exits 0 after any changes: `cargo run --release -p tools` → exit 0, ending with `Violations (0): (none)`.
- Demography probes: `examples/demography_probe` (60y) and `examples/birth_pipeline` (70y census) show a stable, non-extinct world on seed 42.
