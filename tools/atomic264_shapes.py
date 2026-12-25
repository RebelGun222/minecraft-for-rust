"""Static bounded geometry and block facts. Coordinates are factual AABBs, not meshes/artwork."""
import argparse, functools, hashlib, json, math, re, zipfile
from pathlib import Path
from atomic264_registry import unique, require, INPUT_SHA
TRACK=('shape','collisionShape','interactionShape','occlusionShape','visualShape')
GO_SHAPE='b833c2a9d68c29096a5aaeca77c63e0b1a878e6844a4424194db068acfc15e03'
GO_HARD='603e019b63e06a7bc0d6a2097a914609c451764ae568f8345e630625f6ce9c5d'
NUMBER=r'[-+]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][-+]?[0-9]+)?'
AABB=re.compile(r'AABB\[('+NUMBER+'), ('+NUMBER+'), ('+NUMBER+r')\] -> \[('+NUMBER+'), ('+NUMBER+'), ('+NUMBER+r')\]')
GOBOX=re.compile(r'\{MinX: ('+NUMBER+'), MinY: ('+NUMBER+'), MinZ: ('+NUMBER+'), MaxX: ('+NUMBER+'), MaxY: ('+NUMBER+'), MaxZ: ('+NUMBER+r')\}')
def box(values):
    b=tuple(map(float,values));require(len(b)==6 and all(math.isfinite(v) for v in b) and all(b[i]<b[i+3] for i in range(3)),'nonfinite or degenerate box')
    return b
def parse_boxes(s,go=False):
    if s==('{}' if go else '[]'):return ()
    require(s[:1]+s[-1:]==('{}' if go else '[]'),'bad list')
    rx=GOBOX if go else AABB;matches=list(rx.finditer(s[1:-1]))
    require(bool(matches) and ', '.join(m[0] for m in matches)==s[1:-1],'unparsed coordinate')
    return tuple(sorted(box(m.groups()) for m in matches))
def table(s,k):
    return re.search(r'^var '+k+r' = [^\n]+?\{\n(.*?)^\}',s,re.M|re.S)[1]
def shape_tables(g):
    shapes=[parse_boxes(line.strip().removesuffix(','),True) for line in table(g,'shapes').splitlines()]
    def ints(k):
        x=table(g,k);require(re.fullmatch(r'[0-9,\s]+',x) is not None,'unknown Go syntax')
        a=list(map(int,re.findall(r'\d+',x)));require(len(a)==37840 and max(a)<len(shapes),'incomplete Go shape index')
        return a
    return shapes,ints('shapeByState'),ints('outlineByState')
def build(jar,shape_path,hard_path):
    refs=[]
    for p,w in [(jar,INPUT_SHA[0]),(shape_path,GO_SHAPE),(hard_path,GO_HARD)]:
        raw=p.read_bytes();require(hashlib.sha256(raw).hexdigest()==w,'locked source bytes disagree');refs.append(raw)
    with zipfile.ZipFile(jar) as z: blocks=json.loads(z.read('net/minestom/data/block.json'),object_pairs_hook=unique)
    go=refs[1].decode(); hard=refs[2].decode()
    require(all(x.startswith('// Code generated for Minecraft 26.4 (Protocol 778);') for x in (go,hard)),'version')
    shapes_g,coll_g,sel_g=shape_tables(go)
    go_hard={k:float(v) for k,v in re.findall(r'"([^"]+)":\s*('+NUMBER+r'),',table(hard,'blockHardness'))}
    go_tool=set(re.findall(r'"([^"]+)":\s*true,',table(hard,'blockRequiresCorrectTool')))
    require(set(go_hard)==set(blocks) and not(go_tool-set(blocks)),'reference key mismatch')
    outline_off=set(map(int,re.findall(r'^\s*(\d+):',table(go,'outlineOffsetStates'),re.M)))
    coll_off=set(map(int,re.findall(r'^\s*(\d+):',table(go,'collisionBaseByState'),re.M)))
    block_off=set(map(int,re.findall(r'^\s*(\d+):',table(go,'blockOffsets'),re.M)))
    boxes={};patterns={};states=[None]*37840;props=[];bad=[[],[]];errors=[]
    facts=functools.lru_cache(maxsize=None)(parse_boxes)
    for key,b in sorted(blocks.items(),key=lambda kv:kv[1]['id']):
        hardness=b['hardness'];tool=b['requiresTool']
        if (go_hard[key],key in go_tool)!=(hardness,tool):errors.append(key)
        props.append([hardness,b['explosionResistance'],b['friction'],tool,b.get('correspondingItem'),b['id'] in block_off])
        for _,s in b['states'].items():
            sid=s['stateId']; require(states[sid] is None,'overlap')
            v=[facts(s.get(k,b[k])) for k in TRACK]
            ids=[boxes.setdefault(x,len(boxes)) for x in v]
            cmp=0
            for i,(ref,observed) in enumerate([(shapes_g[sel_g[sid]],v[0]),(shapes_g[coll_g[sid]],v[1])]):
                if ref==observed:cmp|=1<<i
                else:bad[i].append(sid)
            if sid in outline_off:cmp|=4
            if sid in coll_off:cmp|=8
            p=tuple(ids+[cmp]);states[sid]=patterns.setdefault(p,len(patterns))
    require(None not in states and len(props)==1311,'incomplete facts')
    runs=[]
    for i,pat in enumerate(states):
        if i and pat==states[i-1]:runs[-1][0]=i+1
        else:runs.append([i+1,pat])
    # Exact per-box equality after sorting, no epsilon or geometrical union inference.
    return {'version':'26.4','boxes':list(boxes),'patterns':list(patterns),'end_runs':runs,'blocks':props,
            'hardness_or_tool_disagreements':errors,'disagreements':[len(v) for v in bad],
            'first_disagreements':[v[:10] for v in bad]}
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    for n in ('jar','shapes','hardness','output'):a.add_argument(n,type=Path)
    p=a.parse_args();d=build(p.jar,p.shapes,p.hardness)
    # Each record is diffable, including large run arrays.
    fields=[]
    for k,v in sorted(d.items()):
        s=json.dumps(v,separators=(',',':'))
        if isinstance(v,list) and len(v)>20:s='[\n'+',\n'.join(json.dumps(q,separators=(',',':')) for q in v)+'\n]'
        fields.append(json.dumps(k)+':'+s)
    p.output.write_bytes(('{\n'+',\n'.join(fields)+'\n}\n').encode())
    print({k:len(d[k]) for k in ('boxes','patterns','end_runs','blocks')},d['disagreements'],d['first_disagreements'],d['hardness_or_tool_disagreements'][:15])
