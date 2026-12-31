# popsimgame — ideas & status

One topic at a time. Append new ideas to **Not started**; move them as they land.
The detailed completion log and verification live in **TODO.md** — this file is the
high-level status.

## Vision (see goals.md)
Living deterministic universe. Stories emerge: thriving, collapse, rebirth.
Observer + tiny "whisper" nudges. Collapse leaves ruins, cultural effects,
knowledge that fades. Time unbounded. Win = the story + the insight.

## Done
- Deterministic seeded world (same seed → same world); 360×560 macro-cell SoA terrain grid + parallel atmosphere + 8×8 paths + O(1) structure grid
- Humans: dense SoA, physiology, crafting, kinship, 6-stage hourly tick loop; wild fauna SoA layer
- Culture: 4-factor IQ, 9-axis morality, religion (faith traditions), discovery bitmask, eras, lore, milestones
- Structures: hearth pits, shelters, cisterns, millet plots, standing stones, kilns — spacing invariant checked by `tools`
- **Governance-buffered collapse**: five governance forms (Elder Council, Shaman-Theocracy, War Chief, Camp Confederation, Household Autonomy) with legitimacy meters; stressors (starvation, resource depletion, raids, fever, crowding) only collapse a camp when governance fails to buffer them; hysteresis stops threshold flip-flopping; crises force reforms
- **Ruins & memory**: collapsed camps leave structures that decay into visible ruins (~2-year decay); taboos, traditions and recipes persist as cultural effects, then fade over decades of unremembered culture
- **Observer whispers**: bounded nudges (3/day, ±5 per meter, audited) — steady counsel, encouraged kinship, quiet honor
- **World history & legacy** in the `tools` report: named collapse-cause chains (stressor → legitimacy drain → governance failure), ruins, and fading lore; JSON + human output
- `tools` headless CLI: `--seed --years --trace --json --out --whisper --hours --progress`, spacing check, exit codes 0/1/2
- `render` desktop frontend (winit + Vulkan + egui): live map, 6 layers, tabbed inspector incl. Governance; the dead are never drawn or averaged
- Survival verified: seed-42 world survives 60+ years with population stable at the 84 cap (births fill vacancies 1:1)
- **Millennia-scale boundedness proof**: `tools --seed 42 --years 1000` → exit 0, 0 violations, 365,000 days in ~62 min; one legitimate governance-failure collapse leaves ruins + fading lore. "Time is unbounded" holds end-to-end
- 47 workspace tests (26 sim-core, 21 tools); clippy-clean and rustfmt-clean; release build (LTO thin)

## In work
- (none — full backlog verified; see TODO.md for the verification log)

## Not started
- Godot prototype (decided 2026-12-30, user delegated the call): **"Ruins & Memory" exhibit viewer** — a read-only Godot scene that loads real `tools --json` run reports and renders the collapse timeline, ruin decay and fading lore as an interactive observer exhibit. JSON bridge only: no sim-core changes, no renderer rewrite; built through the Godot MCP workflow end-to-end. Full rationale + acceptance criteria in TODO.md.

## Ideas (append here as they come up)
- (none yet)
