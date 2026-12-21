"""Compile an explicitly selected, pinned Java 26.3 reference to an offline Atomic rule packet."""

import argparse
import hashlib
import json
import math
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path
from java263_catalog import read_json

VERSION = '26.3'
SOURCE = '538b2b167248c648b2198f2c0d56eced10dfc0cf'
KEY = re.compile(r'minecraft:[a-z0-9_./-]+\Z')
COOKING = {'smelting','blasting','smoking','campfire_cooking'}
REFS = ('minecraft:blocks/','minecraft:entities/','minecraft:gameplay/fishing')


class Unsupported(ValueError):
    pass


def need(ok, what):
    if not ok:
        raise Unsupported(what)


def check(d, allow, label):
    need(isinstance(d, dict), f'{label}: object required')
    extra=set(d)-set(allow.split())
    need(not extra, f'{label}: unsupported fields {sorted(extra)}')


def ident(k, tagged=False):
    need(isinstance(k,str) and KEY.fullmatch(k[1:] if tagged and k.startswith('#') else k), f'invalid key {k!r}')
    return k


def ty(d):
    return ident(d['type']).split(':',1)[1]


def seq(v):
    return v if isinstance(v,list) else [v]


def num(v, name, low=0, high=65535):
    need(type(v) in (float,int) and math.isfinite(v) and low<=v<=high, f'{name}: invalid number')
    return v


def integer(v, name, low=0, high=65535):
    need(type(v) is int, f'{name}: integer required')
    return num(v,name,low,high)


def boo(v, name):
    need(type(v) is bool, f'{name}: boolean required')
    return v


def ingredient(value):
    options=[ident(x,True) for x in seq(value)]
    need(options and len(options)==len(set(options)), 'empty or duplicate ingredient alternatives')
    return options


def result(d):
    check(d,'id count','result')
    return {'item':ident(d['id']),'count':integer(d.get('count',1),'result count',1,99)}


def recipe(d):
    t=ty(d)
    common='type category group show_notification '
    info={k:d[k] for k in ('category','group','show_notification') if k in d}
    if t=='crafting_shaped':
        check(d,common+'pattern key result','shaped recipe')
        p=d['pattern']; code=d['key']; used={c for r in p for c in r if c!=' '}
        need(1<=len(p)<=3 and 1<=len(p[0])<=3 and all(len(r)==len(p[0]) for r in p),'bad recipe grid')
        need(used and used==set(code),'unused, unknown or empty recipe pattern keys')
        xs=[x for r in p for x,c in enumerate(r) if c!=' ']
        ys=[y for y,r in enumerate(p) if any(c!=' ' for c in r)]
        shape=[[None if c==' ' else ingredient(code[c]) for c in row[min(xs):max(xs)+1]] for row in p[min(ys):max(ys)+1]]
        return dict(kind='shaped',station='workbench' if max(len(shape),len(shape[0]))>2 else 'hand_or_workbench',
                    shape=shape,mirror=True,result=result(d['result']),**info)
    if t=='crafting_shapeless':
        check(d,common+'ingredients result','shapeless recipe')
        ins=[ingredient(x) for x in d['ingredients']]; need(1<=len(ins)<=9,'bad shapeless ingredient count')
        return dict(kind='shapeless',station='hand_or_workbench' if len(ins)<=4 else 'workbench',
                    ingredients=ins,result=result(d['result']),**info)
    if t in COOKING or t=='stonecutting':
        check(d,common+'ingredient result'+(' cookingtime experience' if t in COOKING else ''),t)
        fields=dict(ticks=integer(d['cookingtime'],'cooking time',1),experience=num(d['experience'],'experience')) if t in COOKING else {}
        return dict(kind='processing',station=t,ingredient=ingredient(d['ingredient']),result=result(d['result']),**fields,**info)
    raise Unsupported(f'recipe serializer {t}')


def expand_tags(tags, known):
    memo={}
    def expand(k,front):
        need(k in tags and k not in front, f'missing or cyclic tag #{k}')
        if k not in memo:
            entries=[]
            for i in tags[k]:
                ident(i,True)
                if i.startswith('#'):
                    entries.extend(expand(i[1:],front|{k}))
                else:
                    need(i in known,f'unknown item {i} in tag #{k}')
                    entries.append(i)
            memo[k]=list(dict.fromkeys(entries))
        return memo[k]
    return {k:expand(k,set()) for k in sorted(tags)}


def interval(v, label):
    if isinstance(v,dict):
        check(v,'min max',label)
        need(v,'empty '+label)
        out={k:num(x,label,-65535) for k,x in v.items()}
        need(out.get('min',-65535)<=out.get('max',65535),'inverted '+label)
        return out
    return {'min':num(v,label,-65535),'max':v}


def provider(v):
    if not isinstance(v,dict):
        return {'op':'constant','value':num(v,'constant',-65535)}
    t=ty(v)
    if t=='uniform':
        check(v,'type min max',t)
        return {'op':t,'min':provider(v['min']),'max':provider(v['max'])}
    if t=='binomial':
        check(v,'type n p',t)
        return {'op':t,'trials':provider(v['n']),'probability':provider(v['p'])}
    raise Unsupported('number provider '+t)


def tool_match(d):
    check(d,'items predicates count','tool predicate'); out={}
    if 'items' in d: out['items']=ingredient(d['items'])
    if 'count' in d: out['count']=interval(d['count'],'tool count')
    if 'predicates' in d:
        p=d['predicates']; check(p,'minecraft:enchantments','tool subpredicate')
        for e in p.get('minecraft:enchantments',[]):
            check(e,'enchantments levels','enchantment predicate')
            out.setdefault('enchantments',[]).append({'names':ingredient(e['enchantments']),
                  'levels':interval(e['levels'],'enchantment level') if 'levels' in e else {'min':1}})
    return out


def cube_bounds(raw):
    out=interval(raw,'cube size')
    return {k:integer(v,'cube size',1,65535) for k,v in out.items()}


def damage_actor(raw):
    check(raw,'minecraft:entity_type minecraft:components','damage actor')
    types=ingredient(raw['minecraft:entity_type'])
    result={'types':types}
    if 'minecraft:components' in raw:
        c=raw['minecraft:components']; check(c,'minecraft:frog/variant','damage frog variant')
        kind=ident(c['minecraft:frog/variant'])
        need(types==['minecraft:frog'] and kind in ('minecraft:cold','minecraft:temperate','minecraft:warm'),
             'unverified damage frog variant')
        result['frog_variant']=kind
    return result


def condition(c,predicates,active=frozenset()):
    if isinstance(c,str):
        ref=ident(c); need(ref in predicates and ref not in active,f'missing or cyclic predicate {ref}')
        return condition(predicates[ref],predicates,active|{ref})
    if isinstance(c,list): return {'op':'all_of','terms':[condition(a,predicates,active) for a in c]}
    t=ty(c)
    if t in ('all_of','any_of'):
        check(c,'type terms',t)
        return {'op':t,'terms':[condition(e,predicates,active) for e in c['terms']]}
    if t=='inverted':
        check(c,'type term',t); return {'op':t,'term':condition(c['term'],predicates,active)}
    if t in ('survives_explosion','killed_by_player'):
        check(c,'type',t); return {'op':t}
    if t=='random_chance':
        check(c,'type chance',t); return {'op':t,'chance':provider(c['chance'])}
    if t=='random_chance_with_enchanted_bonus':
        check(c,'type enchantment unenchanted_chance enchanted_chance',t)
        linear=c['enchanted_chance']; check(linear,'type base per_level_above_first',t)
        need(ty(linear)=='linear','unsupported level curve')
        return {'op':t,'enchantment':ident(c['enchantment']),'unenchanted':num(c['unenchanted_chance'],t,0,1),
                'base':num(linear['base'],t,0,1),'increment':num(linear['per_level_above_first'],t,-1,1)}
    if t=='match_tool':
        check(c,'type predicate',t); return {'op':t,'test':tool_match(c['predicate'])}
    if t=='match_block':
        check(c,'type blocks state',t); state=c.get('state',{})
        need(all(isinstance(v,str) for v in state.values()),'dynamic block state range')
        return {'op':t,'blocks':ingredient(c['blocks']) if 'blocks' in c else [],'state':state}
    if t=='table_bonus':
        check(c,'type enchantment chances',t); chances=[num(v,'table chance',0,1) for v in c['chances']]; need(chances,'empty table bonus')
        return {'op':t,'enchantment':ident(c['enchantment']),'chances':chances}
    if t=='entity_properties':
        check(c,'type entity predicate',t); e=c['predicate']; role=c['entity']
        if e=={} and role=='this':
            return {'op':'observed_actor_exists','role':role}
        if set(e)=={'minecraft:type_specific/fishing_hook'} and role=='this':
            q=e['minecraft:type_specific/fishing_hook']; check(q,'in_open_water',t)
            return {'op':'open_water','required':boo(q['in_open_water'],t)}
        if set(e) in ({'minecraft:vehicle'}, {'minecraft:flags','minecraft:vehicle'}):
            q=e['minecraft:vehicle']; check(q,'minecraft:entity_type','vehicle predicate')
            target={'op':'vehicle_type','role':role,'types':ingredient(q['minecraft:entity_type'])}
            if 'minecraft:flags' not in e: return target
            flags=e['minecraft:flags']; check(flags,'is_baby','vehicle flags')
            return {'op':'all_of','terms':[{'op':'known_baby','role':role,
                    'required':boo(flags['is_baby'],'vehicle is_baby')}, target]}
        if set(e)=={'minecraft:type_specific/cube_mob'}:
            q=e['minecraft:type_specific/cube_mob']; check(q,'size','cube predicate')
            return {'op':'cube_size','role':role,'bounds':cube_bounds(q['size'])}
        if set(e)=={'minecraft:type_specific/raider'}:
            q=e['minecraft:type_specific/raider']; check(q,'is_captain','raider predicate')
            return {'op':'raid_captain','role':role,'required':boo(q['is_captain'],t)}
        if set(e)=={'minecraft:components','minecraft:type_specific/sheep'}:
            q=e['minecraft:type_specific/sheep']; check(q,'sheared','sheep predicate')
            c=e['minecraft:components']; check(c,'minecraft:sheep/color','sheep components')
            color=c['minecraft:sheep/color']
            need(isinstance(color,str) and color in ('white','orange','magenta','light_blue','yellow','lime',
                'pink','gray','light_gray','cyan','purple','blue','brown','green','red','black'),'unknown wool color')
            return {'op':'sheep_state','role':role,'sheared':boo(q['sheared'],t),'color':color}
        if set(e)=={'minecraft:flags'}:
            return {'op':'entity_flags','role':role,'flags':{k:boo(v,t) for k,v in e['minecraft:flags'].items()}}
        if set(e)=={'minecraft:equipment'}:
            q=e['minecraft:equipment']; check(q,'mainhand',t)
            return {'op':'mainhand','role':role,'test':tool_match(q['mainhand'])}
        if set(e)=={'minecraft:entity_type'}:
            return {'op':'entity_type','role':role,'types':ingredient(e['minecraft:entity_type'])}
        raise Unsupported('entity predicate '+str(sorted(e)))
    if t=='damage_source_properties':
        check(c,'type predicate',t); p=c['predicate']; check(p,'tags direct_entity source_entity',t)
        need(bool(p),'empty damage source predicate')
        data={'op':'damage_source','tags':{}}
        if 'tags' in p:
            need(isinstance(p['tags'],list) and 1<=len(p['tags'])<=128,'damage tags must be a nonempty bounded list')
            for clause in p['tags']:
                check(clause,'id expected','damage type tag')
                tag=ident(clause['id'],True)
                need(tag.startswith('#') and tag[1:] not in data['tags'],'damage type tag must be unique and explicit')
                data['tags'][tag[1:]]=boo(clause['expected'],t)
        for field in ('direct','source'):
            if field+'_entity' in p: data[field]=damage_actor(p[field+'_entity'])
        return data
    if t=='location_check':
        if set(c)=={'type','offsetY','predicate'}:
            y=integer(c['offsetY'],'vertical plant offset',-1,1)
            q=c['predicate']; check(q,'block','neighbor predicate')
            b=q['block']; check(b,'blocks state','neighbor block')
            kind=ident(b['blocks']); state=b['state']; check(state,'half','neighbor plant half')
            half=state['half']
            need((y,half) in ((1,'upper'),(-1,'lower')) and kind in ('minecraft:tall_grass','minecraft:large_fern'),
                'location check outside audited plant pair')
            return {'op':'vertical_plant_half','offset':y,'block':kind,'half':half}
        check(c,'type predicate',t); q=c['predicate']; check(q,'biomes',t)
        return {'op':'biome','biomes':ingredient(q['biomes'])}
    raise Unsupported('loot condition '+t)


def conditions(o,preds):
    return [condition(x,preds) for x in seq(o['condition'])] if 'condition' in o else []


def modifier(m,preds,on_unavailable=None):
    t=ty(m); out={'op':t,'conditions':conditions(m,preds)}; common='type condition '
    if t=='set_count':
        check(m,common+'count add',t); out.update(count=provider(m['count']),add=boo(m.get('add',False),t))
    elif t=='limit_count':
        check(m,common+'limit',t); out['bounds']=interval(m['limit'],t)
    elif t=='apply_bonus':
        check(m,common+'enchantment formula parameters',t); form=ident(m['formula']).split(':')[1]; p=m.get('parameters',{})
        if form=='ore_drops': check(p,'',form)
        elif form=='uniform_bonus_count':
            check(p,'bonusMultiplier',form); out['multiplier']=integer(p['bonusMultiplier'],form)
        elif form=='binomial_with_bonus_count':
            check(p,'extra probability',form); out.update(extra=integer(p['extra'],form),probability=num(p['probability'],form,0,1))
        else: raise Unsupported('loot bonus formula '+form)
        out.update(enchantment=ident(m['enchantment']),formula=form)
    elif t=='enchanted_count_increase':
        check(m,common+'count enchantment limit',t); out.update(count=provider(m['count']),enchantment=ident(m['enchantment']),limit=integer(m.get('limit',0),t))
    elif t in ('explosion_decay','furnace_smelt'):
        check(m,common,t)
    elif t=='set_potion':
        check(m,common+'id',t); out['potion']=ident(m['id'])
    elif t=='copy_state':
        check(m,common+'block properties',t); key=ident(m['block'])
        if m['properties']==['honey_level'] and key in ('minecraft:beehive','minecraft:bee_nest'):
            return dict(out,op='copy_honey_level',block=key)
        stateful=('minecraft:'+wax+oxid+'copper_golem_statue' for wax in ('','waxed_')
                  for oxid in ('','exposed_','weathered_','oxidized_'))
        need(m['properties']==['copper_golem_pose'] and key in stateful,
             'loot modifier copy_state outside audited copper statue pose')
        out.update(op='copy_statue_pose',block=key)
    elif t=='copy_components':
        check(m,common+'source include',t)
        banner_fields=('minecraft:custom_name','minecraft:item_name','minecraft:tooltip_display',
                       'minecraft:banner_patterns','minecraft:rarity')
        includes=m.get('include')
        if m.get('source')=='block_entity' and isinstance(includes,list) and len(includes)==len(banner_fields) \
                and all(isinstance(k,str) for k in includes) and set(includes)==set(banner_fields):
            return dict(out,op='copy_banner')
        shulker_fields=('minecraft:custom_name','minecraft:container','minecraft:lock','minecraft:container_loot')
        if m.get('source')=='block_entity' and isinstance(includes,list) and len(includes)==len(shulker_fields) \
                and all(isinstance(k,str) for k in includes) and set(includes)==set(shulker_fields):
            return dict(out,op='copy_shulker')
        head_fields=('minecraft:profile','minecraft:note_block_sound','minecraft:custom_name')
        if m.get('source')=='block_entity' and isinstance(includes,list) and len(includes)==len(head_fields) \
                and all(isinstance(k,str) for k in includes) and set(includes)==set(head_fields):
            return dict(out,op='copy_head')
        if m.get('source')=='block_entity' and includes==['minecraft:bees']:
            return dict(out,op='copy_hive')
        if m.get('source')=='block_entity' and m.get('include')==['minecraft:pot_decorations']:
            return dict(out,op='copy_pot_decorations')
        need(m.get('source')=='block_entity' and m.get('include')==['minecraft:custom_name'],
             'loot modifier copy_components requires broader block metadata')
        # Admit only the audited name-only operation, never implicit all or
        # a mixed include list (containers, profile, tags, styles, etc.).
        out['op']='copy_block_name'
    elif t=='set_ominous_bottle_amplifier':
        check(m,common+'amplifier',t)
        amp=provider(m['amplifier'])
        def finite_int(x):
            if x['op']=='constant': return (integer(x['value'],t,0,4),)*2
            need(x['op']=='uniform','unverified amplifier provider '+x['op'])
            low,high=finite_int(x['min']),finite_int(x['max'])
            need(low[1]<=high[0],'inverted amplifier interval')
            return (low[0],high[1])
        finite_int(amp); out['amplifier']=amp
    elif t=='set_damage':
        check(m,common+'damage add',t); out.update(damage=provider(m['damage']),add=boo(m.get('add',False),t))
    elif on_unavailable is not None:
        return on_unavailable(m,preds)
    else:
        raise Unsupported('loot modifier '+t)
    return out


def modifiers(o,preds,on_unavailable=None):
    return [modifier(x,preds,on_unavailable) for x in seq(o['modifier'])] if 'modifier' in o else []


def entry(d,preds,on_unavailable=None):
    t=ty(d); common='type condition modifier '; out=dict(conditions=conditions(d,preds),functions=modifiers(d,preds,on_unavailable))
    if t in ('alternatives','group','sequence'):
        check(d,common+'children',t)
        need(not out['functions'],f'functions on composite entry {t}')
        children=[entry(x,preds,on_unavailable) for x in d['children']]; need(children,'empty composite')
        return dict(out,kind=t,children=children)
    common+='weight quality '
    out.update(weight=integer(d.get('weight',1),'entry weight',1,1000000),quality=integer(d.get('quality',0),'entry quality',-1000,1000))
    if t=='item':
        check(d,common+'name',t); return dict(out,kind='item',item=ident(d['name']))
    if t=='loot_table':
        check(d,common+'value',t); need(isinstance(d['value'],str),'inline nested loot table'); return dict(out,kind='table',table=ident(d['value']))
    if t=='tag':
        check(d,common+'items expand',t); target=ident(d['items'],True); need(target.startswith('#'),'tag entry requires tag')
        return dict(out,kind='tag',tag=target[1:],expand=boo(d['expand'],t))
    if t=='dynamic':
        check(d,common+'name',t)
        need(ident(d['name'])=='minecraft:sherds','unsupported dynamic entry source')
        return dict(out,kind='sherds')
    if t=='empty':
        check(d,common,t); return dict(out,kind='empty')
    raise Unsupported('loot entry '+t)


def loot(d,preds,on_unavailable=None):
    t=ty(d); need(t in ('block','entity','fishing','chest'),'loot context '+t)
    check(d,'type pools modifier random_sequence','loot table'); pools=[]
    for p in d.get('pools',[]):
        check(p,'rolls bonus_rolls entries condition modifier','loot pool')
        pools.append(dict(rolls=provider(p['rolls']),bonus_rolls=provider(p.get('bonus_rolls',0)),
            conditions=conditions(p,preds),functions=modifiers(p,preds,on_unavailable),entries=[entry(e,preds,on_unavailable) for e in p['entries']]))
    return {'context':'container' if t=='chest' else t,'pools':pools,'functions':modifiers(d,preds,on_unavailable),'random_sequence':d.get('random_sequence')}


def verify_options(r,items,tags):
    for k in r:
        if k.startswith('#'): need(k[1:] in tags,f'unknown item tag {k}')
        else: need(k in items,f'unknown item {k}')


def indexed(root):
    return {ident('minecraft:'+p.relative_to(root).as_posix().removesuffix('.json')):read_json(p.read_bytes())
            for p in sorted(root.rglob('*.json'))}


def shared_static_fish(from_context, name, child):
    # This one 26.3 link shares a static distribution, not Fishing context.
    if (from_context!='entity' or name!='minecraft:gameplay/fishing/fish' or child is None
            or child['context']!='fishing' or child['functions'] or len(child['pools'])!=1):
        return False
    p=child['pools'][0]
    return (p['rolls']=={'op':'constant','value':1} and p['bonus_rolls']=={'op':'constant','value':0}
            and not p['conditions'] and not p['functions'] and bool(p['entries'])
            and all(e['kind']=='item' and e['quality']==0 and not e['conditions'] and not e['functions']
                    for e in p['entries']))


def normalise(path, registry, known_remainders=None, on_unavailable=None):
    ref=read_json((path/'version.json').read_bytes())
    need((ref['id'],ref['protocol_version'],ref['data_version'])==(VERSION,777,5023),'wrong source version')
    root=path/'data'/'minecraft'
    items={ident('minecraft:'+s) for s in registry}
    tags=expand_tags({k:d['values'] for k,d in indexed(root/'tags/item').items()},items)
    # Enchantment tags in this pinned source name only enchantments, not item data.
    raw_ench={k:d['values'] for k,d in indexed(root/'tags/enchantment').items()}
    ench=expand_tags(raw_ench,{ident(v) for vs in raw_ench.values() for v in vs if not v.startswith('#')})
    preds=indexed(root/'predicate'); recipes={}; drops={}; rejected={}; loot_paths={}
    known_remainders=known_remainders or {}
    def remember(name,category,why): rejected.setdefault(category,{})[name]=str(why)
    for n,raw in indexed(root/'recipe').items():
        try:
            r=recipe(raw)
            require = [j for row in r.get('shape',[]) for j in row if j is not None]+r.get('ingredients',[])
            if 'ingredient' in r: require.append(r['ingredient'])
            for choices in require: verify_options(choices,items,tags)
            verify_options([r['result']['item']],items,tags)
            if n in known_remainders:
                rows={k:result(v) for k,v in known_remainders[n].items()}
                verify_options([j for k,v in rows.items() for j in (k,v['item'])],items,tags) if rows else None
                r['remainders']=rows
            elif (n=='minecraft:stone_pickaxe' and r.get('shape')==[
                [['#minecraft:stone_tool_materials']]*3,[None,['minecraft:stick'],None],[None,['minecraft:stick'],None]]
                and set(tags['minecraft:stone_tool_materials'])=={'minecraft:cobblestone','minecraft:blackstone','minecraft:cobbled_deepslate'}):
                # Explicit independently reviewed practice rule. Do not infer this for all recipes.
                r['remainders']={}
            recipes[n]=r
        except (Unsupported,ValueError,TypeError,KeyError) as e:
            remember(n,'recipe',e)
    for name in ('blocks','entities','gameplay'):
        for key,d in indexed(root/'loot_table'/name).items():
            n='minecraft:'+name+'/'+key.removeprefix('minecraft:')
            if name=='gameplay' and n!='minecraft:gameplay/fishing' and not n.startswith('minecraft:gameplay/fishing/'): continue
            cat='fishing' if name=='gameplay' else 'block' if name=='blocks' else 'entity'
            loot_paths[n]=cat
            try:
                tab=loot(d,preds,on_unavailable)
                need(tab['context']==cat,'loot category mismatch')
                for e in entries(tab):
                    if e['kind']=='item': verify_options([e['item']],items,tags)
                    if e['kind']=='tag': verify_options(['#'+e['tag']],items,tags)
                drops[n]=tab
            except (Unsupported,ValueError,TypeError,KeyError) as e:
                remember(n,cat,e)
    ok={}
    def tree_check(n,active):
        need(n not in active,f'loot reference cycle at {n}')
        if n in ok: return
        need(n in drops,f'unavailable nested table {n}')
        for e in entries(drops[n]):
            if e['kind']=='table':
                table=e['table']; need(loot_paths.get(table)==loot_paths[n] or shared_static_fish(loot_paths[n],table,drops.get(table)),f'cross-context loot reference to {table}')
                tree_check(table,active|{n})
        ok[n]=drops[n]
    for n in sorted(drops):
        try: tree_check(n,set())
        except Unsupported as e: remember(n,loot_paths[n],e)
    groups={'recipe':Counter(r['station'] for r in recipes.values()),'loot':Counter(r['context'] for r in ok.values())}
    pack={'schema':1,'target':VERSION,'provenance':'local_reference','items':sorted(items),'item_tags':tags,
          'enchantment_tags':ench,'recipes':recipes,'loot':dict(sorted(ok.items()))}
    return pack, {'accepted':groups,'rejected':rejected,'totals':{'recipes':len(recipes)+len(rejected.get('recipe',{})),
                'loot':dict(Counter(loot_paths.values()))},'recipes_with_remainders':sum('remainders' in r for r in recipes.values())}


def entries(tab):
    def walk(e):
        yield e
        for x in e.get('children',[]): yield from walk(x)
    for p in tab['pools']:
        for e in p['entries']: yield from walk(e)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--source',required=True,type=Path,help='clean local checkout pinned to mcmeta 26.3-data')
    p.add_argument('--registries',required=True,type=Path,help='local pinned item names used in Java 26.3 catalog')
    p.add_argument('--remainders',type=Path,help='optional trusted local recipe ID → consumed item ID → result map')
    p.add_argument('--out',required=True,type=Path,help='fresh output dir outside the repository')
    args=p.parse_args()
    try:
        need(not args.out.resolve().is_relative_to(Path(__file__).resolve().parents[1]),'output cannot be inside Atomic repository')
        def git(*a): return subprocess.check_output(['git','-C',str(args.source),*a],text=True).strip()
        need(git('rev-parse','HEAD')==SOURCE,'wrong mcmeta revision')
        need(not git('status','--porcelain'),'modified mcmeta checkout')
        manifest=read_json(Path(__file__).with_name('java263_sources.json').read_bytes())
        names=args.registries.read_bytes(); need(hashlib.sha256(names).hexdigest()==manifest['inputs']['item_keys']['sha256'],'item registry hash mismatch')
        pack,report=normalise(args.source,read_json(names),read_json(args.remainders.read_bytes()) if args.remainders else None)
        args.out.mkdir()
        def put(name,v): (args.out/name).write_text(json.dumps(v,ensure_ascii=False,sort_keys=True,allow_nan=False,separators=(',',':'))+'\n',encoding='utf-8',newline='\n')
        put('rules-26.3.json',pack); put('coverage.json',report)
        print(json.dumps({k:v for k,v in report.items() if k!='rejected'},sort_keys=True));
        print(json.dumps({k:len(rows) for k,rows in report['rejected'].items()},sort_keys=True)); return 0
    except (OSError,ValueError,TypeError,KeyError,subprocess.CalledProcessError) as e:
        print(f'rules importer rejected: {e}',file=sys.stderr); return 2


if __name__=='__main__':
    sys.exit(main())
