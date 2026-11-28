#!/usr/bin/env python3
"""Writes src/map.json (roads and cities for the schematic map) from the output of the TruckSim Maps parser for ETS2.

Usage: extract-map.py <parser output dir>
The parser is in virtualtruck-app (tools/trucksim-maps); rerun after a game update or a new DLC.
"""
import json
import sys
from pathlib import Path

# Game units per stored unit; plenty for a schematic map and keeps the file small.
SCALE = 10

out = Path(sys.argv[1])
roads = [r for r in json.loads((out / 'europe-roads.json').read_text()) if not r.get('hidden')]
needed = {uid for r in roads for uid in (r['startNodeUid'], r['endNodeUid'])}
nodes = {
    n['uid']: (round(float(n['x']) / SCALE), round(float(n['y']) / SCALE))
    for n in json.loads((out / 'europe-nodes.json').read_text())
    if n['uid'] in needed
}
segments = []
for r in roads:
    a, b = nodes[r['startNodeUid']], nodes[r['endNodeUid']]
    if a != b:
        segments += [*a, *b]
cities = {
    c['token']: [round(float(c['x']) / SCALE), round(float(c['y']) / SCALE)]
    for c in json.loads((out / 'europe-cities.json').read_text())
}
target = Path(__file__).resolve().parent.parent / 'src/map.json'
target.write_text(json.dumps({'roads': segments, 'cities': cities}, separators=(',', ':')))
print(f'{target}: {len(segments) // 4} road segments, {len(cities)} cities')
