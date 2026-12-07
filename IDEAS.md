# popsimgame — ideas & status

One topic at a time. Append new ideas to **Not started**; move them as they land.

## Vision (see goals.md)
Living deterministic universe. Stories emerge: thriving, collapse, rebirth.
Observer + tiny "whisper" nudges. Collapse leaves ruins, cultural effects,
knowledge that fades. Time unbounded. Win = the story + the insight.

## Done
- Deterministic seeded world (same seed → same world)
- 360×560 macro-cell SoA terrain grid + parallel atmosphere + 8×8 paths + O(1) structure grid
- Humans: dense SoA, physiology, crafting, kinship, 6-stage hourly tick loop
- Wild fauna SoA layer
- Culture: 4-factor IQ, 9-axis morality, religion (faith traditions), discovery bitmask, eras, lore, milestones
- Structures: hearth pits, shelters, cisterns, millet plots, standing stones, kilns — with spacing invariant checked by `tools`
- `tools` headless CLI: `--seed`, `--years`, `--trace`, `--json`, `--out`, 1-year + spacing check, exit codes 0/1/2
- `render` desktop frontend (winit + Vulkan + egui) — live map, layers, tabbed inspector
- Starvation-death mechanic: health drains 1.5/h while kcal < 800; death log with causes; camp-collapse world history + ruins in `tools` report
- 20 workspace tests; release build with LTO

## In work
- (none)

## Not started
- Emergent collapse mechanisms (starvation, war, disease, migration, resource depletion, …) — the key open question
- Ruins left by collapsed societies
- Cultural effects persisting after collapse
- Knowledge that fades over time
- Small "whisper" interventions (observer + tiny nudges, not omnipotence)
- Unbounded-time runs + performance (millennia-scale)
- Goal doc for the player experience (see goals.md)

## Ideas (append here as they come up)
- (none yet)
