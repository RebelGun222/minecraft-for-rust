#!/usr/bin/env python3
"""Conservative recipe reachability upper bound of the 99 existing shared tiles.

No game save writes. Reads pinned, already admitted source facts. Existence-only
closure intentionally overestimates finite resources and does not claim that
all outputs can be acquired in a single world, placed, or used. In particular
specialized/conditional thermal IR rows are not imported as recipes.
"""
import argparse
import collections
import hashlib
import json
from pathlib import Path

FILES={
 'registry-26.4.json':'f98ccfa256aeed700da6585dd883d98a990502c2c81621df02b53354052c42c5',
 'recipe-rules-26.4.json':'2a15b66c37ffe1bbc38134f21ac09ba13204ef67c03cfedae447e5602489e623',
 'shared-cubes-26.3.json':'908797a8f1de68a9b594dcedc13ac2c0294fc7f7ee6b35badb5f8c522516d363',
 'creative-masonry-26.4.json':'5b778c2e427b3fd869dadb2260568659339779ee00348013dccea68d086ea5df',
}
PREFIX='minecraft:'
SOURCES={PREFIX+k for k in ('oak_log','cobblestone','raw_iron')}
BLOCKED_GRID={PREFIX+k for k in ('coal','raw_iron','iron_ingot','oak_fence_gate','coal_block','iron_block','raw_iron_block')}
EARLIER_REACHABLE={PREFIX+k for k in ('stone_bricks','chiseled_stone_bricks','cracked_stone_bricks')}

def require(ok,message):
 if not ok: raise ValueError(message)

def load(assets):
 data={}
 for name,digest in FILES.items():
  raw=(assets/name).read_bytes()
  require(hashlib.sha256(raw).hexdigest()==digest,'unreviewed data: '+name)
  data[name]=json.loads(raw)
 return data

def closure(rules,tags,seed):
 reached=set(seed);proof={k:'native mined source' for k in seed}
 while True:
  old=len(reached)
  for name,r in sorted(rules.items()):
   result=r['result']['item'];kind=r['kind']
   if result in reached:continue
   if kind=='processing':
    if r['station']!='smelting' or PREFIX+'furnace' not in reached:continue
    ingredients=[r['ingredient']]
   elif result in BLOCKED_GRID:continue
   elif kind=='shaped':ingredients=[slot for row in r['shape'] for slot in row if slot is not None]
   elif kind=='shapeless':ingredients=r['ingredients']
   else:continue
   if kind!='processing' and r['station']=='workbench' and PREFIX+'crafting_table' not in reached:continue
   # Ignores multiplicity, exact finite inventory, fuel, timing and actual
   # placeability. Every reached key is only a possible ingredient witness.
   def available(key):
    return bool(tags[key[1:]]&reached) if key.startswith('#') else key in reached
   if all(any(available(key) for key in group) for group in ingredients):
    reached.add(result);proof[result]=name
  if len(reached)==old:return reached,proof

def report(assets):
 data=load(assets);registry=data['registry-26.4.json'];rules=data['recipe-rules-26.4.json']['recipes']
 require(registry['version'][:3]==['26.4',778,5136],'wrong registry')
 items=[x[0] for x in registry['items']]
 tags={k:{items[i] for i in v} for k,v in registry['item_tags'].items()}
 families={r['java_key']:r['family'] for r in data['shared-cubes-26.3.json']['blocks']}
 for family in ('planks','stone_bricks','wool'):
  for key in tags[PREFIX+family]:
   if key != PREFIX+'oak_planks':
    require(key not in families,'duplicate shared cube key')
    families[key]=family
 for row in data['creative-masonry-26.4.json']['rows']:
  require(row['java'] not in families,'duplicate masonry key')
  families[row['java']]='masonry:'+row['family']
 require(len(families)==99,'changed Creative scope')
 reached,proof=closure(rules,tags,SOURCES)
 optimistic,_=closure(rules,tags,SOURCES|{PREFIX+'dirt'})
 current=set(families)&reached;extra=current-EARLIER_REACHABLE
 require(current==EARLIER_REACHABLE and set(families)&optimistic==EARLIER_REACHABLE,'reachability changed: review currently obtainable resources')
 require(PREFIX+'smooth_stone' in reached and PREFIX+'smooth_stone' not in families,'smooth stone candidate changed')
 return {'scope':'existence upper bound, not all obtainable/usable in finite world',
  'source_keys':sorted(SOURCES),'closure_count':len(reached),'closure_with_counterfactual_dirt':len(optimistic),
  'existing_shared_count':len(families),'family_counts':dict(collections.Counter(families.values())),
  'reachable_existing_shared':sorted(current),'additional_existing_shared':sorted(extra),
  'unreachable_existing_shared':sorted(set(families)-reached),'smooth_stone_recipe':proof[PREFIX+'smooth_stone'],
  'potential_recipes_not_gameplay_proof':sorted(reached-SOURCES)}

if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--assets',type=Path,default=Path(__file__).resolve().parents[1]/'atomic-client'/'assets');args=p.parse_args()
 print(json.dumps(report(args.assets),indent=2,sort_keys=True))
