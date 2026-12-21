"""Offline, explicitly non-executable fishing and container reference."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

from java263_catalog import RELEASE, names, read_json, require
from java263_container_facts import exact_containers, normalise_containers
from java263_cooking_facts import SOURCE_SCHEMA, git_object
from java263_item_facts import read_pinned
from java263_rules import (SOURCE, Unsupported, boo, check, conditions, entries,
                           ident, ingredient, integer, need, normalise, provider, ty)


SCHEMA = 'atomic_loot_reference_v1'


def deferred_modifier(raw, predicates):
    op = ty(raw)
    common = 'type condition '
    known = conditions(raw, predicates)
    out = {}
    if op in ('enchant_randomly', 'enchant_with_levels'):
        system = 'enchantment_selection'
        check(raw, common + ('options only_compatible' if op == 'enchant_randomly' else 'options levels'), op)
        if 'options' in raw:
            out['options'] = ingredient(raw['options'])
        if 'only_compatible' in raw:
            out['only_compatible'] = boo(raw['only_compatible'], op)
        if op == 'enchant_with_levels':
            out['levels'] = provider(raw['levels'])
    elif op == 'set_enchantments':
        system = 'enchantment_application'
        check(raw, common + 'enchantments add', op)
        definitions = raw['enchantments']
        need(isinstance(definitions, dict) and 1 <= len(definitions) <= 128,
             'unbounded or empty list of declared enchantments')
        out['enchantments'] = {ident(k): provider(v) for k, v in definitions.items()}
        if 'add' in raw:
            out['add'] = boo(raw['add'], op)
    elif op == 'set_instrument':
        system = 'instrument_selection'
        check(raw, common + 'options', op)
        out['options'] = ingredient(raw['options'])
    elif op == 'filtered':
        system = 'item_metadata_predicate'
        check(raw, common + 'item_filter on_fail', op)
        need(raw['item_filter'] == {'predicates': {'minecraft:map_id': {}}}
             and raw['on_fail'] == {'type': 'minecraft:discard'}, 'unknown filtered loot item operation')
        out = {'predicate': 'has_map_id', 'on_false': 'discard'}
    elif op == 'exploration_map':
        system = 'world_locator'
        check(raw, common + 'destination decoration zoom search_radius skip_existing_chunks', op)
        for field in ('destination', 'decoration', 'zoom', 'search_radius', 'skip_existing_chunks'):
            if field not in raw:
                continue
            value = raw[field]
            out[field] = ({'destination': lambda x: ingredient(x), 'decoration': lambda x: ident(x),
                           'zoom': lambda x: integer(x, 'zoom', 0, 4),
                           'search_radius': lambda x: integer(x, 'search radius', 0, 1024),
                           'skip_existing_chunks': lambda x: boo(x, op)}[field])(value)
    elif op == 'set_name':
        system = 'translated_item_component'
        check(raw, common + 'target name', op)
        need(raw['target'] == 'item_name', 'unsupported deferred name target')
        name = raw['name']; check(name, 'translate', 'loot name')
        string = name['translate']
        need(isinstance(string, str) and len(string) <= 128 and bool(re.fullmatch(r'[a-z0-9._-]+', string)),
             'invalid loot translation key')
        out = {'target': 'item_name', 'translation_key': string}
    elif op == 'set_stew_effect':
        system = 'stew_effect_selection'
        check(raw, common + 'effects', op)
        rows = raw['effects']
        need(isinstance(rows, list) and 1 <= len(rows) <= 128, 'unbounded or empty loot stew effects')
        for row in rows:
            check(row, 'type duration', 'stew effect')
        out['effects'] = [{'effect': ident(r['type']), 'duration_argument': provider(r['duration'])} for r in rows]
    else:
        raise Unsupported('loot modifier ' + op)
    return {'op': 'requires_system', 'system': system, 'operation': op, 'parameters': out, 'conditions': known}


def requirements(value):
    if isinstance(value, dict):
        if value.get('op') == 'requires_system':
            yield value
        for v in value.values():
            yield from requirements(v)
    elif isinstance(value, list):
        for v in value:
            yield from requirements(v)


def materialize_group(reference, strict, total, enchantments=None, enchantment_tags=None, effects=None):
    require(isinstance(total, int) and total >= len(reference) and reference.keys() >= strict.keys(),
            'a previously normalised rule was omitted')
    require(all(reference[k] == v for k, v in strict.items()), 'a formerly executable rule changed')
    memo = {}

    def walk(k, active=frozenset()):
        require(k not in active and len(active) <= 48 and k in reference, 'invalid structural loot dependency')
        if k not in memo:
            table = reference[k]
            found = set()
            for call in requirements(table):
                found.add(call['system'])
                given = call['parameters']
                if call['system'] == 'enchantment_selection' and 'options' in given and enchantments is not None and enchantment_tags is not None:
                    require(all(s[1:] in enchantment_tags if s.startswith('#') else s in enchantments
                                for s in given['options']), 'missing enchantment name or tag in reference')
                if 'enchantments' in given and enchantments is not None:
                    require(given['enchantments'].keys() <= enchantments, 'missing applied enchantment name in reference')
                if 'effects' in given and effects is not None:
                    require(all(e['effect'] in effects for e in given['effects']), 'missing status-effect name in reference')
            for e in entries(table):
                if e['kind'] == 'table':
                    found.update(walk(e['table'], active | {k}))
            memo[k] = found
        return memo[k]

    rows = {k: {'requires': sorted(walk(k)), 'table': v} for k, v in sorted(reference.items())}
    require({k for k, v in rows.items() if not v['requires']} == strict.keys(),
            'structural format isolated an unexpected runtime difference')
    return {'definitions': total, 'parsed': len(reference), 'reference_only': len(reference) - len(strict),
            'runtime_definitions': len(strict), 'tables': rows}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-dir', type=Path, required=True, help='local pinned registries')
    parser.add_argument('--mcmeta', type=Path, required=True, help='clean checkout of pinned schema definitions')
    parser.add_argument('--output', type=Path, required=True, help='new directory outside Atomic')
    args = parser.parse_args()
    root = Path(__file__).resolve().parent
    try:
        require(not args.output.resolve().is_relative_to(root.parent), 'reference output cannot be inside Atomic')
        raw_manifest = read_json((root / 'java263_sources.json').read_bytes())['inputs']
        registry = names(read_json(read_pinned(args.source_dir, raw_manifest['item_keys'])), 'item')
        effects = set(names(read_json(read_pinned(args.source_dir, raw_manifest['effect_keys'])), 'effect'))
        enchantments = set(names(read_json(read_pinned(args.source_dir, raw_manifest['enchantment_keys'])), 'enchantment'))
        canonical = {x.removeprefix('minecraft:') for x in registry}
        wanted = {('minecraft:' + x) for x in canonical}
        effects = {'minecraft:' + v.removeprefix('minecraft:') for v in effects}
        enchantments = {'minecraft:' + v.removeprefix('minecraft:') for v in enchantments}
        require(git_object(args.mcmeta, 'rev-parse', 'HEAD').decode('ascii').strip() == SOURCE,
                'wrong mcmeta revision')
        require(not git_object(args.mcmeta, 'status', '--porcelain', '--untracked-files=all').strip(), 'modified source checkout')
        source, item_tags, predicates = exact_containers(args.mcmeta, wanted)
        base_pack, base_counts = normalise(args.mcmeta, canonical)
        ref_pack, ref_counts = normalise(args.mcmeta, canonical, on_unavailable=deferred_modifier)
        container_base, container_baseline = normalise_containers(source, wanted, item_tags, predicates)
        container_ref, container_counts = normalise_containers(source, wanted, item_tags, predicates, deferred_modifier)
        def fishing(pack):
            return {k: v for k, v in pack['loot'].items() if v['context'] == 'fishing'}
        tags = base_pack['enchantment_tags']
        require(set(enchantments) >= {x for choices in tags.values() for x in choices}, 'unknown enchantment in a pinned tag')
        domains = {
            'fishing': materialize_group(fishing(ref_pack), fishing(base_pack), base_counts['totals']['loot']['fishing'],
                                         enchantments, tags, effects),
            'containers': materialize_group(container_ref['loot'], container_base['loot'], container_baseline['definitions'],
                                             enchantments, tags, effects),
        }
        audit = {k: {col: value for col, value in group.items() if col != 'tables'} for k, group in domains.items()}
        payload = {'schema': SCHEMA, 'purpose': 'offline_reference_not_a_runtime_rule_packet', 'runtime_loadable': False,
                   'version': {'edition': 'java', 'name': RELEASE[0], 'protocol': RELEASE[1], 'data_version': RELEASE[2]},
                   'source': {'revision': SOURCE, 'schema_notes': SOURCE_SCHEMA}, 'domains': domains}
        errors = {'reference_fishing': ref_counts['rejected'].get('fishing', {}),
                  'reference_containers': container_counts['unsupported'],
                  'runtime_fishing': base_counts['rejected'].get('fishing', {}),
                  'runtime_containers': container_baseline['unsupported']}
        args.output.mkdir()
        for name, value in (('loot-reference-26.3.json', payload), ('coverage.json', {'counts': audit, 'first_blockers': errors})):
            with (args.output / name).open('x', encoding='utf-8', newline='\n') as stream:
                json.dump(value, stream, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(',', ':'))
                stream.write('\n')
        print(json.dumps(audit, sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError) as e:
        print(f'loot reference rejected: {e}', file=sys.stderr)
        return 2
    return 0


if __name__ == '__main__':
    sys.exit(main())
