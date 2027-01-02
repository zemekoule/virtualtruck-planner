#!/usr/bin/env python3
"""Writes core/data/<game>-freight.json: what the companies ship and accept, cargo, trailers and weight limits of states.

Usage: extract-freight.py <ats|eut2> <install dir>
Rerun after a game update or a new DLC, together with extract-roads.mjs.
"""
import json
import re
import sys
from pathlib import Path

from scs_archive import Archive

# Seasonal event content, the game removes it after the event.
EVENT_PREFIX = 'x_'


class Definitions:
    """Text files of the base game and the DLCs; `dlc` is the id a save lists the DLC under, None for the base game."""

    def __init__(self, install):
        self.archives = []
        for path in [install / 'def.scs', *sorted(install.glob('dlc_*.scs'))]:
            archive, dlc = Archive(path), None
            if path.name != 'def.scs':
                manifest = next(f for f in archive.listing('')[1] if f.endswith('manifest.sii'))
                dlc = re.search(r'dlc_package[^{]*\{\s*id:\s*"?(\w+)', archive.read(manifest).decode())[1]
            self.archives.append((archive, dlc))

    def dirs(self, path):
        return sorted({d for archive, _ in self.archives for d in archive.listing(path)[0]})

    def texts(self, path, prefix=''):
        for archive, dlc in self.archives:
            for name in archive.listing(path)[1]:
                if name.startswith(prefix) and name.endswith(('.sii', '.sui')):
                    yield text(archive, f'{path}/{name}'), dlc, archive

    def units(self, path, kind):
        for text, dlc, _ in self.texts(path):
            for name, body in units(kind, text):
                yield name, body, dlc


def text(archive, path):
    return re.sub(r'(#|//).*', '', archive.read(path).decode())


def units(kind, text):
    return re.findall(rf'(?<!\w){kind}\s*:\s*([\w.]+)\s*\{{([^}}]*)\}}', text)


def value(body, key):
    m = re.search(rf'\b{key}:\s*(?:"([^"]*)"|(\S+))', body)
    return m and (m[2] if m[1] is None else m[1])


def values(body, key):
    return [a or b for a, b in re.findall(rf'\b{key}\[\]:\s*(?:"([^"]*)"|(\S+))', body)]


def after_dot(name):
    return name.split('.', 1)[1]


game, install = sys.argv[1], Path(sys.argv[2])
defs = Definitions(install)
locale, czech = Archive(install / 'locale.scs'), {}
for name in sorted(locale.listing('locale/cs_cz')[1], key=lambda n: 'override' in n):
    czech.update(re.findall(r'key\[\]:\s*"([^"]*)"\s*val\[\]:\s*"([^"]*)"', locale.read(f'locale/cs_cz/{name}').decode()))



def czech_name(body, key='name'):
    # ATS states and cities stay as the player knows them from the map.
    localized = value(body, f'{key}_localized') if game == 'eut2' else None
    return czech.get((localized or '').strip('@')) or value(body, key)


cargo = {after_dot(name): {
    'name': czech.get(value(body, 'name').strip('@'), value(body, 'name')),
    'bodies': values(body, 'body_types'),
    'volume': float(value(body, 'volume')),
    'mass': float(value(body, 'mass')),
    'overweight': value(body, 'overweight') == 'true',
    'oversize': value(body, 'oversize') == 'true',
    'maxDistance': int(value(body, 'maximum_distance') or 0),
    'dlc': dlc,
} for name, body, dlc in defs.units('def/cargo', 'cargo_data')}

names = {name.split('.')[-1]: value(body, 'name') for name, body, _ in defs.units('def/company', 'company_permanent')}
companies = {}
for company in defs.dirs('def/company'):
    path = f'def/company/{company}'
    goods = lambda direction: sorted({after_dot(value(body, 'cargo')) for _, body, _ in defs.units(f'{path}/{direction}', 'cargo_def')})
    cities = sorted({value(body, 'city') for _, body, _ in defs.units(f'{path}/editor', 'company_def')})
    if cities and not company.startswith(EVENT_PREFIX):
        companies[company] = {'name': names[company], 'cities': cities, 'ships': goods('out'), 'takes': goods('in')}

moved = {t for c in companies.values() for t in c['ships']} & {t for c in companies.values() for t in c['takes']}
cargo = {token: c for token, c in cargo.items() if token in moved and not token.startswith(EVENT_PREFIX)}
for c in companies.values():
    for direction in ('ships', 'takes'):
        c[direction] = [t for t in c[direction] if t in cargo]

definitions, variants = {}, {}
for path in ['def/vehicle/trailer_defs', *(f'def/cargo/{d}' for d in defs.dirs('def/cargo'))]:
    for name, body, dlc in defs.units(path, 'trailer_def'):
        definitions[after_dot(name)] = {
            'body': value(body, 'body_type'),
            'chain': value(body, 'chain_type'),
            'volume': float(value(body, 'volume')),
            'mass': round(float(value(body, 'chassis_mass')) + float(value(body, 'body_mass')), 2),
            'limit': float(value(body, 'gross_trailer_weight_limit')),
            'axles': int(value(body, 'axles')),
            'countries': values(body, 'country_validity'),
            'dlc': dlc,
        }
        # A trailer made for one cargo names its variant itself.
        if value(body, 'trailer'):
            variants[after_dot(value(body, 'trailer')), after_dot(name)] = dlc, False
# Only the trailers listed in trailer_storage come with a freight market job, the others are for dealers, traffic and the like.
for storage, dlc, archive in defs.texts('def/vehicle', 'trailer_storage.'):
    for include in re.findall(r'@include\s+"([^"]+)"', storage):
        for name, body in units('trailer', text(archive, f'def/vehicle/{include}')):
            if value(body, 'trailer_definition'):
                variants[after_dot(name), after_dot(value(body, 'trailer_definition'))] = dlc, value(body, 'oversize') == 'true'

bodies = {b for c in cargo.values() for b in c['bodies']}
# Such a trailer has a twin with an oversize load sign: the twin is for oversize cargo, the plain one for the rest.
signed = {name for (_, name), (_, oversize) in variants.items() if oversize}
trailers = [
    {'variant': variant, 'definition': name, **definitions[name], 'oversize': oversize if name in signed else None, 'dlc': dlc or definitions[name]['dlc']}
    for (variant, name), (dlc, oversize) in sorted(variants.items())
    if name in definitions and definitions[name]['body'] in bodies
]

used = {city for c in companies.values() for city in c['cities']}
cities = {after_dot(name): {'name': czech_name(body, 'city_name'), 'country': value(body, 'country').lower()} for name, body, _ in defs.units('def/city', 'city_data')}
countries = {
    name.split('.')[-1]: {'name': czech_name(body), 'massLimits': [float(m) for m in values(body, 'mass_limit_per_axle_count')]}
    for name, body, _ in defs.units('def/country', 'country_data')
}

target = Path(__file__).resolve().parent.parent / f'core/data/{game}-freight.json'
target.write_text(json.dumps({
    'companies': companies,
    'cities': {t: c for t, c in sorted(cities.items()) if t in used},
    'countries': {t: c for t, c in sorted(countries.items()) if not t.startswith(EVENT_PREFIX)},
    'cargo': dict(sorted(cargo.items())),
    'trailers': trailers,
}, ensure_ascii=False, separators=(',', ':')) + '\n', encoding='utf-8')
print(f'{target}: {len(companies)} companies, {len(cargo)} cargo types, {len(trailers)} trailers')
