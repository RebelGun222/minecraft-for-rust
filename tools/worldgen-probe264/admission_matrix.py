#!/usr/bin/env python3
"""Read-only named admission audit for the six exact source probe chunks.

A registry/shape/loot fact is not a wired mechanic or permission to import a
world. This file deliberately keeps the host admission policy separate from
observed donor IDs and status counts. No user worlds are supported.
"""
import argparse
import bisect
import collections
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parent
ASSETS = ROOT.parents[1] / 'atomic-client/assets'
PIN = '4ac206015d13bf7475ecbd3648a648ca767d7bae'
BASE = 'e6e1667b9ddc7aefead4ac81709bca513aecaee2'  # host evidence snapshot, before separately integrated geology/ore work
BLOCK_SHA = '9021898f43c104cd5ef601785229e4083071ab73654aa695625e121012252231'

# name, group, candidates (unresolved alternatives stay separate), exact
# donor→Java properties or None, current host scope, narrow next dependency.
POLICY = {
    0: ('AIR','empty',['air'],{},'host_empty','No stored block; registry item 0 is an empty sentinel, no obtainable item/loot. Keep absence, never unknown-to-air.'),
    1: ('STONE','rocks',['stone'],{},'host_plain','Existing Material::Stone; own pixels, plain loot/placement/save. Generated column/world admission remains separate.'),
    2: ('DIRT','surface',['dirt'],{},'blocked_runtime','Existing legacy Dirt renders and saves, but ordinary drop is null; connect exact plain self loot, placeable item/route and tested behavior.'),
    3: ('GRASS','surface',['grass_block'],{'snowy':'false'},'blocked_runtime','Existing legacy Grass visual/occupancy and null drop; nonsnowy candidate only, full snow/grass-spread/tool behavior not admitted.'),
    4: ('SAND','falling',['sand'],{},'blocked_runtime','Plain loot/shape facts exist; need own visual, ordinary ID/item and gravity/update behavior, not a static cube.'),
    5: ('WOOD','tree',['oak_log'],{'axis':'y'},'conditional_host','Pinned stamp_tree explicitly oak-like and trunk vertical; donor generic Wood is not a species tag. Existing Atomic oak log axis/loot/own art can host this narrow mapping, not a verified entire tree.'),
    6: ('LEAVES','tree',['oak_leaves'],None,'blocked_state','Oak-like canopy is a candidate, but donor generic Leaves has no mapped distance/persistent/waterlogged, decay or shears/drop logic.'),
    7: ('WATER','fluid',['water'],None,'blocked_state','Donor default byte is not a verified Java fluid level; flowing source, shape/update/collision and own art missing.'),
    9: ('COAL_ORE','ore',['coal_ore'],{},'blocked_runtime','Atomic legacy Ore visual key (fallback when no pack); ordinary save decode explicitly excludes CoalOre in this host revision. Actual plain adapter and ordinary acquisition/persistence/XP required.'),
    18: ('GRAVEL','falling',['gravel'],{},'blocked_runtime','Gravity/update behavior, stochastic flint loot, own visual and ordinary block/item/codec needed; no plain self drop shortcut.'),
    28: ('POPPY','plants',['poppy'],{},'blocked_runtime','Self loot table exists; no ordinary plant attachment/instant break/cross model/own art.'),
    29: ('DANDELION','plants',['dandelion'],{},'blocked_runtime','Self loot table exists; no ordinary plant attachment/instant break/cross model/own art.'),
    30: ('TALL_GRASS','plants',['short_grass','tall_grass'],None,'blocked_state','Donor name Tall Grass but one-cell crossed plant, not proven Java short_grass or paired tall_grass half. No guessed conversion or loot.'),
    35: ('SUGAR_CANE','plants',['sugar_cane'],None,'blocked_state','Donor column placement lacks a proven Java age mapping; water/support/growth and instant break/own art absent.'),
    36: ('PUMPKIN','plants',['pumpkin'],{},'blocked_runtime','Plain cube facts and self loot exist; actual ordinary item/place/harvest and own directional face art missing.'),
    49: ('COPPER_ORE','ore',['copper_ore'],{},'blocked_runtime','Registry/shape/harvest exist; no ordinary material, own art or plain multi-output/range copper loot adapter at this snapshot.'),
    72: ('GRANITE','rocks',['granite'],{},'host_plain','Ordinary shared dry full cube admitted by 26.4 static shape/harvest/self-one table; original procedural Placeholder, not an own texture file. Lower geology integration separately scoped.'),
    74: ('DIORITE','rocks',['diorite'],{},'host_plain','Ordinary shared dry full cube admitted by 26.4 static shape/harvest/self-one table; original procedural Placeholder, not an own texture file. Lower geology integration separately scoped.'),
    76: ('ANDESITE','rocks',['andesite'],{},'host_plain','Ordinary shared dry full cube admitted by 26.4 static shape/harvest/self-one table; original procedural Placeholder, not an own texture file. Lower geology integration separately scoped.'),
    94: ('GLOW_LICHEN','attachment',['glow_lichen'],None,'blocked_state','Donor cross-decoration state zero lacks proven six Java face flags and waterlogged; attachment/support/lighting/loot/own art need implementation.'),
}
EMBEDDED = {'minecraft:stone':['stone.png'], 'minecraft:dirt':['dirt.png'], 'minecraft:grass_block':['grass-top.png','grass-side.png','dirt.png'], 'minecraft:oak_log':['bark.png','wood-end.png']}
ASSET_FILES = ('registry-26.4.json','block-shapes-26.4.json','loot-index-26.4.json','loot-programs-26.4.json','harvest-26.4.json','ordinary-shared-26.4.json','catalog-v1.json','creative-masonry-26.4.json')

def sha(data): return hashlib.sha256(data).hexdigest()
def require(ok, msg):
    if not ok: raise ValueError(msg)

def read_samples(paths, expected):
    """Verify exact original chunk bytes, not just equivalent histograms."""
    expected_chunks = {name:(seed,digest) for seed, row in expected['seeds'].items() for name,digest in row['hashes'].items()}
    require(len(paths)==len(expected_chunks)==6, 'expected exactly six original chunk samples')
    rows={}; seeds=collections.defaultdict(collections.Counter)
    for path in paths:
        name=path.name
        require(name in expected_chunks and name not in rows, f'unexpected/duplicate chunk {name}')
        seed, digest=expected_chunks[name]
        with path.open('rb') as f: raw=f.read(98305)
        require(len(raw)==98304 and sha(raw)==digest, f'original chunk size/digest differs: {name}')
        counts=collections.Counter((int.from_bytes(raw[i:i+2],'little'), raw[i+2]) for i in range(0,len(raw),3))
        require(all(state==0 and block in POLICY for block,state in counts), f'unknown donor block/state: {name}')
        serial={f'{block}:{state}':n for (block,state),n in sorted(counts.items())}
        rows[name]={'seed':seed,'sha256':digest,'counts':serial,'cells':32768}
        seeds[seed].update(serial)
    require(set(rows)==set(expected_chunks), 'missing original chunk')
    require(all(dict(seeds[s])==d['counts'] for s,d in expected['seeds'].items()),'seed aggregate differs')
    return rows

def donor_names(data):
    require(sha(data)==BLOCK_SHA,'wrong pinned donor block.rs')
    names={int(n):name for name,n in re.findall(rb'^pub const ([A-Z][A-Z_0-9]*): BlockId = ([0-9]+);',data,re.M)}
    require(all(names.get(i,b'').decode()==row[0] for i,row in POLICY.items()),'donor IDs no longer match their source names')
    return {i:names[i].decode() for i in POLICY}

def props_at(block,state):
    offset=state-block[1]; out={}
    for prop,values in reversed(block[3]):
        offset,ordinal=divmod(offset,len(values)); out[prop]=values[ordinal]
    require(offset==0,'state outside block range')
    return dict(sorted(out.items()))

def state_at(block,props):
    require(set(props)=={p for p,v in block[3]},'partial/unknown Java state properties')
    offset=0
    for p,values in block[3]:
        require(props[p] in values,'unknown Java property value')
        offset=offset*len(values)+values.index(props[p])
    return block[1]+offset

def build_matrix(chunks, names, assets=ASSETS):
    require(set(names)==set(POLICY) and all(names[i]==p[0] for i,p in POLICY.items()),'source names mismatch')
    raw={n:(assets/n).read_bytes() for n in ASSET_FILES}; d={n:json.loads(v) for n,v in raw.items()}
    reg=d['registry-26.4.json']; shapes=d['block-shapes-26.4.json']; loot=d['loot-index-26.4.json']; harvest=d['harvest-26.4.json']
    require(reg['version']==['26.4',778,5136,'104.0','129.0'] and reg['states']==37840 and len(reg['blocks'])==1311 and len(reg['items'])==1686,'registry version/size changed')
    require(all(d[n]['version']=='26.4' for n in ('block-shapes-26.4.json','loot-index-26.4.json','loot-programs-26.4.json','harvest-26.4.json','ordinary-shared-26.4.json')),'mixed fact version')
    block_index={r[0]:(i,r) for i,r in enumerate(reg['blocks'])}; item_index={r[0]:(i,r) for i,r in enumerate(reg['items'])}
    programs={r[0]:r[1] for r in d['loot-programs-26.4.json']['rows']}
    shared={r['java']:r for r in d['ordinary-shared-26.4.json']['rows']}; masonry={r['java']:r for r in d['creative-masonry-26.4.json']['rows']}
    catalog={r['java_key']:r for r in d['catalog-v1.json']['blocks'] if r.get('java_key')}
    run_ends=[r[0] for r in shapes['end_runs']]
    require(run_ends[-1]==reg['states'],'incomplete shape states')
    def shape(state):
        pattern=shapes['patterns'][shapes['end_runs'][bisect.bisect_right(run_ends,state)][1]]
        flag=pattern[5]
        return {'outline':shapes['boxes'][pattern[0]],'collision':shapes['boxes'][pattern[1]],'outline_evidence':'needs_world_context' if flag&4 or not flag&1 else 'two_static_tables','collision_evidence':'needs_world_context' if flag&8 or not flag&2 else 'two_static_tables'}
    def candidate(key, props):
        key='minecraft:'+key; require(key in block_index,'missing 26.4 block key')
        bi,b=block_index[key]; i=item_index.get(key)
        sid=state_at(b,props) if props is not None else None
        sl=loot['tables'].get('minecraft:blocks/'+key.split(':')[1]); ir=programs.get(key)
        require(not ir or sl and ir==sl['sha256'],'loot program/reference SHA mismatch')
        surface={'kind':'no_builtin_runtime_visual','files':{}}
        if key in EMBEDDED:
            surface={'kind':'embedded_atomic_own_pixels','files':{f:sha((assets/'tiles'/f).read_bytes()) for f in EMBEDDED[key]}}
        elif key in masonry:
            surface={'kind':'atomic_procedural_placeholder','files':{},'family':masonry[key]['family']}
        elif key=='minecraft:coal_ore': surface={'kind':'legacy_stone_placeholder_or_authorized_local_pack','files':{}}
        elif key=='minecraft:air': surface={'kind':'not_rendered','files':{}}
        return {'java_key':key,'block_id':bi,'item_id':i[0] if i else None,'item_stack':i[1][1] if i else None,
                'state_default':b[2],'default_properties':props_at(b,b[2]),'state_domains':dict(b[3]),'mapped_state':sid,'mapped_properties':props,
                'shape_at_mapped_or_default':shape(sid if sid is not None else b[2]),'harvest':harvest['blocks'].get(key),'harvest_excluded':harvest['excluded_blocks'].get(key),
                'loot_index':{k:sl[k] for k in ('mode','reason','sha256')} if sl else None,'compiled_loot_program_sha256':ir,
                'atomic_legacy':{'id':catalog[key]['id'],'legacy_drop':catalog[key].get('drop'),'visual_keys':catalog[key]['textures']} if key in catalog else None,
                'atomic_shared_admission':shared.get(key),'visual':surface}
    totals=collections.Counter(); by_seed=collections.defaultdict(collections.Counter)
    for name,row in chunks.items():
        require(row['cells']==32768 and sum(row['counts'].values())==32768,'invalid chunk accounting')
        totals.update(row['counts']); by_seed[row['seed']].update(row['counts'])
    require(len(chunks)==6 and set(by_seed)=={'42','43'} and all(sum(v.values())==98304 for v in by_seed.values()),'incomplete probe matrix')
    require(set(totals)=={f'{i}:0' for i in POLICY} and sum(totals.values())==196608,'non-exhaustive observed IDs')
    rows=[]; statuses=collections.Counter(); groups=collections.Counter()
    for i,(name,group,keys,props,status,reason) in sorted(POLICY.items()):
        donor=f'{i}:0'; candidates=[candidate(k,props) for k in keys]
        c=candidates[0]
        if status in ('host_plain','conditional_host'):
            require(len(keys)==1 and c['mapped_state'] is not None and c['compiled_loot_program_sha256'] and c['harvest'],'host mapping lacks required fact')
            require(c['atomic_legacy'] or c['atomic_shared_admission'],'host mapping has no actual ordinary representation')
            require(c['visual']['kind'] in ('embedded_atomic_own_pixels','atomic_procedural_placeholder'),'host mapping has no local rendering path')
            if c['atomic_shared_admission']:
                require(c['mapped_state']==c['atomic_shared_admission']['state'],'ordinary shared state mismatch')
        statuses[status]+=totals[donor]; groups[group]+=totals[donor]
        rows.append({'donor_id':i,'donor_state':0,'donor_name':name,'family':group,'cells':totals[donor], 'seed_cells':{s:by_seed[s][donor] for s in sorted(by_seed)},
                     'chunk_cells':{name:r['counts'].get(donor,0) for name,r in sorted(chunks.items())},'host_status':status,'explanation':reason,'candidates':candidates})
    return {'version':'26.4','donor_pin':PIN,'host_policy_snapshot':BASE,'block_source_sha256':BLOCK_SHA,'game_admission':False,'cells':sum(totals.values()),'unique_donor_id_states':len(rows),
            'status_cells':dict(statuses),'family_cells':dict(groups),'asset_sha256':{k:sha(v) for k,v in raw.items()},'chunks':chunks,'rows':rows}

def main():
    from run import git, FILES
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source',required=True,type=Path,help='local pinned MIT donor Git objects')
    parser.add_argument('--samples',required=True,nargs=6,type=Path,help='six original disposable probe files')
    args=parser.parse_args()
    require(git(args.source,'rev-parse','HEAD').decode().strip()==PIN,'wrong source revision')
    for path, digest in FILES.items(): require(sha(git(args.source,'cat-file','blob',PIN+':'+path))==digest,'wrong donor source: '+path)
    expected=json.loads((ROOT/'expected.json').read_text()); chunks=read_samples(args.samples,expected)
    matrix=build_matrix(chunks,donor_names(git(args.source,'cat-file','blob',PIN+':src/world/block.rs')))
    require(matrix==json.loads((ROOT/'admission-matrix.json').read_text()),'admission matrix or host facts differ; review changes')
    print(json.dumps(matrix,sort_keys=True,indent=2))
if __name__=='__main__': main()
