"""Project exact default self-drops and factual tool/shape constraints for three Atomic cubes."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import zipfile

from java263_catalog import build_catalog, packed, read_json, require
from java263_storage_sample import RULES_SHA

EXPECTED={'minecraft:coal_block':'wood','minecraft:iron_block':'stone','minecraft:raw_iron_block':'stone'}
BOX=[[0,0,0,1,1,1]]


def audit(source, header):
    require(source.get('schema')==1 and source.get('target')=='26.3' and header.get('differences')==[],
            'exact 26.3 references must agree')
    require(set(EXPECTED)<=set(source.get('items',[])), 'missing registered compact block item')
    tags=header['block_tags']
    def expand(name, trace=()):
        require(name in tags and name not in trace and len(trace)<30, 'unknown or cyclic block tag')
        return set().union(*(expand(k[1:],(*trace,name)) if k.startswith('#') else {k} for k in tags[name]))
    effective=expand('minecraft:mineable/pickaxe')
    incorrect_wood=expand('minecraft:incorrect_for_wooden_tool')
    incorrect_stone=expand('minecraft:incorrect_for_stone_tool')
    result,facts={},{}
    for key, expected_tier in EXPECTED.items():
        block=header['block_parameters'][key]
        stack=header['item_parameters'][key]
        shape=header['state_geometry'].get(key,{})
        other=any(k.startswith(key+'[') for k in header['state_geometry'])
        require(all(shape.get(k)==BOX for k in ('collision','occlusion','selection','visual'))
                and shape.get('interaction')==[] and not other, f'{key}: not exactly one checked full cube state')
        for field,value in (('hardness',5),('blast_resistance',6),('default_blocked_light',15),('default_emitted_light',0)):
            require(block.get(field)=={'value':value,'status':'agreed_reference_not_measured'},f'{key}: unknown or changed {field}')
        require(key in effective and key not in incorrect_stone and block.get('requires_tool_flag') is True
                and stack.get('stack_limit',{}).get('value')==64 and stack.get('max_durability',{}).get('value','unknown') is None,
                f'{key}: tool/drop or default inventory constraints changed')
        tier='stone' if key in incorrect_wood else 'wood'
        require(tier==expected_tier,f'{key}: exact minimum tier changed')
        name=key.replace('minecraft:','minecraft:blocks/')
        pool={'rolls':{'op':'constant','value':1},'bonus_rolls':{'op':'constant','value':0},
              'conditions':[{'op':'survives_explosion'}],'functions':[],
              'entries':[{'kind':'item','weight':1,'quality':0,'item':key,'conditions':[],'functions':[]}]}
        loot=source.get('loot',{}).get(name,{})
        require(loot.get('context')=='block' and loot.get('functions')==[] and loot.get('pools')==[pool],
                f'{key}: precise guarded one-item self-drop no longer matches')
        result[name]={'context':'block','functions':[],'random_sequence':None,'pools':[pool]}
        facts[key]={'tier':tier,'hardness':5,'resistance':6,'item_stack':64,'light_block':15,'light_emit':0}
    return ({'schema':1,'target':'26.3',
             'provenance':'Atomic independently shaped ore-storage cube self-drop facts from pinned 26.3 sources; dynamic mining timing not measured',
             'items':sorted(EXPECTED),'item_tags':{},'enchantment_tags':{},'recipes':{},'loot':result},facts)


def check_game(game,facts):
    indexed={b['java_key']:b for b in game['blocks']}
    items={i['java_key']:i for i in game['items']}
    for key,f in facts.items():
        b,i=indexed[key],items[key]
        require(b.get('hardness_reference')==f['hardness'] and b.get('blast_resistance_reference')==f['resistance']
                and b.get('state')=='default' and b.get('axes',[])==[] and b.get('needs_pick') is True
                and b.get('min_pick_tier')==f['tier'] and b.get('fallback') is True
                and b.get('loot_table')==key.replace('minecraft:','minecraft:blocks/')
                and i.get('place')==key.split(':',1)[1] and i.get('stack_limit')==f['item_stack'],
                f'{key}: Atomic block catalog binding differs from the checked 26.3 facts')


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--rules',type=Path,required=True)
    parser.add_argument('--catalog-source',type=Path,required=True)
    parser.add_argument('--output',type=Path,required=True)
    parser.add_argument('--verify-game',action='store_true')
    args=parser.parse_args()
    root=Path(__file__).resolve().parent.parent
    assets=root/'atomic-client/assets'
    try:
        require(not args.output.is_symlink() and not args.output.resolve().is_relative_to(root),
                'output must be a new local file outside repository')
        with args.rules.open('rb') as f:
            raw=f.read(12*1024*1024+1)
        require(len(raw)<=12*1024*1024 and hashlib.sha256(raw).hexdigest()==RULES_SHA,'wrong pinned rule source')
        raw_catalog=packed(args.catalog_source,read_json((root/'tools/java263_sources.json').read_bytes()))
        game=read_json((assets/'catalog-v1.json').read_bytes())
        facts_source=build_catalog(raw_catalog,read_json((root/'tools/java263_art.json').read_bytes()),game,
                                   {p.stem for p in (assets/'tiles').glob('*.png')})
        output,facts=audit(read_json(raw),facts_source)
        if args.verify_game:
            check_game(game,facts)
        with args.output.open('x',encoding='utf-8',newline='\n') as f:
            json.dump(output,f,sort_keys=True,allow_nan=False,separators=(',',':'));f.write('\n')
        print(json.dumps(facts,sort_keys=True))
    except (OSError,ValueError,TypeError,KeyError,zipfile.BadZipFile) as exc:
        print(f'Mineral cube evidence rejected: {exc}',file=sys.stderr)
        return 2
    return 0

if __name__=='__main__':
    sys.exit(main())
