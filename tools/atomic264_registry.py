"""Compile numeric registry facts only. Offline input; no JAR is shipped or executed."""
import argparse
import hashlib
import itertools
import json
from pathlib import Path
import re
import zipfile

INPUT_SHA = (
    'e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb',
    '5096999023c9363c4e425b7e881be11b0d4494a2cc25742556f9f51dc5a31367',
    'fd0c00b3cd1a7a089e5ff0cc59b69a0295307aeed247654ffd7437260925cb2e',
)
KEY = r'minecraft:[a-z0-9_./-]+'
VERSION = ('26.4', 778, 5136, '104.0', '129.0')


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, 'duplicate key: ' + key)
        result[key] = value
    return result


def ordered(rows):
    data = sorted(rows.items(), key=lambda p: p[1]['id'])
    require([r['id'] for _, r in data] == list(range(len(data))), 'duplicate/sparse registry IDs')
    require(all(re.fullmatch(KEY, k) for k, _ in data), 'invalid resource key')
    return data


def item_reference(go):
    require(go.startswith('// Code generated for Minecraft 26.4 (Protocol 778);'), 'wrong Go version')
    records = {}
    for idx, key, body in re.findall(r'^\t(\d+): \{ // ('+KEY+r')\n(.*?)^\t\},$', go, re.M | re.S):
        stacks = re.findall(r'^\t\tMaxStackSize:\s*(\d+),$', body, re.M)
        damage = re.findall(r'^\t\tMaxDamage:\s*(\d+),$', body, re.M)
        require(key not in records and len(stacks) == 1 and len(damage) <= 1, 'ambiguous item: '+key)
        records[key] = (int(idx), int(stacks[0]), int(damage[0]) if damage else 0)
    return records


def remainders(go, by_key):
    require(go.startswith('// Code generated for Minecraft 26.4 (Protocol 778);'), 'wrong Go version')
    result = {}
    table = re.fullmatch(r'.*?var craftingRemainders = map\[int32\]int32\{\n(.*?)\n\}\s*', go, re.S)
    require(table is not None, 'missing remainders')
    for line in table[1].splitlines():
        m = re.fullmatch(r'\s*(\d+):\s*(\d+), // ('+KEY+r') -> ('+KEY+r')', line)
        require(m is not None, 'unrecognized remainder row')
        i, j, a, b = m.groups()
        require(a not in result and by_key[a][0] == int(i) and by_key[b][0] == int(j), 'remainder ID/key mismatch')
        result[a] = int(j)
    return result


def resolve_tags(tags, ids):
    memo, visiting = {}, set()
    def get(key):
        require(key not in visiting, 'tag cycle: '+key)
        if key in memo:
            return memo[key]
        require(key in tags, 'missing tag: '+key)
        visiting.add(key)
        out = set()
        for entry in tags[key]['values']:
            if entry.startswith('#'):
                out.update(get(entry[1:]))
            else:
                require(entry in ids, 'tag references missing key: '+entry)
                out.add(ids[entry])
        visiting.remove(key)
        memo[key] = sorted(out)
        return memo[key]
    return {k:get(k) for k in sorted(tags)}


def block_record(key, row, seen):
    # The compact mixed-radix encoding is ONLY used after checking each explicitly
    # listed state ID against the ordered domains in this very version.
    props = list((row.get('properties') or {}).items())
    require([k for k,_ in props] == sorted(k for k,_ in props) and all(v and len(v)==len(set(v)) for _,v in props), 'invalid property domains '+key)
    states = row['states']
    base = min(v['stateId'] for v in states.values())
    n = 0
    for n, vals in enumerate(itertools.product(*(vs for _,vs in props)),1):
        label = '[' + ','.join(k+'='+v for (k,_),v in zip(props,vals)) + ']'
        require(label in states and states[label]['stateId'] == base+n-1, 'unrepresentable state '+key+label)
    ids = set(range(base,base+n))
    require(n == len(states) and row['defaultStateId'] in ids and not seen.intersection(ids), 'bad state range '+key)
    seen.update(ids)
    return [key,base,row['defaultStateId'],props]


def build(archive, items_file, remainders_file):
    for path, digest in zip([archive,items_file,remainders_file], INPUT_SHA):
        require(hashlib.sha256(path.read_bytes()).hexdigest()==digest, 'input digest mismatch '+str(path))
    independent = item_reference(items_file.read_text('utf-8'))
    remaining = remainders(remainders_file.read_text('utf-8'), independent)
    with zipfile.ZipFile(archive) as jar:
        def data(name):
            filename = 'net/minestom/data/'+name+'.json'
            require(jar.namelist().count(filename)==1, 'missing or duplicated source: '+name)
            return json.loads(jar.read(filename), object_pairs_hook=unique)
        constants = data('constants')
        require(tuple(constants[k] for k in ('name','protocol','world','resourcepack','datapack'))==VERSION,'wrong source release')
        items, blocks, entities = ordered(data('item')), ordered(data('block')), ordered(data('entity_type'))
        require(set(k for k,_ in items)==set(independent), 'item registries disagree')
        output = []
        for key,row in items:
            c=row['components']; stack=c['minecraft:max_stack_size']; wear=c.get('minecraft:max_damage',0)
            require(independent[key]==(row['id'],stack,wear) and 1<=stack<=99 and (wear==0 or stack==1), 'item facts disagree: '+key)
            output.append([key,stack,wear,remaining.get(key)])
        seen=set(); block_rows=[block_record(k,r,seen) for k,r in blocks]
        require(seen==set(range(len(seen))), 'unmapped state ID')
        btags=resolve_tags(data('tags/block'),{k:r['id'] for k,r in blocks})
        itags=resolve_tags(data('tags/item'),{k:r['id'] for k,r in items})
    return {'version':list(VERSION), 'states':len(seen),'items':output,'blocks':block_rows,
            'entities':[[k,r['width'],r['height'],r['eyeHeight']] for k,r in entities],
            'block_tags':btags,'item_tags':itags}


def encode(data):
    # One row per line for reproducible, readable Git diffs without high indentation overhead.
    chunks=[]
    for k,v in data.items():
        if k in ('items','blocks','entities'):
            text='[\n'+',\n'.join(json.dumps(row,separators=(',',':')) for row in v)+'\n]'
        elif k.endswith('_tags'):
            text='{\n'+',\n'.join(json.dumps(key)+':'+json.dumps(vals,separators=(',',':')) for key,vals in v.items())+'\n}'
        else: text=json.dumps(v,separators=(',',':'))
        chunks.append(json.dumps(k)+':'+text)
    return ('{\n'+',\n'.join(chunks)+'\n}\n').encode()


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('minestom_jar','go_items','go_remainders','output'): p.add_argument(n,type=Path)
    a=p.parse_args(); a.output.write_bytes(encode(build(a.minestom_jar,a.go_items,a.go_remainders)))
