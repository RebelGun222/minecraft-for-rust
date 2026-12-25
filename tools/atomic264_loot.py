"""Cross-check four pinned 26.4 loot groups and derive a categorical index.
Only an exact, small, non-explosion block-drop subset is executable.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import subprocess
import zipfile

from atomic264_registry import INPUT_SHA, VERSION, require, unique

COMMIT='7161196877ca83314bf2ebf209f4def73fe0456f'
GROUPS={'blocks':'block','entities':'entity','chests':'chest','gameplay':'gameplay'}
PREFIX='data/minecraft/loot_table/'
KEY=re.compile(r'minecraft:[a-z0-9_./-]+\Z')
ALLOWED_CONTEXT={'blocks':{'minecraft:block'},'entities':{'minecraft:entity'},
                 'chests':{'minecraft:chest'},'gameplay':{'minecraft:fishing','minecraft:gift','minecraft:barter'}}

def digest(value):
    return hashlib.sha256(json.dumps(value,sort_keys=True,separators=(',',':'),allow_nan=False).encode()).hexdigest()

def first_difference(a,b,path='$'):
    """Identify first concrete structural difference, or None."""
    if type(a)!=type(b):
        return {'path':path,'left_type':type(a).__name__,'right_type':type(b).__name__}
    if isinstance(a,dict):
        if a.keys()!=b.keys():
            return {'path':path,'left_only':sorted(a.keys()-b.keys()),'right_only':sorted(b.keys()-a.keys())}
        for k in sorted(a):
            d=first_difference(a[k],b[k],path+'.'+k)
            if d:return d
    elif isinstance(a,list):
        if len(a)!=len(b): return {'path':path,'left_len':len(a),'right_len':len(b)}
        for i,(x,y) in enumerate(zip(a,b)):
            d=first_difference(x,y,f'{path}[{i}]')
            if d:return d
    elif a!=b:
        return {'path':path,'left':a,'right':b}
    return None

def summarize(table):
    counts={k:Counter() for k in ('entry_types','conditions','modifiers','typed_nodes','table_references')}
    pools=0
    def names(kind,node):
        for n in node if isinstance(node,list) else [node]:
            if isinstance(n,str):
                require(bool(KEY.fullmatch(n)),f'invalid {kind} ref')
                counts[kind]['ref:'+n]+=1
            else:
                op=n.get('type') if isinstance(n,dict) else None
                require(isinstance(op,str) and KEY.fullmatch(op),f'invalid {kind} node')
                counts[kind][op]+=1
                if kind=='conditions':
                    for child in ('terms','term'):
                        if child in n:names(kind,n[child])
                if kind=='modifiers':
                    for child in ('on_fail','on_success'):
                        if child in n:names(kind,n[child])
                if kind=='entry_types' and 'children' in n:names(kind,n['children'])
    def walk(v):
        nonlocal pools
        if isinstance(v,dict):
            if 'type' in v:
                require(isinstance(v['type'],str),'non-string typed node')
                counts['typed_nodes'][v['type']]+=1
                if v['type']=='minecraft:loot_table':
                    require(isinstance(v.get('value'),str) and KEY.fullmatch(v['value']),'unknown table ref structure')
                    counts['table_references'][v['value']]+=1
            for k,x in v.items():
                if k=='pools':
                    require(isinstance(x,list),'invalid pools')
                    pools+=len(x)
                elif k=='entries':names('entry_types',x)
                elif k=='condition':names('conditions',x)
                elif k=='modifier':names('modifiers',x)
                walk(x)
        elif isinstance(v,list):
            for x in v:walk(x)
    walk(table)
    return {'pools':pools,**{k:dict(sorted(v.items())) for k,v in counts.items()}}

def execution(block,table,block_facts,item_facts):
    """Admission by complete structural equality. Extra fields always reject."""
    if block not in block_facts or block not in item_facts:
        return None,'not a block/item self pair'
    base={'type':'minecraft:block','random_sequence':'minecraft:blocks/'+block.split(':',1)[1]}
    entry={'type':'minecraft:item','name':block}
    simple={**base,'pools':[{'rolls':1,'entries':[entry]}]}
    ordinary={**base,'pools':[{'rolls':1,'entries':[entry],'condition':{'type':'minecraft:survives_explosion'}}]}
    slab={**base,'pools':[{'rolls':1,'entries':[{
        **entry,'modifier':[{'type':'minecraft:set_count','count':2,
          'condition':{'type':'minecraft:match_block','blocks':block,'state':{'type':'double'}}},
          {'type':'minecraft:explosion_decay'}]}]}]}
    if first_difference(table,simple) is None or first_difference(table,ordinary) is None:
        return 'self_one',None
    if first_difference(table,slab) is None:
        props=block_facts[block].get('properties') or {}
        if set(props.get('type',[]))=={'top','bottom','double'}:
            return 'slab_state',None
    # A compact diagnostic, not partial execution: the first actual structural
    # difference from the admitted non-explosion self-drop pattern.
    d=first_difference(ordinary,table)
    return None,'unsupported table structure at '+d['path']

def build(jar,reference):
    require(hashlib.sha256(jar.read_bytes()).hexdigest()==INPUT_SHA[0],'wrong Minestom archive')
    def git(*args):
        return subprocess.check_output(['git','-C',str(reference),*args])
    require(git('rev-parse','HEAD').decode().strip()==COMMIT,'wrong mcmeta commit')
    require(not git('status','--porcelain','--',PREFIX).strip(),'modified loot source')
    paths=git('ls-tree','-r','--name-only','HEAD',PREFIX).decode().splitlines()
    by_group={}
    all_refs=set()
    for path in paths:
        require(path.startswith(PREFIX) and path.endswith('.json'),'unexpected source path')
        rest=path[len(PREFIX):-5]
        require(KEY.fullmatch('minecraft:'+rest),'invalid canonical path')
        group,key=rest.split('/',1)
        by_group.setdefault(group,{})['minecraft:'+key]=path
        all_refs.add('minecraft:'+rest)
    index={}
    stats={}
    with zipfile.ZipFile(jar) as archive:
        def data(name):
            path='net/minestom/data/'+name+'.json'
            require(archive.namelist().count(path)==1,'missing or duplicated '+path)
            return json.loads(archive.read(path),object_pairs_hook=unique)
        constants=data('constants')
        require(tuple(constants[k] for k in ('name','protocol','world','resourcepack','datapack'))==VERSION,'wrong source release')
        blocks=data('block');items=data('item')
        for group,kind in GROUPS.items():
            left=by_group[group]
            right=data('loot_tables/'+kind+'_loot_tables')
            require(all(KEY.fullmatch(k) for k in right),'invalid Minestom loot key')
            common=left.keys()&right.keys()
            first=None
            exact=0
            supported=Counter()
            for key in sorted(common):
                src=json.loads((reference/left[key]).read_bytes(),object_pairs_hook=unique)
                other=right[key]
                d=first_difference(src,other)
                if d is not None:
                    if first is None:first={'key':key,**d}
                else:exact+=1
                require(src['type'] in ALLOWED_CONTEXT[group],'wrong loot context '+key)
                row=summarize(src)
                require(set(row['table_references'])<=all_refs,'missing referenced loot table for '+key)
                full='minecraft:'+group+'/'+key.removeprefix('minecraft:')
                mode,reason=execution(key,src,blocks,items) if group=='blocks' and d is None else (None,'not an admitted block context or source divergence')
                if mode:supported[mode]+=1
                row.update(context=src['type'],sha256=digest(src),mode=mode,reason=reason)
                index[full]=row
            stats[group]={'mcmeta':len(left),'minestom':len(right),'common':len(common),'exact':exact,
                          'missing_minestom':sorted(left.keys()-right.keys()),'additional_minestom':sorted(right.keys()-left.keys()),
                          'first_divergence':first,'admitted':dict(supported)}
    # Other upstream loot groups are visible as counts, not compared or imported.
    return {'version':'26.4','reference':COMMIT,'minestom_sha256':INPUT_SHA[0],
            'groups':stats,'uncompared_mcmeta_groups':{k:len(v) for k,v in sorted(by_group.items()) if k not in GROUPS},
            'tables':index}

def encode(facts):
    return (json.dumps(facts,sort_keys=True,separators=(',',':'),allow_nan=False)+'\n').encode()

def runtime_modes(facts, registry):
    """One ASCII byte per declared block, not table text; ordering is the verified numeric block ID."""
    require(facts['version'] == '26.4' and tuple(registry['version']) == VERSION,'wrong runtime input version')
    mode={None:b'?', 'self_one':b'S','slab_state':b'L'}
    values=[]
    for row in registry['blocks']:
        key=row[0]
        require(key.startswith('minecraft:'),'unknown namespace')
        table=facts['tables'].get('minecraft:blocks/'+key[len('minecraft:'):])
        values.append(b'-' if table is None else mode[table['mode']])
    require(len(values)==1311 and values.count(b'S')==723 and values.count(b'L')==106
            and values.count(b'?')==397, 'runtime mode coverage changed')
    return b''.join(values)+b'\n'

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('minestom_jar','reference','output'):p.add_argument(name,type=Path)
    p.add_argument('--registry',type=Path)
    p.add_argument('--runtime-modes',type=Path)
    a=p.parse_args()
    require(bool(a.registry)==bool(a.runtime_modes),'pass registry and runtime-modes together')
    facts=build(a.minestom_jar,a.reference)
    a.output.write_bytes(encode(facts))
    if a.runtime_modes:
        a.runtime_modes.write_bytes(runtime_modes(facts,json.loads(a.registry.read_bytes())))
    print(json.dumps({k:v for k,v in facts.items() if k!='tables'},sort_keys=True,indent=2))
