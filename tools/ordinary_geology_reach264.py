"""Finite Atomic seed 42, data reachability only. Requires packaged --atomic-verify JSON.

Input is the real writer/reader/controller replay, not an arbitrary list of
items. An accepted source or a recipe closure does not certify every route,
quantity, station or Java crossplay. This never writes to a game directory.
"""
import argparse,json
from pathlib import Path
import audit_ordinary_shared_reachability264 as prior
ROOT=Path(__file__).resolve().parents[1]
P='minecraft:'
CLASSES=[P+k for k in ('stone','granite','diorite','andesite','tuff','coal_ore','iron_ore','gold_ore','diamond_ore','emerald_ore','deepslate_coal_ore','deepslate_iron_ore','deepslate_gold_ore','deepslate_diamond_ore','deepslate_emerald_ore','copper_ore','deepslate_copper_ore','lapis_ore','deepslate_lapis_ore')]
EXPECTED=[
    (-32,32,'944b7cc126976cf777ea2bca92be657bf7dc3499994e09cbccd9cf64c8a57983',(30889,828,667,380,0,4)),
    (-64,32,'9f4d311d2ab52f02106c36513a927a25720f6c1d469e696c13d6690cb4bbf4c9',(31179,137,516,831,0,0,30,4,0,0,0,0,0,0,0,71)),
    (-96,16,'5b1e1cc99af1ea9ec9ce4242492c948b8aaf1655625553e53544e95a0a974e5f',(7547,0,0,417,197,0,31)),
]
# Ordinary default state, neutral tool-qualified item flow. Every pair below
# is validated against actual source program fingerprints in the same binary.
DROPS={'stone':'cobblestone','granite':'granite','diorite':'diorite','andesite':'andesite','tuff':'tuff','coal_ore':'coal','iron_ore':'raw_iron','gold_ore':'raw_gold','copper_ore':'raw_copper'}
def report(replay,assets=ROOT/'atomic-client/assets'):
    world=replay['fresh_ordinary_geology']
    need=prior.require
    need(world['seed']==42 and world['classes']==CLASSES and world['no_initial_inventory'] is True and world['first_oak_logs_after_two_reopens']==[1,1],'not a witnessed fresh Atomic seed42 world')
    layers=world['final_layers']
    need(len(layers)==len(EXPECTED) and world['fresh_total_cells']==74762,'wrong sample extent')
    observed=set()
    for row,(bottom,width,digest,counts) in zip(layers,EXPECTED):
        count=(*counts,*([0]*(len(CLASSES)-len(counts))))
        need((row['bottom'],row['width'],row['sha256'])==(bottom,width,digest),'source layer or digest mismatch')
        need(tuple(row['counts_by_class'])==count and row['cells']==sum(count)==width*width*32,'class identities/counts differ from original donor grid')
        observed.update(k for k,n in zip(CLASSES,count) if n)
    need(observed=={P+k for k in DROPS},'unsupported present geological class')
    surface={P+'oak_log',P+'dirt'} # authored starter; grounded grass->dirt. Not new donor-generated trees.
    sources=surface|{P+DROPS[k.removeprefix(P)] for k in observed}
    data=prior.load(assets);registry=data['registry-26.4.json'];items=[x[0] for x in registry['items']]
    tags={k:{items[i] for i in v} for k,v in registry['item_tags'].items()};rules=data['recipe-rules-26.4.json']['recipes']
    old=prior.report(assets);shared=set(old['reachable_existing_shared']+old['unreachable_existing_shared'])
    reached,witness=prior.closure(rules,tags,sources);old_set=set(old['reachable_existing_shared'])
    return {'scope':'optimistic ingredients/stations only; NOT proof of all the resulting survival items or Java seed parity',
            'sources':sorted(sources),'prior_seed_closure':old['closure_count'],'closure':len(reached),
            'prior_shared_of_99':len(old_set),'shared_of_99':len(reached&shared),'additional_shared':sorted((reached&shared)-old_set),
            'witness_for_shared':{k:('physical seed class; obtaining not inferred from this report' if k in sources else witness[k]) for k in sorted(reached&shared)}}
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('packaged_replay',type=Path);args=a.parse_args()
    facts=report(json.loads(args.packaged_replay.read_text(encoding='utf-8-sig')))
    if (len(facts['sources']),facts['prior_seed_closure'],facts['closure'],facts['prior_shared_of_99'],facts['shared_of_99'])!=(11,93,174,3,12):
        raise SystemExit('Changed reachability coverage; review facts rather than counting unknowns')
    print(json.dumps(facts,indent=2))
