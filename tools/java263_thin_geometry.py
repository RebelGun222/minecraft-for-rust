"""Original disposable check of 26.3 static pane, fence and gate channels on the sixteenth lattice."""
import argparse
from collections import Counter
from functools import lru_cache
import json
import sys
from pathlib import Path
from java263_catalog import packed,read_json,build_catalog,state_key,require

SIDES=('north','east','south','west')
FIELDS=('selection','collision','occlusion','visual','interaction')
FAMILIES={'_fence':'fence','_fence_gate':'gate','_wall':'wall','_pane':'pane','_bars':'bars'}
MATERIALS={'fence':14,'gate':13,'wall':32,'pane':17,'bars':9}
STATES={'fence':448,'gate':416,'wall':10368,'pane':544,'bars':288}
DISTINCT={'fence':16,'gate':16,'wall':162,'pane':16,'bars':16}
TARGET={'version':'26.3','edition':'java','protocol':777,'world_version':5023}

def center(lo,hi,h):
    return (lo,0,lo,hi,h,hi)

def side(direction,inside_lo,inside_hi,arm_lo,arm_hi,lo,hi):
    return {'north':(arm_lo,lo,0,arm_hi,hi,inside_lo),
            'south':(arm_lo,lo,inside_hi,arm_hi,hi,16),
            'west':(0,lo,arm_lo,inside_lo,hi,arm_hi),
            'east':(inside_hi,lo,arm_lo,16,hi,arm_hi)}[direction]

def post(p,lo,hi,height):
    return (center(lo,hi,height),)+tuple(side(d,lo,hi,lo,hi,0,height) for d in SIDES if p[d]=='true')

def expected(family,p):
    if family in ('_pane','_bars'):
        c=post(p,7,9,16)
        return (c,c,(),(),())
    if family=='_fence':
        s=post(p,6,10,16)
        c=post(p,6,10,24)
        o=(center(6,10,16),)+tuple(side(d,6,10,7,9,6,15) for d in SIDES if p[d]=='true')
        return (s,c,o,s,())
    if family=='_wall':
        up=p['up']=='true'
        a={d:p[d] for d in SIDES if p[d]!='none'}
        if not up and not a: return ((),(),(),(),())
        require(all(v in ('low','tall') for v in a.values()),'unknown wall arm height')
        lo,hi=(4,12) if up else (5,11)
        h={d:14 if v=='low' else 16 for d,v in a.items()}
        s=(center(lo,hi,16 if up else max(h.values())),)+tuple(side(d,lo,hi,5,11,0,n) for d,n in h.items())
        c=(center(lo,hi,24),)+tuple(side(d,lo,hi,5,11,0,24) for d in h)
        return (s,c,s,c,())
    require(family=='_fence_gate','invalid shape family')
    ylo,yhi=(2,13) if p['in_wall']=='true' else (5,16)
    swap=p['facing'] in ('east','west')
    require(p['facing'] in SIDES,'invalid gate direction')
    def rotate(b): return (b[2],b[1],b[0],b[5],b[4],b[3]) if swap else b
    s=(rotate((0,0,6,16,yhi,10)),)
    c=(rotate((0,0,6,16,24,10)),) if p['open']=='false' else ()
    o=tuple(rotate((lo,ylo,7,hi,yhi,9)) for lo,hi in ((0,2),(14,16)))
    return (s,c,o,c,())

def integer(box):
    scaled=tuple(v*16 for v in box)
    require(len(scaled)==6 and all(0<=v<=24 and int(v)==v for v in scaled),'geometry is not on the sixteenth lattice')
    require(all(scaled[i] < scaled[i+3] and scaled[i+3]<=(24 if i==1 else 16) for i in range(3)),'invalid static thin shape bounds')
    return tuple(map(int,scaled))

@lru_cache(maxsize=1024)
def volume(boxes):
    v=0
    for a,b,c,d,e,f in boxes:
        row=((1<<(d-a))-1)<<a
        for y in range(b,e):
            for z in range(c,f):
                v|=row<<(y*256+z*16)
    return v

def schema(family):
    if family=='gate': return {d:('false','true') for d in ('in_wall','powered','open')}|{'facing':SIDES}
    sides={d:('false','true') for d in SIDES+('waterlogged',)}
    if family=='wall':
        sides|={d:('none','low','tall') for d in SIDES}
        sides['up']=('false','true')
    return sides


def audit(cat, materials=MATERIALS, states=STATES, distinct=DISTINCT):
    require(cat['target']==TARGET and not cat['differences'],'wrong target or disputed catalog projection')
    blocks={}
    per=Counter()
    for b in cat['blocks']:
        family=next((f for suffix,f in FAMILIES.items() if b['key'].endswith(suffix)),None)
        if family is None: continue
        require(b['key'] not in blocks,'duplicate static thin material')
        domains=schema(family)
        require(domains.keys()==b['properties'].keys()
                and all(set(b['properties'][d])==set(vals) for d,vals in domains.items()),'wrong property domains')
        blocks[b['key']]=family
        per[family]+=1
    require(per==materials,'wrong material coverage')

    counts=Counter()
    seen=set()
    rows={}
    for row in cat['block_states']:
        family=blocks.get(row['block'])
        if family is None: continue
        suffix=next(k for k,v in FAMILIES.items() if family==v)
        props=row['properties']
        domains=schema(family)
        require(row['key']==state_key(row['block'],props) and row['key'] not in seen,'duplicate or invalid state key')
        require(props.keys()==domains.keys() and all(v in domains[d] for d,v in props.items()),'invalid properties for shape state')
        seen.add(row['key'])
        geometry=cat['state_geometry'].get(row['key'])
        require(isinstance(geometry,dict),'missing thin shape geometry')
        queried=expected(suffix,props)
        observations=[]
        for f,e in zip(FIELDS,queried,strict=True):
            a=tuple(integer(b) for b in geometry[f])
            require(volume(a)==volume(e),f'unexpected {f} shape: {row["key"]}')
            observations.append(a)
        shape_props=tuple(sorted((d,v) for d,v in props.items() if d not in ('waterlogged','powered')))
        k=(family,shape_props)
        if k not in rows:
            rows[k]=observations
        else:
            require(all(volume(a)==volume(b) for a,b in zip(rows[k],observations,strict=True)),
                    'shape state disagrees across equivalent properties; cannot compact')
        counts[family]+=1
    require(counts==states,'wrong static state coverage')
    require(seen=={k for k in cat['state_geometry'] if k.partition('[')[0] in blocks},'unlisted static thin shape geometry')
    require(Counter(f for f,_ in rows)==distinct,'wrong unique state coverage')
    return {'schema':'atomic_thin_static_reference_v1','version':'26.3','materials':materials,'states':states,'distinct':distinct,
            'samples':[{'family':f,'properties':dict(p),'channels':rows[(f,p)]} for f,p in sorted(rows)]}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source-dir',required=True,type=Path)
    parser.add_argument('--output',required=True,type=Path,help='NEW file outside repository')
    a=parser.parse_args()
    tool=Path(__file__).resolve().parent
    app=tool.parent
    assets=app/'atomic-client/assets'
    try:
        require(not a.output.resolve().is_relative_to(app) and not a.output.is_symlink(),'vectors must stay outside the project')
        cat=build_catalog(packed(a.source_dir, read_json((tool/'java263_sources.json').read_bytes())),
                          read_json((tool/'java263_art.json').read_bytes()),
                          read_json((assets/'catalog-v1.json').read_bytes()),{p.stem for p in (assets/'tiles').glob('*.png')})
        out=audit(cat)
        with a.output.open('x',encoding='utf-8',newline='\n') as f:
            json.dump(out,f,sort_keys=True,allow_nan=False,separators=(',',':'))
            f.write('\n')
        print(out['materials'],out['states'],len(out['samples']),'compacted cases;',sum(out['states'].values())*len(FIELDS),
              'exact static channel unions; no contextual behavior')
    except (OSError,ValueError,TypeError,KeyError) as e:
        print(f'thin-block geometry rejected: {e}',file=sys.stderr)
        return 2
    return 0


if __name__=='__main__':
    sys.exit(main())
