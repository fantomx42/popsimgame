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
- 58 workspace tests (37 sim-core, 21 tools); clippy-clean and rustfmt-clean; release build (LTO thin)
- **Godot "Ruins & Memory" exhibit viewer** (`ruins-and-memory/`, built 2026-12-30/31): read-only Godot 4.8 scene loading `data/exhibit.json` (a compact extract of the seed-42 1,000-year report) — camp governance timeline, per-camp causal chains, ruins and fading lore. JSON bridge only, no sim-core changes; built through the Godot MCP workflow

## In work
- **God-player design (decided 2026-12-31, overnight implementation)**: the player is the god — influence-only (whispers + warnings, never control); the god is perceivable only through the seer of a camp with organised religion; natural disasters (floods) arrive as prophetic warnings the god can send (Noah pattern); deterministic syllable name generator; family trees with long-lost-kin recognition. Design rationale in goals.md "Player role"; mechanics summary in AGENTS.md.

## Not started
- (none)

## Ideas (append here as they come up)
- Future god abilities to consider: omens visible to *all* camps (light, not voice), migration nudges (inspire a scout journey), dreams sent to the sick — all still whisper-budget bounded.
- Genealogy surface: a lineage tab in the inspector showing the full family tree (parents/grandparents/children/siblings) once kin recognition ships.
- Balance follow-ups from the overnight 100-year probes (seeds 1/2/3/7/123, `god_probe`):
  - seeds 2 and 3 go extinct by year 100 (final pop 0) — the flood's world-wide
    effects (foraging halt + birth floor in every unwarned camp) may be too
    punishing on harsh seeds; decide whether flood frequency or lethality needs
    a tune, or whether extinction is the honest Neolithic outcome.
  - Prophetic warnings rarely overlap a flood window. (Fixed in the
    double-check pass: `warned_hours` was decaying 1/day, stretching the 72-hour
    warning into 72 days; it now decays 24/day for the documented 3 days of
    grace, pinned by `warning_grace_is_three_days_not_seventy_two`.) Post-fix
    seed 3 saw 1 of 304 floods forewarned. If the Noah story should fire more
    often, let a prophecy persist until the next flood, or schedule floods
    shortly after a seer's warning.
- Minor (cosmetic, not a bug): the name-serial roman-numeral offset differs
  between the founding spawn (`roman_numeral(serial + 1)`) and the birth path
  (`roman_numeral(serial + 3)`). Harmless — they share one monotonic per-faction
  counter, so suffixes never collide — but aligning the offsets would be tidier.
- God-player accessibility (observations from the double-check probe, not bugs):
  - On benign seed 1 no camp ever organized (peak mean piety 66 < the 70
    threshold, seer_days 0 across all five camps), so for the first century the
    god never got a voice. Hardship-born piety is by design, but decide whether
    benign seeds deserve a gentler road to faith — or accept a silent god until
    crisis.
  - The "Hold Sacred Rite" UI button (+12 piety to every living human, no cost,
    no cooldown, no seer gate) is a free piety lever that bypasses both the
    hardship ladder and the seer-only whisper gate. Decide whether it should be
    budgeted like whispers or gated, or left as an intentional god shortcut.
  - The god cannot *see* the flood coming in the UI: goals.md says the god sees
    it, but render shows no flood timing/omen, so a prophecy can only land in a
    flood's 3-day grace window by habitual daily prophesying. An omen display
    ("the waters will rise in N days") would make the Noah choice a real
    decision instead of a coin flip.
