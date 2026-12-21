"""Project six local 26.3 registry key lists; do not download data or infer behavior."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys
from java263_bulk_catalog import (
    ID, IDENTITY, LAYOUT, bounded_file, regular_dir, require, strict_json,
)

REGISTRY = {
    'biome-ids': 'worldgen/biome',
    'block-entity-ids': 'block_entity_type',
    'dimension-type-ids': 'dimension_type',
    'entity-ids': 'entity_type',
    'noise-setting-ids': 'worldgen/noise_settings',
    'structure-ids': 'worldgen/structure',
}
REVISION = '2240df2376509bfaf12becbb36e156e29f8ecb4d'
VERSION_SHA = '88bec449ce0f0d2eae011c004bd0f6f0c2487111759bf7773f5231e7257a1f67'
BARE = re.compile(r'[a-z0-9_./-]+\Z')
INPUT_LIMIT = 256 * 1024


def project(domain, records, spec):
    require(isinstance(records, list), 'expected a flat registry key list')
    keys = set()
    for entry in records:
        require(isinstance(entry, str) and (BARE.fullmatch(entry) or ID.fullmatch(entry)),
                'foreign namespace or invalid registry key')
        key = entry if ':' in entry else 'minecraft:' + entry
        require(not any(part in ('', '.', '..') for part in key.split(':', 1)[1].split('/')),
                'invalid registry key component')
        require(key not in keys, 'duplicate canonical key')
        keys.add(key)
    require(len(keys) == spec['rows'], 'unexpected registry key count')
    result = {
        'domain': domain, 'target': IDENTITY, 'schema': 'atomic_registry_key_projection_v1',
        'source': {'registry_path': domain, 'revision': REVISION},
        'keys': {key: {'behavior': None, 'status': 'registry_only'} for key in keys},
    }
    raw = (json.dumps(result, sort_keys=True, separators=(',', ':')) + '\n').encode()
    require(len(raw) == spec['bytes'] and hashlib.sha256(raw).hexdigest() == spec['sha256'],
            'registry key projection does not match the pinned 26.3 set')
    return raw


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('local_registry_tree', type=Path)
    parser.add_argument('empty_normalized_inputs_folder', type=Path)
    args = parser.parse_args()
    try:
        source = regular_dir(args.local_registry_tree)
        out = regular_dir(args.empty_normalized_inputs_folder)
        raw_version = bounded_file(source/'version.json', INPUT_LIMIT)
        require(hashlib.sha256(raw_version).hexdigest() == VERSION_SHA, 'wrong pinned registry version')
        sections = {s['name']: s for s in strict_json(bounded_file(LAYOUT, INPUT_LIMIT))['sections']}
        outputs = {}
        for name, domain in REGISTRY.items():
            raw = bounded_file(source/domain/'data.min.json', INPUT_LIMIT)
            outputs[name+'.json'] = project(domain, strict_json(raw), sections[name])
        for name in outputs:
            path = out/name
            require(not (path.exists() or path.is_symlink()), 'projection already exists: '+name)
        for name, payload in outputs.items():
            with (out/name).open('xb') as file:
                file.write(payload)
        print(f'Wrote {len(outputs)} pinned ID projections; no behavior inferred.')
        return 0
    except (OSError, ValueError, TypeError, KeyError) as err:
        print(f'Registry projections rejected: {err}', file=sys.stderr)
        return 2


if __name__ == '__main__':
    sys.exit(main())
