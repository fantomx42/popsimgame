#!/usr/bin/env python3
"""Extract a compact exhibit JSON from the 525 MB tools report.

The full report's timeline is ~525 MB of per-event noise (40.5M quarrels over
1000 years); the Ruins & Memory exhibit only needs the legible
governance/collapse/memory record, which lives in the last ~14 KB of the file.
Output: simgame/ruins-and-memory/data/exhibit.json  (res://data/exhibit.json).
Deterministic: same report in -> same exhibit out.
"""
import json, sys
from collections import Counter
from pathlib import Path

REPORT = Path("/home/fantomx42/Documents/Unsloth Studio/Projects/Just-Chatting-db89e034/sandbox/report-1000y-seed42.json")
OUT = Path("/home/fantomx42/Documents/Unsloth Studio/Projects/Just-Chatting-db89e034/sandbox/simgame/ruins-and-memory/data/exhibit.json")

raw = REPORT.read_bytes()
# world_history is the first key after the giant timeline; find it near EOF.
wh_off = raw.rfind(b'"world_history":')
assert wh_off != -1 and wh_off > len(raw) // 2, "world_history not near EOF — report layout changed?"
head = raw[:400]
prefix = head.split(b'"timeline":')[0].rstrip().rstrip(b',')
summary = json.loads(prefix + b'}')
body = raw[wh_off:].decode().strip()
if body.endswith('}'):
    body = body[:-1].rstrip().rstrip(',')
d = json.loads('{' + body + '}')

camps = []
for g in sorted(d['governance'], key=lambda g: g['camp_id']):
    cid = g['camp_id']
    changes = [c for c in d['governance_changes'] if c['camp_id'] == cid]
    changes.sort(key=lambda c: (c['day'], c['hour']))
    camps.append({**g, 'changes': changes})

timeline = []
for c in d['governance_changes']:
    timeline.append({'day': c['day'], 'hour': c['hour'], 'kind': 'transition',
                     'camp_id': c['camp_id'], 'text': f"{c['from']} → {c['to']}", 'cause': c['cause']})
for w in d['world_history']:
    timeline.append({'day': w['day'], 'hour': w['hour'], 'kind': 'collapse',
                     'camp_id': w['camp_id'], 'text': 'COLLAPSED', 'cause': w['cause']})
timeline.sort(key=lambda t: (t['day'], t['hour']))

recipes = Counter(d['forgotten_recipes'])
exhibit = {
    'meta': {
        'source': REPORT.name,
        'seed': summary['seed'], 'days': summary['days'], 'hours': summary['hours'],
        'era': summary['era'], 'era_bp': summary['era_bp'],
        'elapsed_secs': summary['elapsed_secs'], 'ticks_per_sec': summary['ticks_per_sec'],
        'note': 'Compact extract of the full 525 MB report; timeline noise (quarrels/births) omitted.',
    },
    'verdict': {
        'bounded': summary['violations'] == [],
        'violations': len(summary['violations']),
        'final_population': summary['population'],
    },
    'summary': {k: summary[k] for k in ('population', 'births', 'marriages', 'quarrels',
                'structures', 'footpaths', 'tracks', 'stone_roads', 'mean_piety', 'mean_diplomacy')},
    'camps': camps,
    'timeline': timeline,
    'ruins': d['ruins'],
    'ruin_note': ('No ruins remain at report time: the last collapse (day 213) left a ruin '
                  'that fully decayed within ~2 years (RUIN_DECAY_HOURS = 2 x 365 x 24).'),
    'forgotten_lore': d['forgotten_legacy'],
    'remembered_lore': d['legacy'],
    'forgotten_recipes': [{'recipe': r, 'count': n} for r, n in sorted(recipes.items())],
    'forgotten_recipe_events': sum(recipes.values()),
    'whispers': d['whispers'],
}

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(exhibit, indent=1))
print(f"wrote {OUT} ({OUT.stat().st_size} bytes)")
print(f"timeline events: {len(timeline)}, camps: {len(camps)}, "
      f"changes/camp: {[len(c['changes']) for c in camps]}")
