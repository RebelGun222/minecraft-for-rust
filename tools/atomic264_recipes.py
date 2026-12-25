"""Compile recipe facts offline; never packages a datapack or Java runtime."""
import argparse
import collections
import hashlib
import json
from pathlib import Path
import re
from atomic264_registry import unique, require

MC_TREE_BYTES = '8b8e879804dff00d045641cb249bf39f394e06bd77e0bae71141d4adcb2d9c72'
GO_RECIPES = 'd4a883571ced34f9ce362beb03a1cc32160b565efe98a261e65666438d143739'
GROUP = {'crafting_shaped':'ShapedRecipes','crafting_shapeless':'ShapelessRecipes',
         'smelting':'SmeltingRecipes','blasting':'BlastingRecipes','smoking':'SmokingRecipes',
         'campfire_cooking':'CampfireRecipes','stonecutting':'StonecuttingRecipes'}
def ref_list(source):
    x = source if isinstance(source, list) else [source]
    require(bool(x) and all(isinstance(k,str) for k in x) and len(x)==len(set(x)), 'invalid ingredient alternatives')
    return sorted(x)
def go_table(text):
    require(text.startswith('// Code generated for Minecraft 26.4 (Protocol 778);'), 'wrong reference')
    groups = dict(re.findall(r'var (\w+) = \[\]\w+\{\n(.*?)\n\}',text,re.S)); rows = {}
    for typ, name in GROUP.items():
        for line in groups[name].splitlines():
            rid = re.search(r'Info\{Name: "([^"]+)"',line)[1]
            result = re.search(r', Result: "([^"]+)"',line)[1]
            ct = re.search(r', Count: (\d+)',line)
            # Ignore UI display group/order; cards aren't mechanics. Validate all ingredient slots.
            if typ.startswith('crafting'):
                seq = re.search(r'(?:Cells|Ingredients): \[\]Ingredient\{(.*?)\}, Result:',line)[1]
                parts = re.findall(r'Ingredient\{([^{}]+)\}|(nil)',seq)
                require(', '.join('nil' if n else 'Ingredient{'+v+'}' for v,n in parts)==seq, 'unknown Go slots')
                choices=[None if n else sorted(re.findall('"([^"]+)"',v)) for v,n in parts]
                size = tuple(map(int,re.search(r'Width: (\d+), Height: (\d+)',line).groups())) if typ=='crafting_shaped' else None
                if size is None: choices.sort()
                values=(size,choices)
            else:
                token=re.search(r', Ingredient: Ingredient\{([^}]+)\}',line)[1]
                choices=sorted(re.findall('"([^"]+)"',token))
                duration=re.search(r', CookingTime: (\d+)',line); xp=re.search(r', Experience: ([0-9.]+)',line)
                values=(choices,int(duration[1]) if duration else None,float(xp[1]) if xp else None)
            require(rid not in rows,'duplicate '+rid)
            rows[rid]=(typ,result,int(ct[1]) if ct else 1,values,', Components:' in line)
    return rows
def occupied_shape(cells, width, height):
    # Runtime layout (VoxelCraft af4618... src/datapack/recipes.rs, Shape::Shaped
    # parser + matches_grid). Preserve the raw matrix for the independent Go comparison.
    occupied=[(i%width,i//width) for i,c in enumerate(cells) if c is not None]
    require(bool(occupied), 'empty shape')
    x0=min(x for x,y in occupied); x1=max(x for x,y in occupied)
    y0=min(y for x,y in occupied); y1=max(y for x,y in occupied)
    return [cells[y*width+x0:y*width+x1+1] for y in range(y0,y1+1)]
def build(root, gofile, registry):
    reg=json.loads(registry.read_bytes(),object_pairs_hook=unique)
    require(reg['version'][:3]==['26.4',778,5136], 'wrong registry')
    keys=[r[0] for r in reg['items']]; ids={k:i for i,k in enumerate(keys)}
    g=gofile.read_bytes(); require(hashlib.sha256(g).hexdigest()==GO_RECIPES,'reference hash')
    g=go_table(g.decode()); h=hashlib.sha256()
    out={}; index={}; todo={}; used_tags=set(); verified=set()
    for path in sorted(root.rglob('*.json')):
        raw=path.read_bytes(); rel=path.relative_to(root).as_posix()
        h.update(rel.encode()+b'\0'+hashlib.sha256(raw).digest())
        d=json.loads(raw,object_pairs_hook=unique); rid='minecraft:'+rel.removesuffix('.json')
        require(rid not in index,'duplicate recipe'); typ=d['type'].removeprefix('minecraft:')
        index[rid]=typ
        if typ not in GROUP: todo[rid]='specialized'; continue
        result=d['result']; target=result['id']; n=result.get('count',1)
        require(target in ids and target!=keys[0] and 1<=n<=reg['items'][ids[target]][1],'bad output')
        rule={'result':{'item':target,'count':n}}; ingredients=[]
        if typ=='crafting_shaped':
            matrix=d['pattern']; width=len(matrix[0]); height=len(matrix)
            require(1<=width<=3 and 1<=height<=3 and all(len(row)==width for row in matrix), 'invalid shape')
            cells=[None if k==' ' else ref_list(d['key'][k]) for row in matrix for k in row]
            require(set(''.join(matrix))-{' '}==set(d['key']), 'unused ingredient')
            values=((width,height),cells); ingredients=[c for c in cells if c is not None]
            shape=occupied_shape(cells,width,height)
            rule.update(kind='shaped', station='workbench' if max(len(shape),len(shape[0]))>2 else 'hand_or_workbench',
                        mirror=True,shape=shape)
        elif typ=='crafting_shapeless':
            ingredients=sorted(ref_list(k) for k in d['ingredients']); values=(None,ingredients)
            require(1<=len(ingredients)<=9,'bad shapeless size')
            rule.update(kind='shapeless',station='workbench' if len(ingredients)>4 else 'hand_or_workbench',ingredients=ingredients)
        else:
            c=ref_list(d['ingredient']); duration=d.get('cookingtime');xp=d.get('experience')
            ingredients=[c];values=(c,duration,xp)
            rule.update(kind='processing',station=typ,ingredient=c)
            if typ!='stonecutting':
                require(type(duration)==int and duration>0 and isinstance(xp,(int,float)) and xp>=0,'missing cooking params')
                rule.update(ticks=duration,experience=xp)
        observed=(typ,target,n,values,'components' in result)
        require(observed==g.get(rid), 'independent 26.4 representations disagree: '+rid)
        verified.add(rid)
        for group in ingredients:
            for k in group:
                if k.startswith('#'):
                    require(k[1:] in reg['item_tags'],'unknown tag: '+k); used_tags.add(k[1:])
                else: require(k in ids and ids[k]!=0,'unknown ingredient: '+k)
        if 'components' in result:
            todo[rid]='output_components'; continue
        require(set(result)<={'id','count'},'unhandled output fields')
        if typ.startswith('crafting'):
            members=set()
            for group in ingredients:
                for k in group:
                    members.update(reg['item_tags'][k[1:]] if k.startswith('#') else [ids[k]])
            rule['remainders']={keys[j]:{'item':keys[reg['items'][j][3]],'count':1} for j in sorted(members) if reg['items'][j][3] is not None}
        out[rid]=rule
    require(h.hexdigest()==MC_TREE_BYTES and verified==set(g),'wrong or incomplete recipe snapshot')
    # Stable generated tables never package source JSON, textures, models or asset files.
    rules={'schema':1,'target':'26.4','provenance':'Atomic factual projection: mcmeta 71611968 and go-mclib 37050822',
           'items':keys[1:], 'item_tags':{k:[keys[i] for i in reg['item_tags'][k]] for k in sorted(used_tags)},'enchantment_tags':{},'loot':{},'recipes':out}
    return rules,{'version':'26.4','all':index,'pending':todo}
def dump(d,p):
    fmt=lambda v:json.dumps(v,ensure_ascii=True,separators=(',',':'),sort_keys=True)
    # Multiple lines for meaningful Git diffs without repeating large source objects.
    fields=[]
    for k,v in sorted(d.items()):
        s=('{\n'+',\n'.join(fmt(key)+':'+fmt(val) for key,val in sorted(v.items()))+'\n}') if isinstance(v,dict) and len(v)>20 else fmt(v)
        fields.append(fmt(k)+':'+s)
    p.write_bytes(('{\n'+',\n'.join(fields)+'\n}\n').encode())
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for n in ('root','go','registry','output','index'): a.add_argument(n,type=Path)
    p=a.parse_args(); rules,ix=build(p.root,p.go,p.registry); dump(rules,p.output); dump(ix,p.index)
    print(len(ix['all']),dict(collections.Counter(ix['pending'].values())),len(rules['recipes']))
