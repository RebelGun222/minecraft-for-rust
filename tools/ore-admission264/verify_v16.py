#!/usr/bin/env python3
"""Audit-only exact transition from immutable V1 ore-family.tsv to candidate v16.
No protected assets or modifications to the game. With --binary, invoke the
real packaged entry point (uses a disposable profile) and compare the result.
"""
import argparse
import csv
import hashlib
import io
import json
import math
from pathlib import Path
import re
import subprocess

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
BASE='1cf13436'
OLD_SHA='ae0f220141eee2bf5e55b020c64e4d1ae589f7861abb719d7fa481da80fc02ae'
# Canonical source class IDs copied from the independently executed, pinned U6
# reference mapping (u6_reference.CODES + u6_stochastic_reference.CODES).
CLASSES='stone granite diorite andesite tuff coal_ore iron_ore gold_ore diamond_ore emerald_ore deepslate_coal_ore deepslate_iron_ore deepslate_gold_ore deepslate_diamond_ore deepslate_emerald_ore copper_ore deepslate_copper_ore lapis_ore deepslate_lapis_ore'.split()
DONOR_IDS=[1,72,74,76,70,9,10,20,21,50,51,52,54,58,56,49,53,23,57]
EARNED={
    'coal_ore':('fresh_generated_coal_fuels_real_iron_smelting_with_two_reopens','one natural coal → 3 iron ingots'),
    'iron_ore':('fresh_middle_iron_with_earned_iron_pick_uses_same_staircase_and_returns','deep natural iron → raw iron; return + two reopens'),
    'gold_ore':('fresh_middle_gold_with_earned_iron_pick_uses_actual_staircase_and_returns','deep natural gold → raw gold; return + two reopens'),
    'copper_ore':('fresh_v16_earned_copper_route_two_natural_blocks_smelt_and_reopen','2 natural copper blocks → 4 raw → 4 ingots; return + two reopens'),
}
V1_TEST='ordinary_all_ten_ores_tool_commit_drop_pickup_and_save'
V2_TEST='prepared_four_ore_controller_replays_true_counts_rng_capacity_reopen_and_wrong_tools'
SOURCE_TEST='all_sixteen_faces_match_original_donor_pixel_for_pixel'
CHECK_TESTS={V1_TEST,V2_TEST,SOURCE_TEST}|{x[0] for x in EARNED.values()}
WITNESS_REGEX={
 'coal_ore':r'^Actual fresh coal route: source \[-5, -2, 11\], \d+ collision sweep frames, stone pick wear \d+/131, one natural coal→3 iron ingots, two byte-identical save reloads$',
 'iron_ore':r'^middle minecraft:iron_ore: natural target \[10, -59, 10\], descended -57, returned y1, \d+ sweep frames \(\d+ total\), \d+ real blocks mined, iron pick wear \d+/250, two identical save reloads$',
 'gold_ore':r'^middle minecraft:gold_ore: natural target \[11, -60, 5\], descended -58, returned y1, \d+ sweep frames \(\d+ total\), \d+ real blocks mined, iron pick wear \d+/250, two identical save reloads$',
 'copper_ore':r'^fresh copper: mined \[2, 2\] raw from \[-7, -43, -5\] and \[-8, -43, -5\], 4 exact ingots with 3 earned planks; second access actual ray cover \[.*\]; pick wear 0->131/250, 131 real removed cells, \d+ collision sweep frames, two exact reopens$',
}



def require(ok,message):
    if not ok: raise ValueError(message)


def sha(raw): return hashlib.sha256(raw).hexdigest()


def asset(name):return json.loads((ROOT/'atomic-client/assets'/f'{name}-26.4.json').read_text())

def data(path):return json.loads(path.read_text())

def source_registry():
    reg=asset('registry'); require(reg['version']==['26.4',778,5136,'104.0','129.0'],'wrong registry version')
    return reg


def normalized_report(report):
    g=report['fresh_ordinary_geology']
    require(report['schema']==1 and report['registry_26_4']==[1686,1311,37840,163,241,318],'wrong runtime registry receipt')
    require(g['seed']==42 and g['world_schema']==[16,13] and g['no_initial_inventory'] is True,'wrong v16 fresh profile')
    require(g['fresh_total_cells']==74762 and g['java_seed_parity']=='not claimed','unexpected world source or parity claim')
    require(g['first_oak_logs_after_two_reopens']==[1,1],'failed initial actual save witness')
    require(g['classes']==['minecraft:'+k for k in CLASSES],'runtime classes drift')
    oracle=data(HERE.parent/'worldgen-probe264/u6_stochastic_expected.json')['seeds']['42']
    require(len(g['final_layers'])==3,'missing runtime layer')
    for layer,(bottom,width,extent) in zip(g['final_layers'],[(-32,32,'64/32'),(-64,32,'32/32'),(-96,16,'0/16')]):
        q=oracle[extent]; want=[q['admitted_counts'].get(f'{j}:0',0) for j in DONOR_IDS]
        require(layer['bottom']==bottom and layer['width']==width and layer['cells']==32*width*width,'extent drift')
        require(layer['sha256']==q['admitted_sha256'] and layer['counts_by_class']==want and sum(want)==layer['cells'],'runtime vs independent donor counts/digest mismatch')
    return {k:g[k] for k in ('seed','world_schema','fresh_total_cells','classes','final_layers','java_seed_parity','no_initial_inventory','first_oak_logs_after_two_reopens')}


def decode_kind(program,v2):
    # Closed ore singleton shape of this exact registry. No fallback guessing.
    if v2:
        require(program['context']=='block' and not program['modifiers'] and len(program['pools'])==1,'unsupported V2 ore pool')
        p=program['pools'][0];require(p['rolls']=={'op':'constant','value':1} and p['test']=={'op':'always'} and not p['modifiers'] and len(p['entries'])==1,'unexpected V2 ore rolls'); kind=p['entries'][0]['kind']
    else:kind=program['entry']['kind']
    if kind['op']=='alternatives':
        children=kind['children'];require(len(children)==2 and children[0]['test']=={'op':'silk_touch'} and children[1]['test']=={'op':'always'},'unexpected branch');kind=children[1]['kind']
    require(kind['op']=='item','not singleton output')
    lo=hi=1; draws=0
    for modifier in kind['modifiers']:
        op=modifier['op']
        if op=='set_count':
            value=modifier['value'];require(v2 and value['op']=='uniform','unexpected count');lo,hi=value['min'],value['max'];draws+=1
        elif op=='fortune_uniform_plain':
            # This exact zero-Fortune formula still consumes one bound-one draw.
            require(v2 and modifier['multiplier']==1,'unexpected bonus');draws+=1
        else: require(op in ('fortune_ore_drops_plain','fortune_ore_plain','explosion_decay'),'unreviewed ore modifier')
    return kind['item'],lo,hi,draws


def compile_rows(receipt):
    oldraw=(HERE/'ore-family.tsv').read_bytes();require(sha(oldraw)==OLD_SHA,'immutable V1 snapshot modified')
    old=list(csv.DictReader(io.StringIO(oldraw.decode()),delimiter='\t'))
    reg=source_registry(); items={v[0]:i for i,v in enumerate(reg['items'])}; harvest=asset('harvest'); shapes=asset('block-shapes'); index=asset('loot-index'); p1={r[0]:(r[1],r[2]) for r in asset('loot-programs')['rows']};p2={r['owner']:r for r in asset('loot-uniform-v2')['rows'] if r['context']=='block'}
    refs=data(HERE.parent/'loot-uniform264/expected.json')['rows']
    # Derive host admission from the production's closed family declaration;
    # corresponding actual prepared controller passes are mandatory in receipt.
    src=(ROOT/'atomic-client/src/natural_ore_cubes264.rs').read_text()
    groups=re.findall(r'build\(&\[(.*?)\]\)',src);require(len(groups)==2,'ordinary host groups drift')
    sets=[{f'minecraft:{p}{n}_ore' for n in re.findall(r'"(\w+)"',g) for p in ('','deepslate_')} for g in groups]
    require(len(sets[0])==10 and len(sets[1])==4 and not sets[0]&sets[1],'unexpected host admission')
    require(set(receipt['passed_tests'])==CHECK_TESTS and receipt['candidate'].startswith(BASE),'missing or stale real controller tests')
    require(set(receipt['route_witnesses'])==set(WITNESS_REGEX) and all(re.fullmatch(WITNESS_REGEX[k],v) for k,v in receipt['route_witnesses'].items()),'missing or changed earned route transcript')
    g=receipt['geology'];require(g['classes']==['minecraft:'+x for x in CLASSES],'invalid receipt class labels')
    # Revalidate normalized receipt against independent donor evidence.
    normalized_report({'schema':1,'registry_26_4':[1686,1311,37840,163,241,318],'fresh_ordinary_geology':g})
    rows=[]
    keys=[r[0] for r in reg['blocks'] if r[0].endswith('_ore') or r[0]=='minecraft:ancient_debris'];require(keys==[r['java'] for r in old] and len(keys)==19,'missing ore registry IDs')
    for prev in old:
        k=prev['java'];leaf=k.split(':')[1];i=int(prev['block_id']);key,lo,default,props=reg['blocks'][i];hi=lo+math.prod(len(values) for _,values in props)-1
        require(k==key and prev['state_range']==f'{lo}..{hi}' and int(prev['item_id'])==items[k],f'identity drift {k}')
        state_labels=';'.join(f'{name}={"/".join(vals)}' for name,vals in props) or 'singleton'
        hardness,tool=harvest['blocks'][k]; require(tool and float(prev['hardness'])==hardness==shapes['blocks'][i][0] and float(prev['blast'])==shapes['blocks'][i][1],'physics drift')
        tiers=[]
        for tier in ['wooden','stone','copper','iron','golden','diamond','netherite']:
            h=harvest['tools'][f'minecraft:{tier}_pickaxe'];require(i in reg['block_tags'][h['mineable']],'pick tag drift')
            if i not in reg['block_tags'][h['incorrect']]:tiers.append(tier)
        require(','.join(tiers)==prev['pick_tiers'],'tier drift')
        table='minecraft:blocks/'+leaf;digest=index['tables'][table]['sha256'];require(prev['sha256']==digest,'source table drift')
        v1=k in p1;v2=k in p2;require(v1==bool(int(prev['compiled_plain'])) and v1!=v2,'unexpected V1/V2 overlap or missing table')
        if v1:
            require(p1[k][0]==digest,'V1 hash drift');output,a,b,draws=decode_kind(p1[k][1],False);ref='V1'
        else:
            require(p2[k]['sha256']==digest and refs[table]['states']==hi-lo+1,'V2 proof drift');output,a,b,draws=decode_kind(p2[k],True);require(refs[table]['max_trace']==draws,'V2 bounded draw proof drift');ref='V2'
        host='V1 ordinary dry' if k in sets[0] else 'V2 ordinary dry' if k in sets[1] else 'NOT HOSTED'
        physical='prepared ordinary verified' if host!='NOT HOSTED' else 'not tested in ordinary world'
        if k in g['classes']:
            j=g['classes'].index(k);counts=[l['counts_by_class'][j] for l in g['final_layers']];total=sum(counts)
            earned=EARNED.get(leaf)
            route=earned[1] if earned else ('spawn present; no earned route witness' if total else 'zero in measured preset extents; no natural route witness')
            if earned: require(total>0,'earned row cannot lack natural spawns')
            reason='ore XP/effects/Java sequence parity pending; '+('earned route verified' if earned else 'no natural route verified')
        else:
            counts=['NA']*3;total='NA';route='not enumerated by admitted generator; no earned route'
            reason='lit interaction and random-tick/light persistence not hosted' if 'redstone' in leaf else 'Nether dimension, visual/collision and ordinary host not admitted'
        rows.append([k,i,f'{lo}..{hi}',default,state_labels,items[k],hardness,prev['blast'],tiers[0],','.join(tiers),digest,ref,output,items[output],f'{a}..{b}',draws,host,physical,*counts,total,route,reason])
    return rows

HEADER='java block_id state_ids default_state state_properties block_item_id hardness blast minimum_pick verified_tiers loot_sha256 plain_table ordinary_output output_item_id count bounded_draws runtime_host prepared_controller upper_32 middle_32 lower_16 measured_total earned_route outstanding'.split()


def tsv(receipt):
    out=io.StringIO();w=csv.writer(out,delimiter='\t',lineterminator='\n');w.writerow(HEADER);w.writerows(compile_rows(receipt));return out.getvalue()


def capture(binary,log):
    report=json.loads(subprocess.check_output([str(binary.resolve()),'--atomic-verify']))
    raw=log.read_bytes(); text=raw.decode(); require(re.search(r'test result: ok\. \d+ passed; 0 failed;',text),'no green full client run')
    passed=[]
    for n in sorted(CHECK_TESTS):
        require(re.search(r'^test .*::'+re.escape(n)+r' \.\.\. ok$',text,re.M),f'missing actual pass {n}');passed.append(n)
    candidate=subprocess.check_output(['git','-C',str(ROOT),'rev-parse','HEAD'],text=True).strip();require(candidate.startswith(BASE),'capture must be from exact candidate source')
    witnesses={}
    for key,pattern in WITNESS_REGEX.items():
        match=re.findall(pattern,text,re.M);require(len(match)==1,f'missing exact earned witness {key}');witnesses[key]=match[0]
    return {'route_witnesses':witnesses,'candidate':candidate,'platform':'Linux release integration-preview; source-controlled headless, not native Windows','binary_sha256':sha(binary.read_bytes()),'client_log_sha256':sha(raw),'passed_tests':passed,'geology':normalized_report(report)}


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path);p.add_argument('--test-log',type=Path);p.add_argument('--capture',action='store_true');a=p.parse_args()
    receipt_path=HERE/'ore-family-v16-receipt.json';table_path=HERE/'ore-family-v16.tsv'
    if a.capture:
        require(a.binary and a.test_log,'capture needs independently run candidate binary and test log');receipt=capture(a.binary,a.test_log);receipt_path.write_text(json.dumps(receipt,sort_keys=True,indent=2)+'\n');table_path.write_text(tsv(receipt));print('captured',receipt['candidate']);return
    receipt=data(receipt_path);require(table_path.read_bytes()==tsv(receipt).encode(),'v16 sidecar drift')
    if a.binary:
        actual=normalized_report(json.loads(subprocess.check_output([str(a.binary.resolve()),'--atomic-verify'])));require(actual==receipt['geology'],'runtime changed since receipt')
    print('19/19 ore identities; V1 12, V2 7; ordinary hosts 10+4; 4 earned routes, three exact layer digests; not Java parity')

if __name__=='__main__':main()
