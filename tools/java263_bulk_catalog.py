"""Assemble already-normalized Atomic 26.3 reference sections for explicit local use.

Input files are made by the existing independent projections. No network, JAR,
raw game assets, automatic activation, or output inside a Git worktree.
"""

import argparse
from collections import Counter
from functools import lru_cache
import hashlib
import json
from pathlib import Path
import re
import stat
import sys

LAYOUT = Path(__file__).resolve().parents[1] / 'atomic-client/assets/catalog-26.3-layout.json'
IDENTITY = {'edition': 'java', 'version': '26.3', 'protocol': 777, 'data_version': 5023}
SCHEMA = 'atomic-catalog-bulk-v1'
SECTION_CAP = 32 * 1024 * 1024
TOTAL_CAP = 128 * 1024 * 1024
ID = re.compile(r'minecraft:[a-z0-9_./-]+\Z')
SHORT = re.compile(r'[a-z0-9-]{1,64}\Z')


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def reject_constants(value):
    raise ValueError('not a JSON number: '+value)


def reject_duplicate_keys(pairs):
    known = {}
    for key, value in pairs:
        require(key not in known, 'duplicate JSON key')
        known[key]=value
    return known


def strict_json(raw):
    return json.loads(raw.decode('utf-8'), object_pairs_hook=reject_duplicate_keys,
                      parse_constant=reject_constants)


def relative_key(key):
    require(isinstance(key,str) and key!='manifest' and SHORT.fullmatch(key), 'invalid local section name')
    return key+'.json'


def reparse(metadata):
    return bool(getattr(metadata,'st_file_attributes',0) & 0x400)


def regular_dir(path):
    require(not path.is_symlink() and path.is_dir() and not reparse(path.lstat()), 'not an ordinary local directory')
    return path


def bounded_file(path, maximum):
    metadata=path.lstat()
    require(stat.S_ISREG(metadata.st_mode) and not reparse(metadata) and metadata.st_size<=maximum,
            'invalid or oversized local file: '+path.name)
    with path.open('rb') as file:
        data=file.read(maximum+1)
    require(len(data)<=maximum, 'local file exceeded its bound')
    return data


def section_shape(document, pointer, count):
    require(pointer == '' or pointer.startswith('/'), 'invalid count pointer')
    value=document
    for token in pointer.split('/')[1:]:
        value=value[token.replace('~1','/').replace('~0','~')]
    require(isinstance(value,(list,dict)) and len(value)==count,'row count does not match layout')
    if isinstance(value,list):
        identities=set()
        for row in value:
            if isinstance(row,dict) and isinstance(row.get('key',row.get('id')),str):
                identity=(row.get('kind'),row.get('key',row.get('id')))
            else:
                identity=(None,json.dumps(row,sort_keys=True,allow_nan=False))
            require(identity not in identities,'duplicate rows in section')
            identities.add(identity)
    return len(value)


def exact_section(folder, spec):
    name=relative_key(spec['name'])
    require(name==spec['file'] and 0<spec['bytes']<=spec['max_bytes']<=SECTION_CAP,'invalid section metadata')
    raw=bounded_file(folder/name,spec['max_bytes'])
    require(len(raw)==spec['bytes'] and hashlib.sha256(raw).hexdigest()==spec['sha256'],
            'section size or digest does not match: '+spec['name'])
    data=strict_json(raw)
    section_shape(data,spec['count_pointer'],spec['rows'])
    return raw,data


def canonical_state(block, properties):
    require(ID.fullmatch(block), 'unknown namespace in state')
    return block+('['+','.join(f'{key}={value}' for key,value in sorted(properties.items()))+']' if properties else '')


def keyed(rows):
    out={row['key']:row for row in rows}
    require(len(out)==len(rows),'duplicate registry identities')
    return out


def namespaced_keys(sequence):
    require(all(isinstance(k,str) and ID.fullmatch(k) for k in sequence),'invalid registry key')
    return set(sequence)


def validate_tags(tags, members):
    namespaced_keys(tags)
    for tag in tags.values():
        require(isinstance(tag,list) and all(isinstance(s,str) and (s[1:] in tags if s.startswith('#') else s in members) for s in tag),
                'unresolved tag selection')
    visited=set()
    def visit(key, path=()):
        require(key not in path and len(path)<32,'cyclic or overlong tag inheritance')
        if key in visited:return
        for x in tags[key]:
            if x.startswith('#'):visit(x[1:],(*path,key))
        visited.add(key)
    for key in tags:visit(key)


def verify_states(d):
    blocks=keyed(d['blocks']);items=keyed(d['items']);states=keyed(d['states']);geometry=d['geometry']
    namespaced_keys(blocks); namespaced_keys(items)
    for rows in (blocks,items,states):
        ports=[entry['wire_id'] for entry in rows.values()]
        require(all(type(i) is int and i>=0 for i in ports) and len(ports)==len(set(ports)), 'invalid session-only wire id')
    require(set(states)==set(geometry),'geometry and canonical state identities differ')
    by_block=Counter(); defaults={}
    for key,state in states.items():
        group=state['block']; block=blocks.get(group); props=state['properties']
        require(block is not None and canonical_state(group,props)==key and set(props)==set(block['properties'])
                and all(v in block['properties'][k] for k,v in props.items()),'unrecognized block state properties')
        by_block[group]+=1
        if state['default']:
            require(group not in defaults,'more than one default state')
            defaults[group]=key
    require(all(by_block[k]==row['state_count'] and defaults.get(k)==row['default'] for k,row in blocks.items()),
            'default state or family size differs')
    require(all(row['corresponding_item'] is None or row['corresponding_item'] in items for row in blocks.values()),'unknown block item')
    require(all(row['corresponding_block'] is None or row['corresponding_block'] in blocks for row in items.values()),'unknown item block')
    require(set(d['block-properties'])==set(blocks) and set(d['item-properties'])==set(items),'property registry coverage differs')
    require(set(d['item-components']['items'])==set(items),'component registry coverage differs')
    require(set(d['tool-components'])==set(d['tool-mining']['tools']) and set(d['tool-components'])<=set(items),
            'tool identity or component coverage differs')
    require(set(d['tool-mining']['requires_tool'])==set(blocks),'drop-tool flag coverage differs')
    validate_tags(d['block-tags'],set(blocks))
    for tool in d['tool-components'].values():
        for rule in tool['rules']:
            selector=rule['selector']
            require((selector[1:] in d['block-tags'] if selector.startswith('#') else selector in blocks),
                    'tool selector targets unknown block or tag')
    require(set(d['effect-ids'])==set(d['item-components']['effects']), 'effect reference coverage differs')
    require(set(d['enchantment-ids'])==set(d['enchantment-definitions']['enchantments']), 'enchantment reference coverage differs')
    require({(a['kind'],a['key']) for a in d['art-index']}==({('block',k) for k in blocks}|{('item',k) for k in items}),
            'an art identity is duplicated or not linked to the registry')
    return set(blocks),set(items),len(states)


def important_metrics(d):
    blocks,items,n_states=verify_states(d)
    rules=d['ordinary-rules']; containers=d['container-rules']; declarations=d['loot-declarations']['domains']; records=d['recipe-coverage']
    require(set(rules['items'])==items and set(containers['items'])==items,'rule packet item registry differs')
    validate_tags(rules['item_tags'],items)
    validate_tags(rules['enchantment_tags'],set(d['enchantment-ids']))
    cohorts=[set(rules['recipes']),set(d['brewing']['rules']),set(d['transforms']['rules']),set(d['stews']['rules'])]
    merged=set.union(*cohorts)
    require(len(merged)==sum(map(len,cohorts)) and not merged.intersection(records['unmodeled'])
            and merged|set(records['unmodeled'])==set(d['recipe-index']),'recipe cohorts overlap or lose registered IDs')
    require(not containers['recipes'] and all(row['context']=='container' for row in containers['loot'].values()),
            'container-only packet changes its context')
    loot_categories=Counter(x['context'] for x in rules['loot'].values())
    expect_blocks={key.replace('minecraft:','minecraft:blocks/',1) for key,value in d['loot-index'].items() if value['status']=='index_only'}
    require(expect_blocks=={key for key,rule in rules['loot'].items() if rule['context']=='block'},'block loot index/strict contents disagree')
    require(set(d['loot-index'])==blocks,'block loot index does not describe every block')
    entity_roots={'minecraft:'+k.split(':entities/',1)[1].split('/')[0] for k,v in rules['loot'].items() if v['context']=='entity'}
    require(entity_roots<=set(d['entity-ids']['keys']),'entity loot contains an unknown entity root')
    require(set(containers['loot'])<=set(declarations['containers']['tables']) and
            {x for x,v in rules['loot'].items() if v['context']=='fishing'}<=set(declarations['fishing']['tables']),
            'strict loot is not a subset of its declarative table group')
    kinds=Counter(v['kind'] for v in rules['recipes'].values())
    return {
        'blocks':len(blocks),'block_states':n_states,'static_shapes':len(d['geometry']),
        'states_unknown_emission':sum(r.get('lightEmission') is None for r in d['geometry'].values()),
        'items':len(items),'attribute_ids':len(d['item-components']['attributes']),
        'block_tags':len(d['block-tags']),'item_tags':len(rules['item_tags']),'enchantment_tags':len(rules['enchantment_tags']),
        'tools':len(d['tool-components']),'tool_block_pairs_with_facts':d['tool-mining']['coverage']['matched_pairs'],
        'fluid_ids':len(d['fluid-ids']),'effect_ids':len(d['effect-ids']),'enchantment_ids':len(d['enchantment-ids']),
        'recipe_ids':len(d['recipe-index']),'recipe_structures':len(merged), 'recipe_shapes_strict':kinds['shaped'],
        'recipe_shapeless_strict':kinds['shapeless'],'recipe_processors_strict':kinds['processing'],
        'recipe_brewing_structural':len(cohorts[1]),'recipe_transforms_structural':len(cohorts[2]),'recipe_stews_structural':len(cohorts[3]),
        'recipes_dynamic_unmodeled':len(records['unmodeled']),
        'strict_recipes_explicit_remainders':sum(v.get('remainders') is not None for v in rules['recipes'].values()),
        'block_loot_tables_strict':loot_categories['block'],'entity_loot_tables_strict':loot_categories['entity'],
        'container_loot_tables_declared':len(declarations['containers']['tables']),'container_loot_tables_strict':len(containers['loot']),
        'fishing_loot_tables_declared':len(declarations['fishing']['tables']),'fishing_loot_tables_strict':loot_categories['fishing'],
        'entity_type_ids':len(d['entity-ids']['keys']),'block_entity_type_ids':len(d['block-entity-ids']['keys']),
        'biome_ids':len(d['biome-ids']['keys']),'dimension_type_ids':len(d['dimension-type-ids']['keys']),
        'structure_ids':len(d['structure-ids']['keys']),'noise_setting_ids':len(d['noise-setting-ids']['keys']),
        'cooking_fuel_facts':len(d['fuel-profiles']['cooking']),'brewing_fuel_facts':len(d['fuel-profiles']['brewing']),
        'art_rows_no_assets':len(d['art-index']),'enchantment_eligibility_records':len(d['enchantment-eligibility']['rows']),
        'runtime_features_activated_by_import':0,'java_gameplay_measurements_in_packet':0,
    }


def target_of(name, data):
    # Collections without their own version are pinned individually alongside
    # the registry provenance. A section schema version is not a Java version.
    if not isinstance(data,dict):return
    marker=data.get('target',data.get('version'))
    if isinstance(marker,dict):
        normalized=dict(marker)
        if 'world_version' in normalized:normalized['data_version']=normalized.pop('world_version')
        if name=='loot-declarations' and data.get('schema')=='atomic_loot_reference_v1' and set(normalized)=={'edition','name','protocol','data_version'}:
            # This existing owned structural format names the release 'name'.
            normalized['version']=normalized.pop('name')
        require(normalized==IDENTITY,'foreign Java data target in '+name)
    elif isinstance(marker,str):
        require(marker==IDENTITY['version'],'foreign Java version in '+name)


def build(input_dir, output):
    source=regular_dir(input_dir)
    raw_layout=bounded_file(LAYOUT,256*1024)
    layout=strict_json(raw_layout)
    require(layout['schema']==SCHEMA and layout['target']==IDENTITY,'invalid expected catalog layout')
    specs=layout['sections']
    names=[s['name'] for s in specs]
    require(0<len(specs)<=128 and len(set(names))==len(names) and sum(s['bytes'] for s in specs)<=TOTAL_CAP,'invalid layout count/size or duplicate sections')
    data={};payload={}
    for spec in specs:
        raw, value=exact_section(source,spec)
        target_of(spec['name'],value)
        data[spec['name']]=value
        payload[spec['file']]=raw
    metrics=important_metrics(data)
    diff=sorted(k for k in set(metrics)|set(layout['summary']) if metrics.get(k)!=layout['summary'].get(k))
    require(not diff,'unexpected catalog metrics: '+', '.join(diff))
    parent=regular_dir(output.parent.resolve())
    require(not any((p/'.git').exists() for p in (parent,*parent.parents)), 'output must not be in a Git worktree')
    # New local directory only. Manifest is written last; a partial write can
    # never be mistaken for an imported catalogue by the Rust reader.
    output.mkdir()
    for filename,raw in payload.items():
        with (output/filename).open('xb') as file:file.write(raw)
    with (output/'manifest.json').open('xb') as file:file.write(raw_layout)
    return len(specs),sum(len(b) for b in payload.values()),metrics


def main():
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument('verified_inputs',type=Path)
    cli.add_argument('new_output_directory',type=Path)
    a=cli.parse_args()
    try:
        n,bytes_,metrics=build(a.verified_inputs,a.new_output_directory)
        print(json.dumps({'datasets':n,'dataset_bytes':bytes_,'catalog_summary':metrics},sort_keys=True))
    except (OSError,ValueError,TypeError,KeyError,IndexError) as err:
        print(f'Bulk catalogue rejected: {err}',file=sys.stderr)
        return 2
    return 0


if __name__=='__main__':
    sys.exit(main())
