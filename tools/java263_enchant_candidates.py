"""Offline selector preflight, not a probability calculator or runnable loot table."""
from collections import Counter
from functools import lru_cache

from java263_catalog import require
from java263_loot_reference import requirements


def closure(graph, known):
    @lru_cache(maxsize=4096)
    def walk(k, active=frozenset()):
        require(k not in active and len(active) <= 48, 'tag cycle or depth exceeded')
        require(k in graph, f'unknown selector tag {k}')
        values = graph[k]
        require(isinstance(values, list) and all(isinstance(v, str) for v in values),
                'invalid selector tag')
        result = set()
        for v in values:
            if v.startswith('#'):
                result.update(walk(v[1:], active | {k}))
            else:
                require(v in known, f'unknown selector key {v}')
                result.add(v)
        return frozenset(result)

    def options(values):
        require(isinstance(values, list) and values and all(isinstance(k, str) for k in values),
                'invalid enchantment selector options')
        total = set()
        for value in values:
            if value.startswith('#'):
                total.update(walk(value[1:]))
            else:
                require(value in known, f'unknown selector key {value}')
                total.add(value)
        return total

    return options


def capture(reference, definitions, item_tags, enchantment_tags, items):
    require((reference.get('schema'), reference.get('version'), reference.get('runtime_loadable'))
            == ('atomic_loot_reference_v1', {'name': '26.3', 'edition': 'java',
                                                   'protocol': 777, 'data_version': 5023}, False), 'bad reference/schema version')
    item_options, enchant_options = closure(item_tags, items), closure(enchantment_tags, set(definitions))
    paths = []
    summary = Counter()

    def read_row(f, row, trail, previous, table, domain):
        require(row.get('kind') == 'item' and isinstance(row.get('item'), str),
                'enchantment selector requires a direct item output')
        item = row['item']
        require(item in items, 'unknown rule host item')
        require(all(p.get('op') in ('set_count', 'set_damage') for p in previous),
                'earlier component transform changes the known rule context')
        data = f['parameters']
        op = f['operation']
        declared = enchant_options(data.get('options'))
        # Known 26.3 data always has candidates; do not guess an empty selector's runtime semantics.
        require(declared, 'empty resolved enchantment options')
        if op == 'enchant_randomly':
            compat = data.get('only_compatible', True)
            require(type(compat) is bool, 'unverified compatibility flag')
            if not compat:
                allowed, basis = declared, 'selector_disabled'
            elif item == 'minecraft:book':
                allowed, basis = declared, 'book_exception'
            else:
                def supports(key):
                    selector = definitions[key]['supported_items']
                    if 'tag' in selector:
                        options = item_options(['#' + selector['tag']])
                    else:
                        options = item_options(selector['values'])
                    return item in options
                allowed = {k for k in declared if supports(k)}
                basis = 'supported_item_selector'
            summary['random'] += 1
            summary['random_nonempty'] += bool(allowed)
            summary['excluded_by_compatibility'] += len(allowed) != len(declared)
        elif op == 'enchant_with_levels':
            allowed, basis = None, 'levels_algorithm_unverified'
            summary['levels'] += 1
        else:
            require(False, 'unrecognised enchantment selection call')
        paths.append({
            'table': table, 'domain': domain, 'path': trail, 'item': item,
            'operation': op, 'declared': sorted(declared),
            'eligible': None if allowed is None else sorted(allowed),
            'eligibility_basis': basis, 'nominal_enchantment_max': {
                key: definitions[key]['max_level'] for key in sorted(allowed if allowed is not None else declared)
            }, 'probability': None,
        })

    def traverse(node, trail, table, domain):
        functions = node.get('functions', [])
        for i, f in enumerate(functions):
            if f.get('system') == 'enchantment_selection':
                read_row(f, node, f'{trail}/functions/{i}', functions[:i], table, domain)
        for group in ('pools', 'entries', 'children'):
            for i, k in enumerate(node.get(group, [])):
                traverse(k, f'{trail}/{group}/{i}', table, domain)

    count = 0
    for domain, group in sorted(reference['domains'].items()):
        require(domain in ('containers', 'fishing'), 'unverified rule domain')
        for table, doc in sorted(group['tables'].items()):
            seen = len(paths)
            value = doc['table']
            expected = sum(x['system'] == 'enchantment_selection' for x in requirements(value))
            traverse(value, '', table, domain)
            require(len(paths) - seen == expected, 'selector outside audited direct output')
            count += expected
    return {'schema': 'atomic_enchantment_candidates_v1', 'version': '26.3',
            'runtime_loadable': False, 'rows': paths, 'coverage': {**summary, 'operations': count}}


def main():
    import argparse
    import hashlib
    import json
    from pathlib import Path
    import sys
    from zipfile import BadZipFile
    from java263_catalog import read_json, tag_graph
    from java263_enchantment_facts import exact_sources, enchantment_facts
    import java263_catalog

    ref_sha = '8eca6e33cfe176c58aa5716c6087297451b949f6feb3c4662ec194268b9018b1'
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--source-dir', type=Path, required=True)
    p.add_argument('--reference', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    a = p.parse_args()
    tool = Path(java263_catalog.__file__).resolve().parent
    try:
        require(not a.output.resolve().is_relative_to(tool.parent),
                'keep the computed test reference outside Atomic')
        require(a.reference.is_file() and a.reference.stat().st_size <= 16 * 1024 * 1024,
                'invalid reference file')
        payload = a.reference.read_bytes()
        require(hashlib.sha256(payload).hexdigest() == ref_sha, 'unexpected structural reference fingerprint')
        manifest = read_json((tool / 'java263_sources.json').read_bytes())
        src = exact_sources(a.source_dir, manifest)
        ench = enchantment_facts(src)['enchantments']
        items = set(src['items'])
        it = tag_graph(src['item_tags'], items)
        et = tag_graph(src['enchantment_tags'], set(ench))
        out = capture(read_json(payload), ench, it, et, items)
        require(out['coverage']['operations'] == 84 and out['coverage']['random'] == 50
                and out['coverage']['levels'] == 34, 'unexpected exact-version coverage')
        with a.output.open('x', encoding='utf-8', newline='\n') as f:
            f.write(json.dumps(out, sort_keys=True, allow_nan=False, separators=(',', ':')) + '\n')
        print(json.dumps(out['coverage'], sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError, BadZipFile) as exc:
        print(f'enchantment preflight rejected: {exc}', file=sys.stderr)
        return 2
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
