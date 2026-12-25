#!/usr/bin/env python3
'''Read-only audit of all registered ore IDs from pinned existing 26.4 tables.'''
import argparse, hashlib, json, pathlib, subprocess
REF='7161196877ca83314bf2ebf209f4def73fe0456f'
def digest(x):return hashlib.sha256(json.dumps(x,sort_keys=True,separators=(',',':'),allow_nan=False).encode()).hexdigest()
def walk(x):
    if isinstance(x,dict):
        yield x
        for y in x.values():yield from walk(y)
    elif isinstance(x,list):
        for y in x:yield from walk(y)
def main():
    p=argparse.ArgumentParser();p.add_argument('--checkout',type=pathlib.Path,required=True);p.add_argument('--reference',type=pathlib.Path,required=True);a=p.parse_args()
    root=a.checkout/'atomic-client/assets'; data=lambda n:json.loads((root/n).read_text()); r=data('registry-26.4.json'); h=data('harvest-26.4.json'); s=data('block-shapes-26.4.json'); idx=data('loot-index-26.4.json'); prog={x[0]:x[1] for x in data('loot-programs-26.4.json')['rows']}
    assert r['version'][0]=='26.4' and h['version']==s['version']==idx['version']=='26.4' and idx['reference']==REF
    counts=[0,0,0];print('java\tblock_id\tstate_range\titem_id\thardness\tblast\tpick_tiers\tsha256\tcompiled_plain\tclassification')
    items={x[0]:i for i,x in enumerate(r['items'])}
    for i,(k,lo,hi,props) in enumerate(r['blocks']):
        if not (k.endswith('_ore') or k=='minecraft:ancient_debris'):continue
        counts[0]+=1
        leaf=k.removeprefix('minecraft:'); raw=json.loads(subprocess.check_output(['git','-C',str(a.reference),'show',f'{REF}:data/minecraft/loot_table/blocks/{leaf}.json'])); sha=digest(raw); t=idx['tables'][f'minecraft:blocks/{leaf}']; assert sha==t['sha256']
        have=k in prog; counts[1]+=have
        if have:assert prog[k]==sha
        uniform=[x['count'] for x in walk(raw) if x.get('type')=='minecraft:set_count' and isinstance(x.get('count'),dict) and x['count'].get('type')=='minecraft:uniform']
        if have and not (leaf.startswith('nether_') or leaf=='ancient_debris'):
            counts[2]+=1; classification='deterministic ordinary candidate'
        elif uniform:
            classification='unsupported random count '+','.join(f"{u['min']}..{u['max']}" for u in uniform)
            if lo!=hi:classification+='; stateful interaction'
        else: classification='outside overworld visual/dimension admission'
        hardness,requires=h['blocks'][k]; assert requires and s['blocks'][i][0]==hardness
        tiers=[]
        for tier in ['wooden','stone','copper','iron','golden','diamond','netherite']:
            rule=h['tools'][f'minecraft:{tier}_pickaxe']; assert i in r['block_tags'][rule['mineable']]
            if i not in r['block_tags'][rule['incorrect']]:tiers.append(tier)
        print('\t'.join(map(str,[k,i,f'{lo}..{hi}',items[k],hardness,s['blocks'][i][1],','.join(tiers),sha,int(have),classification])))
    assert counts==[19,12,10],counts
if __name__=='__main__':main()
