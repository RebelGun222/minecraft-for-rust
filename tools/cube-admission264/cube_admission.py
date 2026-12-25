#!/usr/bin/env python3
"""Read-only admission report for a *future* Atomic 26.4 Creative cube batch.

This is not a game asset. Regenerates registry, five-channel shapes and four
loot groups with pinned existing extractors, before applying a narrow family
whitelist. Requires only Python stdlib and Git; never modifies the checkout.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import sys
import subprocess
import zipfile

sys.dont_write_bytecode=True

HERE=Path(__file__).resolve().parent
SOURCES={
    'atomic-minestom-data.jar':'e51451806c20f8030fa9c2b54d94c748fe0fee0dda9f4111df52ca69882ebaeb',
    'go-items.go':'5096999023c9363c4e425b7e881be11b0d4494a2cc25742556f9f51dc5a31367',
    'go-remainders.go':'fd0c00b3cd1a7a089e5ff0cc59b69a0295307aeed247654ffd7437260925cb2e',
    'go-shapes.go':'b833c2a9d68c29096a5aaeca77c63e0b1a878e6844a4424194db068acfc15e03',
    'go-hardness.go':'603e019b63e06a7bc0d6a2097a914609c451764ae568f8345e630625f6ce9c5d',
}
# The reviewed 65-row baseline and extractor implementations, not a mutable
# branch name. A changed input is a reason to re-review, not guess.
CHECKOUT_HASHES={
    'tools/atomic264_registry.py':'9b023186850dc81d1c7cf0140aaf04d386ecd038db32b46667941cc8a0e4575c',
    'tools/atomic264_shapes.py':'1ec3062a892f51ad15f33f6168067deee69c5812f26d1860ae5d206301b18e88',
    'tools/atomic264_loot.py':'068e44f86e9340bd7e481a9ba091264a756e1d74b272ef0e890ae08351e2f5ca',
    'atomic-client/assets/registry-26.4.json':'f98ccfa256aeed700da6585dd883d98a990502c2c81621df02b53354052c42c5',
    'atomic-client/assets/block-shapes-26.4.json':'5bc16049502231ccd506f635f52114c37335dc8ece1aede0e059f7280775a972',
    'atomic-client/assets/loot-index-26.4.json':'4a1fcf56b401069d5a9cc3c059da877c1d995ae59f4296a9040cdeeae0aaf85d',
    'atomic-client/assets/shared-cubes-26.3.json':'908797a8f1de68a9b594dcedc13ac2c0294fc7f7ee6b35badb5f8c522516d363',
    'atomic-client/assets/catalog-v1.json':'e032017c3456a11e367db89c3abb75136d6ffb7b9f24ae4091801f8cafbf3218',
    'atomic-client/src/shared_cubes.rs':'1761653036ea91a9c1bd07639b954135cca7174790217224d10c57e6424c98ed',
}
BASELINE_TREE='04b2d1bd8b7aaf414e1d4019b69634cc3a6926a3'
BASELINE_REMOTE_COMMIT='5d047bf286114ff2c57989d71928a33aae059151'
BASELINE_CODE='atomic-client/src/shared_cubes.rs'
MCMETA='7161196877ca83314bf2ebf209f4def73fe0456f'
GO_REV='3705082273ae2c6c46db30e988ea5bdc12ff88f4'
VERSION=['26.4',778,5136,'104.0','129.0']
FAMILIES={
    'granitoids':'granite polished_granite diorite polished_diorite andesite polished_andesite',
    'blackstone':'polished_blackstone polished_blackstone_bricks cracked_polished_blackstone_bricks',
    'tuff':'tuff polished_tuff tuff_bricks',
    'deepslate':'cobbled_deepslate polished_deepslate deepslate_bricks deepslate_tiles cracked_deepslate_bricks cracked_deepslate_tiles',
    'sulfur':'sulfur polished_sulfur sulfur_bricks',
    'cinnabar':'cinnabar polished_cinnabar cinnabar_bricks',
    'calcite':'calcite polished_calcite polished_calcite_bricks',
    'brick':'bricks mud_bricks',
    'nether_bricks':'nether_bricks red_nether_bricks cracked_nether_bricks',
    'end_stone':'end_stone end_stone_bricks',
}
CANDIDATES={'minecraft:'+k:f for f,keys in FAMILIES.items() for k in keys.split()}
SPECIAL_FLAGS=('gravity','fluid','liquid','blockEntity','maxHorizontalOffset','maxVerticalOffset','replaceable','signalSource')
SEMANTIC_TAGS=('beacon_base_blocks','convertible_to_mud','infiniburn_nether','infiniburn_overworld','infiniburn_end','soul_fire_base_blocks','soul_speed_blocks')
EXPECTED_SCREEN={'stateful':899,'shape_channel_evidence':143,'offset':0,'opacity_light':5,'special_flags':20,'physical':4,'item':0,'loot':35,'passed':126}
PATTERN=[1,1,0,1,1,3]
FULL=[[0.,0.,0.,1.,1.,1.]]
EMPTY=[]

def require(test,msg):
    if not test:raise ValueError(msg)

def check_sha(path, expected):
    got=hashlib.sha256(path.read_bytes()).hexdigest()
    require(got==expected,f'source hash mismatch: {path.name}: {got} != {expected}')
    return got

def canonical(x):
    return json.loads(json.dumps(x,allow_nan=False))

def read_json(path):
    def unique(pairs):
        out={}
        for k,v in pairs:
            require(k not in out,'duplicate key '+k);out[k]=v
        return out
    return json.loads(path.read_bytes(),object_pairs_hook=unique)

def verify_baseline(baseline):
    baseline=baseline.resolve()
    def git(*args):
        return subprocess.check_output(['git','-C',str(baseline),*args])
    bare=git('rev-parse','--is-bare-repository').decode().strip()=='true'
    root=git('rev-parse','--absolute-git-dir' if bare else '--show-toplevel').decode().strip()
    require(Path(root).resolve()==baseline,'baseline must be a Git repository root')
    require(git('cat-file','-t',BASELINE_TREE).decode().strip()=='tree',
            'wrong or missing historical 65-cube baseline tree')
    # Read exact historical blobs, not the live worktree, so an active 99
    # checkout cannot silently change the audited baseline.
    blobs={}
    for rel in (BASELINE_CODE,'atomic-client/assets/shared-cubes-26.3.json',
                'atomic-client/assets/catalog-v1.json'):
        expected=CHECKOUT_HASHES[rel]
        raw=git('show',f'{BASELINE_TREE}:{rel}')
        require(hashlib.sha256(raw).hexdigest()==expected,'historical source blob differs: '+rel)
        blobs[rel]=raw
    return blobs

def checked_api(checkout,sources,reference,baseline):
    historical=verify_baseline(baseline)
    for rel,h in CHECKOUT_HASHES.items():
        if rel!=BASELINE_CODE:check_sha(checkout/rel,h)
    for rel,h in SOURCES.items():check_sha(sources/rel,h)
    # Pin before importing extractor modules. Disable auto pycache writes.
    sys.path.insert(0,str(checkout/'tools'))
    import atomic264_registry as registry
    import atomic264_shapes as shapes
    import atomic264_loot as loot
    for mod in (registry,shapes,loot):
        require(Path(mod.__file__).resolve().parent==(checkout/'tools').resolve(),'wrong extractor module location')
    require(list(registry.VERSION)==VERSION and loot.COMMIT==MCMETA,'wrong extractor source version')
    assets=checkout/'atomic-client/assets'
    jar=sources/'atomic-minestom-data.jar'
    r=canonical(registry.build(jar,sources/'go-items.go',sources/'go-remainders.go'))
    s=canonical(shapes.build(jar,sources/'go-shapes.go',sources/'go-hardness.go'))
    l=canonical(loot.build(jar,reference))
    for name,val in [('registry-26.4.json',r),('block-shapes-26.4.json',s),('loot-index-26.4.json',l)]:
        require(val==read_json(assets/name),'regenerated extractor output differs: '+name)
    require(r['version']==VERSION and s['version']==l['version']=='26.4','wrong regenerated version')
    return r,s,l,historical

def screen(k,row,blocks,items,patterns,props,loot):
    x=blocks[k]; _,base,state,domains=row
    item=items.get(k); shape=patterns[state]
    if domains or len(x['states'])!=1 or base!=state:return 'stateful'
    if shape!=PATTERN:return 'shape_channel_evidence'
    if props[x['id']][5]:return 'offset'
    if not (x['solid'] is True and x['occludes'] is True and x['lightBlock']==15 and not x.get('lightEmission')):return 'opacity_light'
    if any(x.get(flag) for flag in SPECIAL_FLAGS):return 'special_flags'
    if x['friction']!=.6 or x['hardness']<=0:return 'physical'
    if x.get('correspondingItem')!=k or item is None or item[1:]!=[64,0,None]:return 'item'
    t=loot['tables'].get('minecraft:blocks/'+k.removeprefix('minecraft:'))
    if t is None or t['mode']!='self_one':return 'loot'
    return 'passed'

def transformer_sources(data,registry):
    """Conservative set of every declared matching block/tag predicate.
    Even adjacent-position predicates count as exclusions. No execution."""
    keys=set()
    tags=set()
    def walk(v):
        if isinstance(v,dict):
            if v.get('type')=='minecraft:matching_blocks':
                raw=v['blocks']; vals=[raw] if isinstance(raw,str) else raw
                require(isinstance(vals,list) and all(isinstance(x,str) for x in vals),'unknown transformer matching block form')
                for k in vals:
                    if k.startswith('#'):tags.add(k[1:])
                    else:keys.add(k)
            if v.get('type')=='minecraft:matching_block_tag':
                require(isinstance(v['tag'],str),'unknown transformer tag form')
                tags.add(v['tag'])
            for item in v.values():walk(item)
        elif isinstance(v,list):
            for item in v:walk(item)
    walk(data)
    for tag in tags:
        require(tag in registry['block_tags'],'unknown transformer source tag: '+tag)
        keys.update(registry['blocks'][i][0] for i in registry['block_tags'][tag])
    require(keys<={x[0] for x in registry['blocks']},'unknown transformer block')
    return keys

def report(checkout,sources,reference,baseline=None):
    checkout=checkout.resolve(); sources=sources.resolve(); reference=reference.resolve()
    baseline=(baseline or checkout).resolve()
    r,s,l,historical=checked_api(checkout,sources,reference,baseline)
    with zipfile.ZipFile(sources/'atomic-minestom-data.jar') as jar:
        def data(name):
            key='net/minestom/data/'+name+'.json'
            require(jar.namelist().count(key)==1,'missing or duplicate fact table: '+name)
            return json.loads(jar.read(key))
        b=data('block'); raw_items=data('item'); transforms=data('block_transformer')
    items={x[0]:x for x in r['items']}
    item_ids={x[0]:i for i,x in enumerate(r['items'])}
    require(len(b)==len(r['blocks'])==1311 and r['states']==37840 and len(items)==1686,'registry counts changed')
    require(set(b)=={x[0] for x in r['blocks']} and set(raw_items)==set(items),'registry keys changed')
    require(all(b[k]['id']==i and b[k]['defaultStateId']==state for i,(k,_,state,_) in enumerate(r['blocks'])),'block identity divergence')
    require(all(raw_items[k]['id']==i for k,i in item_ids.items()),'item identity divergence')
    require(s['boxes'][0]==EMPTY and s['boxes'][1]==FULL and s['disagreements']==[110,0]
            and not s['hardness_or_tool_disagreements'],'shape evidence changed')
    for group,n in [('blocks',1226),('entities',110),('chests',58),('gameplay',26)]:
        g=l['groups'][group]
        require([g[k] for k in ('mcmeta','minestom','common','exact')]==[n]*4 and g['first_divergence'] is None,'loot comparison changed')
    patterns=[]
    for end,idx in s['end_runs']:
        require(end>len(patterns) and idx<len(s['patterns']),'invalid shape run')
        patterns.extend([s['patterns'][idx]]*(end-len(patterns)))
    require(len(patterns)==r['states'],'missing states')
    legacy={x['java_key'] for x in json.loads(historical['atomic-client/assets/catalog-v1.json'])['blocks']}
    shared={x['java_key'] for x in json.loads(historical['atomic-client/assets/shared-cubes-26.3.json'])['blocks']}
    require(len(legacy)==14 and len(shared)==33 and not shared&legacy,'baseline identity change')
    for tag,expected in [('minecraft:planks',13),('minecraft:stone_bricks',4),('minecraft:wool',16)]:
        bkeys={r['blocks'][i][0] for i in r['block_tags'][tag]}
        ikeys={r['items'][i][0] for i in r['item_tags'][tag]}
        require(bkeys==ikeys and len(bkeys)==expected,'baseline tag changed: '+tag)
        shared.update(bkeys-legacy)
    require(len(shared)==65 and len(shared|legacy)==79,'baseline shared cube count changed')
    existing=legacy|shared
    transform_keys=transformer_sources(transforms,r)
    require(len(transform_keys)==155,'transform predicate coverage changed')
    sem=set()
    for tag in SEMANTIC_TAGS:
        t='minecraft:'+tag
        require(t in r['block_tags'],'missing gameplay caution tag: '+t)
        sem.update(r['blocks'][i][0] for i in r['block_tags'][t])
    ids={row[0]:i for i,row in enumerate(r['blocks'])}
    counts=Counter({k:0 for k in EXPECTED_SCREEN})
    candidate_rows=[]
    all_rows=[]
    for i,row in enumerate(r['blocks']):
        k,base,state,domains=row; x=b[k]
        local=k.removeprefix('minecraft:')
        loot=l['tables'].get('minecraft:blocks/'+local)
        rec={'key':k,'block_id':i,'default_state_id':state,'state_count':len(x['states']),
             'item_id':item_ids.get(k),'self_item':x.get('correspondingItem')==k,
             'loot_mode':loot['mode'] if loot else None,'shape_pattern':patterns[state],
             'observed_flags':{flag:x.get(flag) for flag in SPECIAL_FLAGS},
             'solid':x['solid'],'occludes':x['occludes'],'light_block':x['lightBlock'],
             'light_emission_reported':x.get('lightEmission'),'hardness':x['hardness'],
             'transform_predicate_source_or_neighbor':k in transform_keys,
             'selected_gameplay_caution_tag':k in sem}
        if k in existing:
            rec['decision']='already_present_legacy' if k in legacy else 'already_present_shared'
        else:
            reason=screen(k,row,b,items,patterns,s['blocks'],l); counts[reason]+=1
            if reason!='passed':
                rec['decision']='excluded_'+reason
            elif k not in CANDIDATES:
                rec['decision']='mechanical_only_unreviewed_family'
                if k in transform_keys:rec['extra_caution']='observed_transform_predicate'
                elif k in sem:rec['extra_caution']='observed_gameplay_caution_tag'
                else:rec['extra_caution']='no_approved_face_or_special_behavior_review'
            else:
                require(k not in transform_keys and k not in sem,'reviewed family has special predicate/tag: '+k)
                require(i in r['block_tags']['minecraft:mineable/pickaxe'],'candidate lacks pickaxe family: '+k)
                require(i not in r['block_tags']['minecraft:incorrect_for_wooden_tool'],'candidate requires higher tier: '+k)
                for tag in ('stone','iron','diamond'):
                    require(i not in r['block_tags']['minecraft:needs_'+tag+'_tool'],'candidate tier changed: '+k)
                require(s['blocks'][i]==[x['hardness'],x['explosionResistance'],x['friction'],x['requiresTool'],k,False]
                    and x['requiresTool'] is True,'candidate physical evidence mismatch: '+k)
                rec.update(decision='candidate_mechanical_only',family=CANDIDATES[k],item_stack=items[k][1],
                           item_max_damage=items[k][2],item_crafting_remainder=items[k][3],
                           blast_resistance=x['explosionResistance'],friction=x['friction'],
                           min_tool='wooden_pickaxe',shape_evidence={'outline':'full_two_static_sources',
                               'collision':'full_two_static_sources','interaction':'empty_one_static_source',
                               'occlusion':'full_one_static_source','camera':'full_one_static_source'},
                           visual_readiness='unverified_face_mapping_own_placeholder_only',
                           licensed_texture_approval=False,live_gameplay_verification=False,
                           identity_save_key='atomic:'+local)
                candidate_rows.append(rec)
        all_rows.append(rec)
    require(dict(counts)==EXPECTED_SCREEN,'mechanical screen changed: '+str(dict(counts)))
    require(len(candidate_rows)==34 and {x['key'] for x in candidate_rows}==set(CANDIDATES),'reviewed whitelist changed')
    return {
        'schema':'atomic-cube-admission-audit-v1','purpose':'future_review_only_not_runtime_asset',
        'version':VERSION,'source_hashes':SOURCES,'checkout_hashes':CHECKOUT_HASHES,
        'go_revision':GO_REV,'mcmeta_revision':MCMETA,
        'baseline':{'shared':65,'legacy_catalog':14,'unique_existing':79,'unreviewed_remaining':1232},
        'screen':dict(counts),'mechanical_candidates':126,'reviewed_family_candidates':34,
        'fully_verified_java_visuals':0,'fully_verified_new_gameplay':0,
        'transform_predicate_keys':len(transform_keys),
        'visual_scope':{'camera_is_not_model':True,'full_cube_is_not_face_texture_mapping':True,
          'missing_face_mapping':'no pinned licensed per-face model or texture proof in scoped sources',
          'placeholder_policy':'use original neutral placeholder only, with visible source label; no exact artwork claim',
          'flags_scope':'null means field omitted by pinned Minestom; not independently proven false',
          'runtime_status':'not integrated; require placement, save, removal, UI tests and visual review'},
        'family_counts':dict(Counter(x['family'] for x in candidate_rows)),
        'candidates':candidate_rows,'all_blocks':all_rows,
    }

def encode(data):
    return (json.dumps(data,sort_keys=True,indent=2,allow_nan=False)+'\n').encode()


def compact(data):
    """Small reviewed projection, not an engine asset or visual approval."""
    return {
        'schema':'atomic-cube-admission-34-review-v1',
        'purpose':'dev_only_reference_not_runtime_asset',
        'version':data['version'],
        'baseline_tree':BASELINE_TREE,
        'baseline_published_commit':BASELINE_REMOTE_COMMIT,
        'baseline_code_sha256':CHECKOUT_HASHES[BASELINE_CODE],
        'full_report_sha256':hashlib.sha256(encode(data)).hexdigest(),
        'source_hashes':data['source_hashes'],'checkout_hashes':data['checkout_hashes'],
        'go_revision':data['go_revision'],'mcmeta_revision':data['mcmeta_revision'],
        'baseline':data['baseline'],'screen':data['screen'],'family_counts':data['family_counts'],
        'mechanical_candidates':data['mechanical_candidates'],
        'reviewed_family_candidates':data['reviewed_family_candidates'],
        'fully_verified_java_visuals':data['fully_verified_java_visuals'],
        'fully_verified_new_gameplay':data['fully_verified_new_gameplay'],
        'common_candidate_facts':{
            'state_count':1,'item_stack':64,'item_max_damage':0,'item_crafting_remainder':None,
            'loot_mode':'self_one','min_tool':'wooden_pickaxe',
            'shape_evidence':data['candidates'][0]['shape_evidence'],
            'visual_readiness':'unverified_face_mapping_own_placeholder_only',
            'flags_scope':data['visual_scope']['flags_scope'],
            'runtime_status':data['visual_scope']['runtime_status'],
            'visual_scope':data['visual_scope'],
        },
        'rows':[{k:x[k] for k in ('key','family','block_id','default_state_id','item_id','hardness','blast_resistance','identity_save_key')}
                for x in data['candidates']],
    }

def verify_masonry(data,checkout):
    """Verify the later 99-entry tree's data projection, not its rendering or run loop."""
    doc=read_json(checkout/'atomic-client/assets/creative-masonry-26.4.json')
    require(set(doc)=={'target','schema','go_revision','mcmeta_revision','colors','rows'}
            and doc['target']=='26.4' and doc['schema']=='atomic-static-masonry-v1'
            and doc['go_revision']==GO_REV and doc['mcmeta_revision']==MCMETA,
            'wrong masonry runtime table header')
    expected={x['key']:x for x in data['candidates']}
    require(len(doc['rows'])==len(expected)==34,'masonry row count differs')
    require(set(doc['colors'])==set(data['family_counts']),'masonry families differ')
    require(all(isinstance(v,list) and len(v)==3 and all(type(c) is int and 0<=c<=255 for c in v)
                for v in doc['colors'].values()),'invalid independent swatch palette')
    seen=set();labels=set()
    for row in doc['rows']:
        require(set(row)=={'java','family','ru','block','state','item','hardness','blast'},
                'masonry row has unreviewed fields')
        k=row['java']
        require(k in expected and k not in seen,'unknown or duplicate masonry row: '+k)
        x=expected[k]
        seen.add(k)
        require(isinstance(row['ru'],str) and 0<len(row['ru'])<=48 and row['ru'] not in labels,
                'missing/duplicate local label')
        labels.add(row['ru'])
        require(all(type(row[n]) is int for n in ('item','block','state')) and
                (row['family'],row['block'],row['state'],row['item'],row['hardness'],row['blast'])==
                (x['family'],x['block_id'],x['default_state_id'],x['item_id'],x['hardness'],x['blast_resistance']),
                'masonry row factual projection differs: '+k)
    require(seen==set(expected),'missing reviewed masonry key')
    return len(seen)

def discover_checkout():
    try:
        root=subprocess.check_output(['git','-C',str(HERE),'rev-parse','--show-toplevel'],
                                     stderr=subprocess.DEVNULL).decode().strip()
        return Path(root)
    except (OSError,ValueError,subprocess.CalledProcessError):
        return None

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--checkout',type=Path,default=discover_checkout(),help='Atomic checkout; defaults to Git toplevel when installed in its tools directory')
    parser.add_argument('--baseline-checkout',type=Path,help='Git repository (worktree or bare) containing the pinned historical 65-entry tree (defaults to --checkout; only historical blobs read)')
    parser.add_argument('--sources',type=Path,required=True)
    parser.add_argument('--mcmeta',type=Path,required=True)
    parser.add_argument('--output',type=Path,default=HERE/'cube-admission-report.json')
    parser.add_argument('--compact-output',type=Path,default=HERE/'cube-admission-34.json')
    parser.add_argument('--compact-only',action='store_true',help='only compare/write the compact snapshot, not the 1.2MB full report')
    parser.add_argument('--verify-masonry',action='store_true',help='also verify the 99-tree masonry asset projection')
    parser.add_argument('--check',action='store_true',help='regenerate and compare bytes; do not write')
    a=parser.parse_args()
    require(a.checkout is not None,'pass --checkout when running outside the Git project')
    baseline=a.baseline_checkout or a.checkout
    outs=[a.compact_output]+([] if a.compact_only else [a.output])
    if not a.check:
        for out in outs:
            require(not out.resolve().is_relative_to(a.checkout.resolve()) and
                    not out.resolve().is_relative_to(baseline.resolve()),'generated report must remain outside both checkouts')
    reference=a.mcmeta
    data=report(a.checkout,a.sources,reference,baseline); generated=encode(data)
    if a.verify_masonry:print('99-tree masonry factual projection: '+str(verify_masonry(data,a.checkout))+'/34 exact')
    if not a.compact_only:
        if a.check:require(a.output.read_bytes()==generated,'report differs')
        else:a.output.write_bytes(generated)
    compact_bytes=encode(compact(data))
    if a.check:require(a.compact_output.read_bytes()==compact_bytes,'compact report differs')
    else:a.compact_output.write_bytes(compact_bytes)
    print(json.dumps({k:data[k] for k in ('version','baseline','screen','family_counts','reviewed_family_candidates','fully_verified_java_visuals','fully_verified_new_gameplay')},sort_keys=True,indent=2))
if __name__=='__main__':main()
