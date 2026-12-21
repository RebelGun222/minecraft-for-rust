"""Evidence only: build six own 26.3 solid resource compression recipe facts."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import zipfile

from java263_catalog import packed, read_json, require, version

RULES_SHA = 'dfda9f5a5b58e6e8963b60f2dfa0f5da59020ec48122772130ecb2e618c40ff4'
PAIRS = (('coal','coal_block','coal'),('iron_ingot','iron_block','iron_ingot_from_iron_block'),('raw_iron','raw_iron_block','raw_iron'))


def project(source, components):
    require(source.get('schema') == 1 and source.get('target') == '26.3', 'wrong source version')
    require(isinstance(source.get('items'), list) and isinstance(source.get('recipes'), dict), 'malformed rule groups')
    known, originals = set(source['items']), source['recipes']
    items, recipes = set(), {}
    for unit, block, reverse in PAIRS:
        unit, block, reverse = ('minecraft:' + key for key in (unit, block, reverse))
        items.update((unit, block))
        forward = {
            'kind':'shaped', 'station':'workbench', 'shape':[[[unit] for _ in range(3)] for _ in range(3)],
            'mirror':True, 'result':{'item':block,'count':1},
        }
        unpack = {
            'kind':'shapeless', 'station':'hand_or_workbench','ingredients':[[block]],
            'result':{'item':unit,'count':9},
        }
        for key, candidate in ((block,forward),(reverse,unpack)):
            record = originals.get(key)
            require(isinstance(record, dict) and record.keys() <= candidate.keys() | {'category','group','remainders'},
                    f'{key}: unknown recipe fields')
            require(all(record.get(k) == v for k,v in candidate.items()), f'{key}: changed shape, station, or result')
            require(record.get('remainders', {}) == {}, f'{key}: has declared remainders')
            recipes[key] = {**candidate, 'remainders':{}}
    require(items <= known, 'unregistered Minecraft recipe ingredient or output')
    for key in sorted(items):
        cmpt = components.get(key)
        require(isinstance(cmpt,dict) and type(cmpt.get('minecraft:max_stack_size')) is int
                and cmpt['minecraft:max_stack_size'] == 64
                and not any('remainder' in name for name in cmpt),
                f'{key}: stack cap or default remainder evidence is missing or changed')
    return {'schema':1, 'target':'26.3',
            'provenance':'Atomic inventory-only storage practice facts, pinned 26.3 rule and item component projections; defaults only',
            'items':sorted(items),'item_tags':{},'enchantment_tags':{},'recipes':recipes,'loot':{}}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--rules', type=Path, required=True)
    p.add_argument('--catalog-source', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    a = p.parse_args()
    try:
        source_root = Path(__file__).resolve().parent
        require(not a.output.is_symlink() and not a.output.resolve().is_relative_to(source_root.parent),
                'reference must be written outside current repo')
        with a.rules.open('rb') as f:
            data = f.read(12*1024*1024 + 1)
        require(len(data) <= 12*1024*1024 and hashlib.sha256(data).hexdigest() == RULES_SHA,
                'wrong pinned rule source')
        with (source_root / 'java263_sources.json').open('rb') as f:
            manifest = f.read(512*1024 + 1)
        require(len(manifest) <= 512*1024, 'oversized catalog manifest')
        cat = packed(a.catalog_source, read_json(manifest))
        version(cat)
        keys = {'minecraft:'+name for unit, block, _ in PAIRS for name in (unit, block)}
        parts = {k:cat['items'][k]['components'] for k in keys}
        result = project(read_json(data), parts)
        with a.output.open('x',encoding='utf-8',newline='\n') as f:
            json.dump(result,f,allow_nan=False,sort_keys=True,separators=(',',':'))
            f.write('\n')
        print('Pinned 26.3 fact packet: three 9→1 workbench compressions, three 1→9 hand/workbench unpackings, no default remainders; verified stack cap 64 by item components. No loot, placement, inventory, or GUI changes.')
    except (OSError,ValueError,TypeError,KeyError,zipfile.BadZipFile) as e:
        print(f'Storage evidence rejected: {e}',file=sys.stderr)
        return 2
    return 0


if __name__ == '__main__':
    sys.exit(main())
