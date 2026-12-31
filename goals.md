# Goals

## Vision
A living, deterministic universe where stories *emerge* — a civilization grows, thrives,
fragments, collapses, or is reborn. Nothing is scripted; every turn is a consequence of the
world's rules. You're the observer — no omnipotent control — just watching from a remove
and being able to say *why*. Time is unbounded.

## Player role
- The player **is the god** — but a god of influence, not of power. The god has no
  direct agency over the world: no smiting, no spawning, no editing. Every ability is
  a *whisper* (a tiny nudge — 3 per in-world day, ±5 per meter) or a *warning*.
- **Unseen until believed.** The god is not perceptible to most people. Once a camp
  reaches organised religion (hardship-born piety + a standing stone + a critical
  mass of faithful), its **seer** — the camp's religious head — becomes the god's
  only audible channel. Whispers reach a camp only through a seer who is already
  listening; before a camp is organised, the god is silent everywhere.
- **Warnings, not wonders.** Natural disasters, climate and other world-events are
  not the god's tools of control but of *forewarning* — the Noah pattern: the god
  sees the flood coming, tells the seer, the seer warns the camp, and the camp that
  prepares is spared. The god cannot prevent the event; it can only prepare the
  faithful. Preparation has mechanical weight (a warned camp's governance holds up
  better under crisis, and a warned camp forages through the flood).
- Observer, not director: the "win" is the insight and the story, not a score.

## Emergent collapse
- Collapse must emerge naturally from the rules (starvation, conflict, disease,
  fragmentation, resource depletion, etc.), not be triggered.
- Collapsed societies leave a legacy:
  - **Ruins** (physical, visible on the map)
  - **Cultural effects** (traditions, taboos, folklore that persist after the fall)
  - **Knowledge** that fades over time (tech/skills decay; what is remembered vs. forgotten)

## Player experience

The experience goal is *insight*, not points:

- **Attachment.** Named humans with kinship, bonds and reputations — the player
  should care about individuals, not abstractions.
- **Named individuals.** Everyone is named by a deterministic syllable generator
  flavoured by their clan faction — no "Ayla II" serials, and no two living
  neighbours share a name.
- **Family trees & long-lost kin.** Every birth records its parents; ancestry can
  be traced on demand, and when strangers from different camps meet and share a
  recent ancestor (within three generations), they recognise each other — kin
  bonds re-form, the two camps warm toward each other, and the shared blood enters
  both humans' lore.
- **Legible causality.** Every collapse, reform and migration can be explained:
  the report names the governance failure, the stressor, and the buffer (or the
  missing buffer) that decided it.
- **Restraint by design.** Whispers are a budget (3 per in-world day) and a cap
  (±5 per meter). The player nudges; the world answers. Feeling tempted to
  intervene harder is the point — the constraint is what makes a nudge matter.
- **Grief and legacy.** Collapse leaves ruins and cultural memory that fade on
  their own schedule; watching *forgetting* is part of the story.
- **Anti-goals.** No score screen, no omnipotent control, no scripted events.

Playtest questions — what "working" means:

1. Can a first-time observer say *why* a camp collapsed, in one sentence?
2. Can they name two governance forms and which stressor each one buffered?
3. Does a whisper feel like a nudge, not a cheat?
4. After a collapse, is there anything left worth watching (ruins, lore, taboo)?

## Resolved design decisions

> The four founding questions below are no longer open — each is answered in place by a
> shipped card, with the code path that enforces the answer. They are kept as a record of
> how the design reached its current shape, not as to-do items.

- ~~What collapse mechanisms do we model first?~~ — resolved (card 1): stressors
  (raids, fever, crowding) are *failure branches of governance*, never the default
  engine — a well-governed camp buffers them and survives. Which mechanism bites
  depends on the camp's governance form, its legitimacy and its food security
  (`collapse.rs::evaluate_stressors` + `evaluate_governance`).
- ~~How long should runs be — years, centuries, millennia?~~ — resolved (card 6):
  time is unbounded. `tools --hours <u64>` runs any length (the day counter refuses
  to wrap); `--progress` emits an in-world heartbeat every 30 days. Births fill
  vacancies 1:1 as generations turn over, so populations plateau at the world cap
  rather than exploding and millennia-scale runs stay bounded and watchable.
- ~~Whisper-intervention scope~~ — resolved (card 5): the observer may nudge a
  camp's governance legitimacy (steady counsel), one *existing* bond's trust and
  affinity (encouraged kinship), or one human's reputation (quiet honor).
  Bounds: 3 whispers per in-world day, ±5 per meter, invalid targets refused,
  every spend audited in `whisper_log` so runs stay reproducible.
- ~~How should ruins/knowledge-fade work mechanically?~~ — resolved (cards 2 + 4):
  a collapsed camp's structures become ruins that hold at full integrity for a
  decay window, then fade (render draws them by remaining integrity); knowledge
  decays on its own schedule — blueprints/recipes/lore slip away unless actively
  practiced, so what a society remembers is a story, not a database.
