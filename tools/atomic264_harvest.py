"""Cross-check 26.4 block hardness, harvest gates, tool rules and their tags.
No game data archive is shipped: only these derived plain numeric facts.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import zipfile

from atomic264_registry import INPUT_SHA, VERSION, require, unique

GO_HARDNESS_SHA='603e019b63e06a7bc0d6a2097a914609c451764ae568f8345e630625f6ce9c5d'
GO_COMMIT='3705082273ae2c6c46db30e988ea5bdc12ff88f4'
MCMETA='7161196877ca83314bf2ebf209f4def73fe0456f'
FAMILIES=('axe','hoe','pickaxe','shovel')
TIERS=('wooden','stone','copper','iron','golden','diamond','netherite')
TAG_NAMES={f'minecraft:mineable/{x}' for x in FAMILIES}|{
    f'minecraft:incorrect_for_{t if t!="golden" else "gold"}_tool' for t in TIERS
}|{f'minecraft:needs_{t}_tool' for t in ('stone','iron','diamond')}

def pinned(path,sha):
    data=path.read_bytes()
    require(hashlib.sha256(data).hexdigest()==sha,'wrong source digest '+str(path))
    return data

def go_blocks(source):
    require(source.startswith('// Code generated for Minecraft 26.4 (Protocol 778);'),'wrong Go block version')
    def parse(name,typ,pat,convert):
        m=re.search(r'var '+name+r' = map\[string\]'+typ+r'\{\n(.*?)\n\}',source,re.S)
        require(m is not None,'missing Go block table '+name)
        out={}
        for line in m[1].splitlines():
            row=re.fullmatch(r'\s*"(minecraft:[a-z0-9_]+)":\s*('+pat+r'),',line)
            require(row is not None and row[1] not in out,'invalid duplicate Go block row')
            out[row[1]]=convert(row[2])
        return out
    return (parse('blockHardness','float32',r'[-\d.eE+]+',float),
            parse('blockRequiresCorrectTool','bool',r'true|false',lambda x:x=='true'))

def go_tools(source):
    require(source.startswith('// Code generated for Minecraft 26.4 (Protocol 778);'),'wrong Go item version')
    out={}
    for _,key,body in re.findall(r'^\t(\d+): \{ // (minecraft:[a-z0-9_]+)\n(.*?)^\t\},$',source,re.M|re.S):
        if not any(key==f'minecraft:{t}_{f}' for t in TIERS for f in FAMILIES):
            continue
        require(key not in out,'duplicate Go tool '+key)
        durability=re.findall(r'^\t\tMaxDamage:\s*(\d+),$',body,re.M)
        m=re.search(r'Tool: &Tool\{\n\s*DefaultMiningSpeed: (\d+), DamagePerBlock: (\d+), CanDestroyBlocksInCreative: (true|false),\n\s*Rules: \[\]ToolRule\{\n(.*?)\n\s*\},\n\s*\},',body,re.S)
        require(len(durability)==1 and m is not None,'unknown Go tool '+key)
        rules=[]
        for line in m[4].splitlines():
            row=re.fullmatch(r'\s*\{Blocks: \[\]string\{"(#[a-z0-9_:/.]+)"\}, (?:Speed: ([\d.]+), HasSpeed: true, )?CorrectForDrops: (true|false), HasCorrectForDrops: true\},',line)
            require(row is not None,'unsupported Go rule '+key)
            r={'blocks':row[1],'correct_for_drops':row[3]=='true'}
            if row[2] is not None:r['speed']=float(row[2])
            rules.append(r)
        out[key]=(int(durability[0]),{'rules':rules,'default_mining_speed':int(m[1]),
                   'damage_per_block':int(m[2]),'can_destroy_blocks_in_creative':m[3]=='true'})
    require(len(out)==28,'incomplete Go ordinary tools')
    return out

def resolve(tags,tag,keys,active=()):
    require(tag in tags and tag not in active,'missing/cyclic tool tag '+tag)
    raw=tags[tag]
    require(set(raw)=={'values'} and isinstance(raw['values'],list),'unexpected tag structure '+tag)
    found=set()
    for entry in raw['values']:
        require(isinstance(entry,str),'unknown tag entry')
        if entry.startswith('#'):found.update(resolve(tags,entry[1:],keys,active+(tag,)))
        else:
            require(entry in keys,'unknown block '+entry)
            found.add(entry)
    return found

def build(jar,hardness,go_items,reference):
    pinned(jar,INPUT_SHA[0])
    gh,gr=go_blocks(pinned(hardness,GO_HARDNESS_SHA).decode())
    gt=go_tools(pinned(go_items,INPUT_SHA[1]).decode())
    def git(*args):
        return subprocess.check_output(['git','-C',str(reference),*args])
    require(git('rev-parse','HEAD').decode().strip()==MCMETA,'wrong reference commit')
    result={}
    omitted={}
    tools={}
    excluded_tools=[]
    with zipfile.ZipFile(jar) as z:
        def data(name):
            path='net/minestom/data/'+name+'.json'
            require(z.namelist().count(path)==1,'missing or duplicated '+path)
            return json.loads(z.read(path),object_pairs_hook=unique)
        c=data('constants')
        require(tuple(c[k] for k in ('name','protocol','world','resourcepack','datapack'))==VERSION,'wrong source release')
        blocks=data('block');items=data('item');tags=data('tags/block')
        require(set(gh)==set(blocks) and set(gr)<=set(blocks),'block key divergence')
        for k,r in sorted(blocks.items()):
            h=r['hardness'];correct=r['requiresTool']
            require(type(correct) is bool and type(h) in (float,int) and math.isfinite(h),'invalid block facts '+k)
            require(gh[k]==h and gr.get(k,False)==correct,'block facts divergence '+k)
            if h<0:reason='unbreakable'
            elif h==0:reason='instant'
            elif r.get('liquid') or r.get('fluid'):reason='fluid_or_default_waterlogged'
            elif any('hardness'in s or 'requiresTool'in s for s in r['states'].values()):reason='state_override'
            else:reason=None
            if reason: omitted[k]=reason
            else: result[k]=[h,correct]
        for k,row in sorted(items.items()):
            c=row['components']
            if 'minecraft:tool' not in c:
                # The remaining known defaults are safe at bare-hand speed
                # only while they have no default mining-relevant attribute.
                # Preserve the generated schema; fail on a new attribute.
                require(all(x['type'] in (
                    'minecraft:armor','minecraft:armor_toughness',
                    'minecraft:waypoint_transmit_range','minecraft:attack_speed',
                    'minecraft:attack_damage','minecraft:knockback_resistance'
                ) for x in c.get('minecraft:attribute_modifiers',[])),
                    'unknown non-tool attribute '+k)
                continue
            if k not in gt:
                excluded_tools.append(k)
                continue
            t,f=k.removeprefix('minecraft:').split('_',1)
            incorrect=f'minecraft:incorrect_for_{t if t!="golden" else "gold"}_tool'
            mineable=f'minecraft:mineable/{f}'
            raw=c['minecraft:tool']
            defaults={'default_mining_speed':1,'damage_per_block':1,'can_destroy_blocks_in_creative':True}
            require(set(raw)<= {'rules',*defaults} and 'rules'in raw,'unknown tool field '+k)
            normalized={**defaults,**raw}
            wear=c.get('minecraft:max_damage',0)
            require(gt[k]==(wear,normalized),'independent Go tool mismatch '+k)
            require(wear>1 and c.get('minecraft:max_stack_size')==1 and c.get('minecraft:damage',0)==0
                    and c.get('minecraft:enchantments')=={},'unsupported tool stack '+k)
            require(all(x['type'] in ('minecraft:attack_speed','minecraft:attack_damage') for x in c.get('minecraft:attribute_modifiers',[])),
                    'unknown speed modifier '+k)
            rules=normalized['rules']
            require(normalized['default_mining_speed']==1 and normalized['damage_per_block']==1
                and normalized['can_destroy_blocks_in_creative'] is True and len(rules)==2
                and rules[0]=={'blocks':'#'+incorrect,'correct_for_drops':False}
                and rules[1]=={'blocks':'#'+mineable,'correct_for_drops':True,'speed':rules[1].get('speed')}
                and type(rules[1]['speed']) in (int,float) and 1<rules[1]['speed']<=12,'unknown ordinary rule '+k)
            tools[k]={'family':f,'tier':t,'mineable':mineable,'incorrect':incorrect,
                      'speed':rules[1]['speed'],'max_damage':wear,'wear':normalized['damage_per_block']}
        require(set(tools)==set(gt) and len(excluded_tools)==10 and len(items)-len(tools)-len(excluded_tools)==1648,'tool coverage changed')
        # Follow precisely the declared tag closure, not unrelated source files.
        closure=set()
        def visit(tag):
            if tag in closure:return
            require(tag in tags,'missing mining tag '+tag)
            closure.add(tag)
            for x in tags[tag]['values']:
                if isinstance(x,str) and x.startswith('#'):visit(x[1:])
        for tag in TAG_NAMES:visit(tag)
        paths={'data/minecraft/tags/block/'+t.removeprefix('minecraft:')+'.json':t for t in closure}
        require(not git('status','--porcelain','--',*sorted(paths)).strip(),'modified mining tag source')
        mc_tags={t:json.loads((reference/p).read_bytes(),object_pairs_hook=unique) for p,t in paths.items()}
        tag_counts={}
        for tag in sorted(closure):
            left=resolve(mc_tags,tag,set(blocks))
            right=resolve(tags,tag,set(blocks))
            require(left==right,'tag divergence '+tag)
            tag_counts[tag]=len(left)
    return {'version':'26.4','provenance':{'minestom':INPUT_SHA[0],
             'go_revision':GO_COMMIT,'go_hardness':GO_HARDNESS_SHA,'go_items':INPUT_SHA[1],'mcmeta':MCMETA},
            'checked_blocks':len(gh),'checked_tool_rules':len(gt),'checked_tags':tag_counts,
            'excluded_tools':excluded_tools,'excluded_blocks':omitted,'blocks':result,'tools':tools}

def encode(facts):
    return (json.dumps(facts,sort_keys=True,separators=(',',':'),allow_nan=False)+'\n').encode()

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('jar','hardness','go_items','mcmeta','output'):p.add_argument(n,type=Path)
    p.add_argument('--check',action='store_true')
    a=p.parse_args()
    facts=build(a.jar,a.hardness,a.go_items,a.mcmeta); payload=encode(facts)
    if a.check:require(a.output.read_bytes()==payload,'generated facts differ')
    else:a.output.write_bytes(payload)
    from collections import Counter
    print(json.dumps({'checked_blocks':facts['checked_blocks'],'admitted_blocks':len(facts['blocks']),
        'excluded_blocks':dict(Counter(facts['excluded_blocks'].values())),
        'tool_rules':facts['checked_tool_rules'],'excluded_tools':len(facts['excluded_tools']),
        'checked_tags':facts['checked_tags']},sort_keys=True))
