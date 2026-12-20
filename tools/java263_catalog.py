"""Build an offline reference, never a runtime database or a Mojang resource pack."""

import argparse
import csv
import hashlib
import itertools
import json
import math
import re
import sys
import zipfile
from collections import Counter
from pathlib import Path


class CatalogError(ValueError):
    pass


RELEASE = ('26.3', 777, 5023)
MINE = 'minecraft:'
KEY = re.compile(r'minecraft:[a-z0-9_./-]+\Z')
PROPERTY = re.compile(r'[a-z0-9_]+\Z')
VALUE = re.compile(r'[a-z0-9_-]+\Z')
AABB = re.compile(r'AABB\[([^\[\]]+)\] -> \[([^\[\]]+)\]')
INERT_AIR = {'minecraft:air', 'minecraft:cave_air', 'minecraft:void_air'}
EXCLUDED_PLACEHOLDER = 'placeholder:unassigned'
SHAPES = {'selection':'shape','collision':'collisionShape','interaction':'interactionShape',
          'occlusion':'occlusionShape','visual':'visualShape'}


def require(condition, reason):
    if not condition:
        raise CatalogError(reason)


def read_json(raw):
    def strict(pairs):
        result = {}
        for k, v in pairs:
            require(k not in result, f'duplicate JSON key {k}')
            result[k] = v
        return result
    def no_constant(name):
        raise CatalogError(f'not a finite JSON number: {name}')
    return json.loads(raw, object_pairs_hook=strict, parse_constant=no_constant)


def key(raw):
    full = raw if ':' in raw else MINE + raw
    require(KEY.fullmatch(full), f'invalid registry key {raw}')
    return full


def integer(value, label, lo=0, hi=2**31 - 1):
    require(type(value) is int and lo <= value <= hi, f'invalid {label}: {value!r}')
    return value


def numeric(value, label, lowest=0):
    require(type(value) in (float, int) and math.isfinite(value) and value >= lowest,
            f'invalid {label}: {value!r}')
    return value


def flag(value, label):
    require(type(value) is bool, f'invalid boolean {label}: {value!r}')
    return value


def unique(values, label):
    values = list(values)
    require(len(set(values)) == len(values), f'duplicate {label}')
    return values


def dense(values, label):
    values = unique(values, label)
    require(sorted(values) == list(range(len(values))), f'non-contiguous {label} range')


def names(table, field):
    return set(unique((key(x) for x in table), field))


def by_name(table, field):
    ks = unique((key(row['name']) for row in table), field)
    return dict(zip(ks, table))


def version(s):
    for what in ('mc_version', 'registry_version'):
        v = s[what]
        require((v['id'],v['protocol_version'],v['data_version']) == RELEASE and v['type']=='release',
                f'wrong version in {what}')
    v = s['minestom_version']
    require((v['name'],v['protocol'],v['world']) == RELEASE, 'wrong version in Minestom artifact')
    v = s['prism_version']
    require((v['minecraftVersion'],v['version'],v['releaseType']) == (*RELEASE[:2], 'release'),
            'wrong version in Prismarine PR')


def domain(props, source):
    for name, vals in props.items():
        require(PROPERTY.fullmatch(name) and isinstance(vals,list) and vals and all(
            isinstance(v,str) and VALUE.fullmatch(v) for v in vals), f'invalid property domain in {source}: {name}')
        unique(vals, f'property values in {source}: {name}')
    return props


def state_parts(encoded, props, source):
    require(encoded.startswith('[') and encoded.endswith(']'),f'invalid state property in {source}: {encoded}')
    result = {}
    for assignment in encoded[1:-1].split(',') if encoded != '[]' else []:
        name, sep, val = assignment.partition('=')
        require(sep and name not in result and name in props and val in props[name],
                f'invalid state property in {source}: {assignment}')
        result[name] = val
    require(result.keys() == props.keys(), f'incomplete state property set in {source}: {encoded}')
    return result


def state_key(block, props):
    suffix = ','.join(f'{name}={value}' for name,value in sorted(props.items()))
    return f'{block}[{suffix}]' if suffix else block


def bounds(encoded, source):
    require(isinstance(encoded,str) and encoded.startswith('[') and encoded.endswith(']'), f'bad shape {source}')
    if encoded == '[]':
        return []
    result, offset = [], 1
    for match in AABB.finditer(encoded, 1, len(encoded)-1):
        require(match.start()==offset, f'bad shape syntax in {source}')
        try:
            v = [float(part) for triple in match.groups() for part in triple.split(',')]
        except ValueError as exc:
            raise CatalogError(f'bad shape numbers in {source}') from exc
        require(len(v)==6 and all(map(math.isfinite,v)) and all(a<=b for a,b in zip(v[:3],v[3:])),
                f'invalid shape bounds in {source}')
        result.append(v)
        offset=match.end()
        if encoded[offset:offset+2]==', ':
            offset += 2
            require(offset<len(encoded)-1, f'trailing shape separator in {source}')
    require(result and offset==len(encoded)-1, f'bad shape ending in {source}')
    return sorted(result)


def tag_graph(records, blocks):
    graph = {tag:unique((row['values']),f'members of tag {tag}') for tag,row in records.items()}
    done = set()
    def visit(tag, active):
        require(tag in graph, f'broken tag reference {tag}')
        require(tag not in active, f'tag cycle {tag}')
        if tag in done:
            return
        for member in graph[tag]:
            if member.startswith('#'):
                visit(member[1:], active | {tag})
            else:
                require(member in blocks, f'broken block reference {member} in tag {tag}')
        done.add(tag)
    for tag in graph:
        require(KEY.fullmatch(tag),f'invalid tag name {tag}')
        visit(tag,set())
    return {tag:sorted(members) for tag,members in graph.items()}


def item_components(c, item):
    def recorded(value, absent='absent_component'):
        return {'value':value,'status':'one_reference_not_measured' if value is not None else absent}
    f=c.get(MINE+'food')
    food=None
    if f is not None:
        food={'nutrition':integer(f['nutrition'],item+' nutrition'),
              'saturation':numeric(f['saturation'],item+' saturation')}
        if 'can_always_eat' in f:
            food['can_always_eat']=flag(f['can_always_eat'],item+' can always eat')
    w=c.get(MINE+'weapon')
    attack_wear=w.get('item_damage_per_attack') if w is not None else None
    if attack_wear is not None:
        attack_wear=integer(attack_wear,item+' wear per attack')
    fuel={}
    def scalar_or_reference(value):
        if isinstance(value,str):
            require(KEY.fullmatch(value), f'invalid fuel reference {value} on {item}')
            return {'reference':value}
        return {'value':numeric(value,item+' fuel')}
    for kind,field in [('cooking','burn_time'),('brewing','uses')]:
        norm=c.get(MINE+kind+'_fuel')
        if norm is not None:
            fuel[kind]={'status':'component_reference_not_measured',
                        field:scalar_or_reference(norm[field]),
                        'speed_multiplier':scalar_or_reference(norm['speed_multiplier'])}
    return {'food':recorded(food),'fuel':fuel,
            'wear_per_attack':recorded(attack_wear,'omitted_in_reference' if w is not None else 'absent_component')}


def build_catalog(s, overlay, game, local_textures):
    version(s)
    id_lists = {k:names(s[k+'_keys'], k) for k in ('block','item','recipe','fluid','effect','enchantment','tag')}
    blocks, items, tags, loot = s['blocks'],s['items'],s['tags'],s['loot']
    for group in (blocks,items,loot):
        require(all(KEY.fullmatch(name) for name in group),'bad key in Minestom')
    require(set(loot) <= set(blocks), 'broken block reference in loot index')
    tags = tag_graph(tags,blocks)
    prism_blocks = by_name(s['prism_blocks'],'Prismarine block key')
    prism_items = by_name(s['prism_items'],'Prismarine item key')
    brief = {key(n):v for n,v in s['summary'].items()}
    require(len(brief)==len(s['summary']),'duplicate summary block key')
    for group,label in [(blocks,'Minestom block'),(items,'Minestom item'),
                        (prism_blocks,'Prismarine block'),(prism_items,'Prismarine item')]:
        dense((integer(row['id'], label+' ID') for row in group.values()),label+' ID')
    it_by_id={str(row['id']):n for n,row in prism_items.items()}
    out = {'schema':1,'target':{'edition':'java','version':RELEASE[0],'protocol':RELEASE[1],
        'world_version':RELEASE[2]}, 'distribution':'local_reference_only',
        'blocks':[],'block_states':[],'items':[],'block_parameters':{},'state_geometry':{},
        'item_parameters':{},'tools':{},'block_tags':tags,'art_queue':[],'differences':[],
        'loot':{n:{'status':'index_only' if n in loot else 'no_reference'} for n in blocks},
        **{group+'s':{n:{'status':'index_only'} for n in id_lists[group]} for group in ('recipe','fluid','effect','enchantment')}}
    differences = out['differences']
    for group, primary, other, label in (
        ('block_keys',id_lists['block'],set(blocks),'minestom'),
        ('block_keys',id_lists['block'],set(prism_blocks),'prismarine'),
        ('block_keys',id_lists['block'],set(brief),'mcmeta_summary'),
        ('item_keys',id_lists['item'],set(items),'minestom'),
        ('item_keys',id_lists['item'],set(prism_items),'prismarine'),
        ('tag_keys',id_lists['tag'],set(tags),'minestom')):
        for n in sorted(primary ^ other):
            differences.append({'key':n,'field':group,'mcmeta_index':n in primary,label:n in other})

    def agree(n, field, a, b, observed=True):
        if not observed:
            return {'value':a,'status':'one_reference_not_measured'}
        if a==b:
            return {'value':a,'status':'agreed_reference_not_measured'}
        differences.append({'key':n,'field':field,'minestom':a,'prismarine':b})
        return {'value':None,'status':'diverges'}

    def validate_summary(n, props, default):
        if n not in brief:
            return
        d,w=brief[n]
        domain(d,n+' mcmeta'); state_parts('['+','.join(f'{a}={b}' for a,b in w.items())+']',d,n+' mcmeta')
        if {k:set(v) for k,v in props.items()} != {k:set(v) for k,v in d.items()}:
            differences.append({'key':n,'field':'property_domains','minestom':props,'mcmeta_summary':d})
        if default!=w:
            differences.append({'key':n,'field':'default_properties','minestom':default,'mcmeta_summary':w})

    all_state_ids, pstate_ids = [], []
    for n,p in sorted(prism_blocks.items()):
        lo,hi=(integer(p[k],n+' state bound',hi=100_000) for k in ('minStateId','maxStateId'))
        require(lo<=p['defaultState']<=hi, f'default outside state range {n}')
        pstate_ids.extend(range(lo,hi+1))
    dense(pstate_ids,'Prismarine state ID')

    for n,b in sorted(blocks.items()):
        props=domain(b.get('properties',{}),n)
        rows={}
        p=prism_blocks.get(n)
        default_id=integer(b['defaultStateId'],n+' default state ID')
        base_emission=integer(b.get('lightEmission',0),n+' default emission',hi=15)
        for encoded,val in b['states'].items():
            parts=state_parts(encoded,props,n)
            rk=state_key(n,parts)
            require(rk not in rows, f'duplicate canonical state {rk}')
            state_id=integer(val['stateId'],n+' state ID')
            rows[rk]=(parts,state_id)
            out['state_geometry'][rk]={
                field:bounds(val.get(source,b[source]),f'{rk} {field}') for field,source in SHAPES.items()}
            # The pinned exporter omits zero emission *and* properties equal to the base.
            # With a positive base, an absent non-default entry cannot be resolved from that export.
            ambiguous='lightEmission' not in val and base_emission>0 and state_id!=default_id
            if ambiguous:
                emission=None
            else:
                emission=integer(val.get('lightEmission',base_emission),f'{rk} emission',hi=15)
            out['state_geometry'][rk].update({'status':'static_reference_not_measured',
                'lightEmission':emission,'lightEmissionStatus':'ambiguous_export' if ambiguous else 'static_reference_not_measured',
                'lightBlock':integer(val.get('lightBlock',b['lightBlock']),f'{rk} blocked light',hi=15)})
        actual=unique((r[1] for r in rows.values()),f'state ID for {n}')
        require(len(actual)==math.prod(map(len,props.values())),f'incomplete property state set {n}')
        require(sorted(actual)==list(range(min(actual),min(actual)+len(actual))),f'bad state range {n}')
        all_state_ids.extend(actual)
        require(default_id in actual,f'dangling default state {n}')
        defaults=next(v[0] for v in rows.values() if v[1]==default_id)
        validate_summary(n,props,defaults)
        if p:
            pnames=unique((r['name'] for r in p['states']),n+' Prismarine property')
            pprops=domain(dict(zip(pnames,(r.get('values',['true','false']) if r['type']=='bool'
                         else r['values'] for r in p['states']))),n+' Prismarine')
            for r in p['states']:
                require(len(pprops[r['name']])==r['num_values'],f'bad property range {n}:{r["name"]}')
            require(math.prod(map(len,pprops.values()))==p['maxStateId']-p['minStateId']+1,
                    f'bad Prismarine state range {n}')
            for i,coords in enumerate(itertools.product(*pprops.values()),p['minStateId']):
                rk=state_key(n,dict(zip(pprops,coords)))
                v=rows.get(rk)
                if v is None or v[1]!=i:
                    agree(rk,'wire_state_id',v[1] if v else None,i)
            if props.keys()!=pprops.keys() or any(set(props[k])!=set(pprops[k]) for k in props if k in pprops):
                agree(n,'property_domains',props,pprops)
            agree(n,'wire_block_id',b['id'],p['id'])
            agree(n,'wire_default_state_id',default_id,p['defaultState'])
        for rk,(parts,state_id) in sorted(rows.items()):
            out['block_states'].append({'key':rk,'block':n,'properties':parts,'wire_id':state_id,'default':state_id==default_id})
        item=b.get('correspondingItem')
        require(item is None or item in items, f'broken item link {item} from {n}')
        out['blocks'].append({'key':n,'wire_id':b['id'],'properties':props,'default':state_key(n,defaults),
                             'state_count':len(rows),'corresponding_item':item})
        pd={}
        for field,m_field,p_field,floor in [('hardness','hardness','hardness',-1),
            ('blast_resistance','explosionResistance','resistance',0)]:
            pd[field]=agree(n,field,numeric(b[m_field],n,floor),numeric(p[p_field],n,floor) if p else None,p is not None)
        for field,m_field,p_field in [('default_emitted_light','lightEmission','emitLight'),
            ('default_blocked_light','lightBlock','filterLight')]:
            pd[field]=agree(n,field,integer(b.get(m_field,0),n,hi=15),integer(p[p_field],n,hi=15) if p else None,p is not None)
        hints=p.get('harvestTools',{}) if p else {}
        require(all(i in it_by_id and count is True for i,count in hints.items()),f'broken harvest tool item for {n}')
        pd.update({'allowed_harvest_tool_hints':sorted(it_by_id[i] for i in hints),
                   'harvest_tool_hints_status':'prismarine_only_not_an_exhaustive_rule' if hints else 'no_reference',
                   'requires_tool_flag':flag(b['requiresTool'],n), 'default_friction':numeric(b['friction'],n),
                   'diggable_hint':flag(p['diggable'],n) if p else None,
                   'break_duration':{'status':'no_reference'},'loot_behavior':{'status':'no_reference'}})
        out['block_parameters'][n]=pd
    dense(all_state_ids,'Minestom state ID')

    for n,d in sorted(items.items()):
        c,p=d['components'],prism_items.get(n)
        block=d.get('correspondingBlock')
        require(block is None or block in blocks, f'broken block link from item {n}')
        out['items'].append({'key':n,'wire_id':d['id'],'corresponding_block':block})
        if p:
            agree(n,'wire_item_id',d['id'],p['id'])
        durability=c.get(MINE+'max_damage'); p_durability=p.get('maxDurability') if p else None
        def wear(value):
            return integer(value,n+' max damage',lo=1) if value is not None else None
        out['item_parameters'][n]={
            'stack_limit':agree(n,'stack_limit',integer(c[MINE+'max_stack_size'],n,lo=1,hi=99),
                                integer(p['stackSize'],n,lo=1,hi=99) if p else None,p is not None),
            'max_durability':agree(n,'max_durability',wear(durability),wear(p_durability),p is not None),
            'component_keys_present': sorted(k for k in c if k in {
                MINE+'cooking_fuel',MINE+'brewing_fuel',MINE+'equippable',MINE+'weapon',
                MINE+'kinetic_weapon',MINE+'piercing_weapon',MINE+'food',MINE+'consumable',
                MINE+'enchantable',MINE+'repairable',MINE+'tool',MINE+'container'}),
            'component_behavior':{'status':'no_reference'}, **item_components(c,n)}
        if MINE+'tool' in c:
            t=c[MINE+'tool']; rules=[]
            for rule in t['rules']:
                selector=rule['blocks']
                require(isinstance(selector,str) and (selector[1:] in tags if selector.startswith('#')
                        else selector in blocks),f'broken tool tag or block selector {selector} on {n}')
                rules.append({'selector':selector,
                    'speed':numeric(rule['speed'],n) if 'speed' in rule else None,
                    'correct_for_drops':flag(rule['correct_for_drops'],n) if 'correct_for_drops' in rule else None})
            wear=t.get('damage_per_block')
            out['tools'][n]={'status':'component_reference_not_measured','rules':rules,
                'damage_per_block':integer(wear,n+' damage per block') if wear is not None else None,
                'default_mining_speed':numeric(t['default_mining_speed'],n) if 'default_mining_speed' in t else None}

    art(out,overlay,game,local_textures)
    out['counts']={k:len(out[k]) for k in ('blocks','block_states','items','recipes','fluids','effects',
                   'enchantments','tools','block_tags','differences')}
    out['counts'].update({'block_loot_indexes':len(loot),'static_state_geometry':len(out['state_geometry']),
                          'gameplay_measurements':0, 'ambiguous_state_emission':sum(row['lightEmission'] is None for row in out['state_geometry'].values()),
                          'food_components':sum(row['food']['value'] is not None for row in out['item_parameters'].values()),
                          'explicit_wear_per_attack':sum(row['wear_per_attack']['value'] is not None for row in out['item_parameters'].values()),
                          'cooking_fuel_components':sum('cooking' in row['fuel'] for row in out['item_parameters'].values()),
                          'brewing_fuel_components':sum('brewing' in row['fuel'] for row in out['item_parameters'].values()),
                          'missing_art_review':sum(x['status']=='geometry_review' for x in out['art_queue'])})
    out['counts']['block_art']=dict(Counter(x['status'] for x in out['art_queue'] if x['kind']=='block'))
    out['counts']['item_art']=dict(Counter(x['status'] for x in out['art_queue'] if x['kind']=='item'))
    out['differences'].sort(key=lambda row:(row['key'],row['field']))
    return out


def art(out, overlay, game, textures):
    for kind in ('block','item'):
        existing={row['id']:row for row in game[kind+'s']}
        rows=out[kind+'s']; known=overlay[kind+'s']
        require(known.keys()<={b['key'] for b in rows},f'unknown Java {kind} art target')
        for row in rows:
            n=row['key']; mapped=known.get(n)
            info=mapped if kind=='block' and mapped else {}
            atomic_id=mapped if kind=='item' else info.get('atomic_id')
            require(atomic_id is None or atomic_id in existing,f'unknown Atomic {kind} art target {atomic_id}')
            faces=info.get('faces',{})
            require(set(faces.values())<=textures,f'unknown texture on {n}')
            status='no_art_air' if n in INERT_AIR else 'geometry_review'
            if kind=='block' and mapped:
                status='existing_placeholder' if existing[atomic_id].get('fallback') else 'present'
            if kind=='item' and mapped:
                status='existing_ui_icon'  # icon exists, not a finished item texture
            out['art_queue'].append({'kind':kind,'key':n,'status':status,'atomic_id':atomic_id,
                'geometry':'unverified' if status=='geometry_review' else 'n/a' if status=='no_art_air' else 'own_preview',
                'faces':faces,'variants':info.get('variants',';'.join(sorted(row.get('properties',{})))),
                'fallback':EXCLUDED_PLACEHOLDER if status=='geometry_review' else None})


def packed(root, manifest):
    values={}
    for name,info in manifest['inputs'].items():
        require(Path(info['file']).name==info['file'],'manifest input must be a basename')
        data=(root/info['file']).read_bytes()
        require(hashlib.sha256(data).hexdigest()==info['sha256'],f'pinned hash mismatch for {name}')
        if name=='minestom_data':
            expected=info['members']
            with zipfile.ZipFile(root/info['file']) as z:
                unique(z.namelist(),'ZIP member')
                for item,entry in expected.items():
                    raw=z.read(entry)
                    # No binary code or raw ZIP contents are extracted to disk.
                    val=read_json(raw)
                    values[item]={k:None for k in val} if item=='loot' else val
        else:
            values[name]=read_json(data)
    return values


def write_catalog(out, destination):
    destination.mkdir()
    def dump(name, data):
        (destination/name).write_text(json.dumps(data,ensure_ascii=False,sort_keys=True,
                                                allow_nan=False,separators=(',',':'))+'\n',encoding='utf-8',newline='\n')
    for name,data in sorted(out.items()):
        dump(name.replace('_','-')+'.json',data)
    with (destination/'art-queue.tsv').open('w',encoding='utf-8',newline='') as f:
        columns=('kind','key','status','atomic_id','geometry','faces','variants','fallback')
        writer=csv.DictWriter(f,columns,delimiter='\t',lineterminator='\n'); writer.writeheader()
        for row in sorted(out['art_queue'],key=lambda x:(x['kind'],x['key'])):
            writer.writerow(dict(row,faces=';'.join(f'{k}={v}' for k,v in sorted(row['faces'].items()))))


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--source-dir',required=True,type=Path,help='only the pinned reference inputs')
    p.add_argument('--output',required=True,type=Path,help='new output directory outside this repository')
    arg=p.parse_args()
    src=Path(__file__).resolve().parent
    root=src.parent
    try:
        require(not arg.output.resolve().is_relative_to(root), 'output cannot be inside the repository')
        manifest=read_json((src/'java263_sources.json').read_bytes())
        assets=root/'atomic-client/assets'
        d=build_catalog(packed(arg.source_dir,manifest),read_json((src/'java263_art.json').read_bytes()),
                        read_json((assets/'catalog-v1.json').read_bytes()),{p.stem for p in (assets/'tiles').glob('*.png')})
        d['provenance']=manifest
        write_catalog(d,arg.output)
    except (OSError,ValueError,TypeError,KeyError,zipfile.BadZipFile) as exc:
        print(f'catalog rejected: {exc}',file=sys.stderr)
        return 2
    print(json.dumps(d['counts'],sort_keys=True))
    return 3 if d['differences'] else 0


if __name__=='__main__':
    sys.exit(main())
