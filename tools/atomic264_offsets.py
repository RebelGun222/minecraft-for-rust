"""Compile the small coordinate-dependent part of the MIT 26.4 box tables.
No textures, executables, sounds, or hidden world information are consumed.
"""
from pathlib import Path
import hashlib, json, re, sys, zipfile
from atomic264_registry import INPUT_SHA, require, unique
from atomic264_shapes import GO_SHAPE, NUMBER, shape_tables, table

def build(jar, shape):
    require(hashlib.sha256(jar.read_bytes()).hexdigest()==INPUT_SHA[0], 'minestom pin')
    require(hashlib.sha256(shape.read_bytes()).hexdigest()==GO_SHAPE,'go pin')
    with zipfile.ZipFile(jar) as z: raw=json.loads(z.read('net/minestom/data/block.json'),object_pairs_hook=unique)
    go=shape.read_text(); boxes, _, outline=shape_tables(go)
    modes={int(b):(int(k),float(h),float(v)) for b,k,h,v in re.findall(r'(?m)^\s*(\d+):\s+\{kind: (\d+), maxHorizontal: ('+NUMBER+'), maxVertical: ('+NUMBER+r')\},',table(go,'blockOffsets'))}
    sb={s['stateId']:b['id'] for b in raw.values() for s in b['states'].values()}
    choose={int(s) for s in re.findall(r'(?m)^\s*(\d+):',table(go,'outlineOffsetStates'))}
    collision={int(s):int(i) for s,i in re.findall(r'(?m)^\s*(\d+):\s+(\d+),',table(go,'collisionBaseByState'))}
    require(len(choose)==110 and len(collision)==52 and set(collision)<=choose,'dynamic sets')
    palette={}; rows=[]
    for state in sorted(choose):
        kind,h,v=modes[sb[state]]
        def intern(idx): return palette.setdefault(boxes[idx],len(palette))
        rows.append([state,kind,h,v,intern(outline[state]),intern(collision[state]) if state in collision else None])
    return {'version':'26.4','boxes':list(palette),'rows':rows}

if __name__=='__main__':
    jar,shp,out=map(Path,sys.argv[1:]);data=build(jar,shp);out.write_bytes((json.dumps(data,sort_keys=True,separators=(',',':'))+'\n').encode())
