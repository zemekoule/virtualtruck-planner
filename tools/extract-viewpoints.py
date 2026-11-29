#!/usr/bin/env python3
"""Writes src/viewpoints.json (tour viewpoints: Czech name, map position, stay and opening hours).

Usage: extract-viewpoints.py <parser output dir> <ETS2 install dir>
Names and opening hours come from the game archives, positions from the TruckSim Maps parser output
(europe-cutscenes.json, the same dir as for extract-map.py). Rerun after a game update or a new DLC.
"""
import json
import mmap
import re
import sys
import zlib
from pathlib import Path

# Same units as src/map.json.
SCALE = 10


def scs_texts(path):
    """Decompressed files of a HashFS v2 archive (.scs), found by scanning for zlib streams."""
    with open(path, 'rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        i = 0
        while (i := data.find(b'\x78', i)) >= 0:
            if data[i + 1:i + 2] in (b'\x9c', b'\xda', b'\x01', b'\x5e'):
                try:
                    yield zlib.decompressobj().decompress(data[i:i + 4_000_000]).decode('utf-8', 'replace')
                except zlib.error:
                    pass
            i += 1


def is_czech(text):
    # Archive paths are hashed, so the language is recognised by letters no other game language uses.
    return 'ř' in text and 'ů' in text


out, install = Path(sys.argv[1]), Path(sys.argv[2])
albums, stops, czech = {}, {}, {}
for archive in [install / 'def.scs', install / 'locale.scs', *sorted(install.glob('dlc_*.scs'))]:
    for text in scs_texts(archive):
        for vp, body in re.findall(r'photo_album_item\s*:\s*album\.viewpoints\.(\w+)\s*\{([^}]*)\}', text):
            name = re.search(r'\bname:\s*"@@([^"@]+)@@"', body)
            uid = re.search(r'objects_uid\[\]:\s*0x([0-9A-Fa-f]+)', body)
            if name and uid:
                albums[vp] = (name[1], uid[1].lower())
        for vp, body in re.findall(r'tourist_bus_stop_data\s*:\s*bstop_data\.viewpoints\.(\w+)\s*\{([^}]*)\}', text):
            field = lambda key: (re.search(rf'\b{key}:\s*(\w+)', body) or [None, None])[1]
            stops[vp] = {
                'wait': int(field('wait_time_minutes') or 0),
                'open': {part: field(f'open_{part}') == 'true' for part in ('day', 'evening', 'night')},
            }
        if is_czech(text):
            czech.update(re.findall(r'key\[\]:\s*"([^"]*)"\s*val\[\]:\s*"([^"]*)"', text))

positions = {
    c['uid'].lower(): [round(float(c['x']) / SCALE), round(float(c['y']) / SCALE)]
    for c in json.loads((out / 'europe-cutscenes.json').read_text())
}
viewpoints, missing = {}, []
for vp, stop in sorted(stops.items()):
    name, uid = albums.get(vp, (None, None))
    if uid not in positions:
        missing.append(vp)
        continue
    x, y = positions[uid]
    viewpoints[vp] = {'name': czech.get(name, vp), 'x': x, 'y': y, **stop}

target = Path(__file__).resolve().parent.parent / 'src/viewpoints.json'
target.write_text(json.dumps(viewpoints, ensure_ascii=False, indent=1))
print(f'{target}: {len(viewpoints)} viewpoints' + (f', without a position: {", ".join(missing)}' if missing else ''))
