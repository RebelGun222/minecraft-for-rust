"""Compare opaque ORIGINAL sprite texels against the physical client window. Never manufacture evidence."""
from pathlib import Path
from PIL import Image
import json

def inspect(picpath, mode, planks=False):
    with Image.open(picpath) as img:
        shot=img.convert('RGB')
    if shot.size!=(1000,680): raise AssertionError(('unsupported witness size',shot.size))
    asset=Path(__file__).resolve().parent.parent/'atomic-client/assets/hud/hybrid'
    tiles=json.loads((asset/'index.json').read_text())['tiles']
    with Image.open(asset/'atlas.png') as src:
        atlas=src.convert('RGBA')
    def fraction(name,xy,limit):
        x,y,w,h=tiles[name]['rect']
        tile=atlas.crop((x,y,x+w,y+h))
        texels=[(i,j,tile.getpixel((i,j))[:3]) for i in range(w) for j in range(h) if tile.getpixel((i,j))[3]==255]
        if len(texels)<30: raise AssertionError(('too few opaque texels',name,len(texels)))
        scores=[sum(max(abs(a-b) for a,b in zip(shot.getpixel((xy[0]+i+dx,xy[1]+j+dy)),rgb))<=3 for i,j,rgb in texels) for dx in [-1,0,1] for dy in [-1,0,1]]
        n=max(scores)
        if n/len(texels)<limit: raise AssertionError((picpath.name,name,n,len(texels),'physical window does not show the original art at the intended size/location'))
        return {'matched':n,'tested':len(texels)}
    result={'original-B2-selection':fraction('selection',(318,634),.93),'original-B3-crosshair':fraction('crosshair',(485,325),.93)}
    if mode=='survival': result['B3-survival-XP-track']=fraction('xp_track',(318,624),.95)
    if planks: result['B3-four-crafted-planks']=fraction('count_4',(348,662),.95)
    return result

def read_meters(picpath):
    """Read filled half-points from the native source-coloured interior; transparent empty backs
    depend on the visible terrain. Reject ambiguous classifications instead of guessing them."""
    with Image.open(picpath) as f: shot=f.convert('RGB')
    assert shot.size==(1000,680)
    files=Path(__file__).resolve().parent.parent/'atomic-client/assets/hud/hybrid'
    with Image.open(files/'atlas.png') as f: atlas=f.convert('RGBA')
    index=json.loads((files/'index.json').read_text())['tiles']
    def contents(name):
        x,y,w,h=index[name]['rect'];assert (w,h)==(24,24);return atlas.crop((x,y,x+w,y+h))
    results={}
    for name in ['heart_normal','food']:
        empty,half,on=[contents(name+'_'+k) for k in ['empty','half','full']]
        # Select only original foreground texels which distinguish the three values. Avoid overlap
        # with neighbouring 18px pips at 16px spacing. Use nearest scaling, as in the game.
        samples=[[],[]]
        for j in range(1,17):
            for i in range(2,16):
                # A 24px sprite occupies 18px at GUI scale 2. Samples exactly on a source
                # texel boundary can legally choose either neighbour on different GL drivers;
                # only compare samples whose original texture value is unambiguous on both.
                sx,rx=divmod((2*i+1)*2,3); sy,ry=divmod((2*j+1)*2,3)
                source=[{t.getpixel((sx-dx,sy-dy)) for dx in range(1+(rx==0)) for dy in range(1+(ry==0))} for t in (empty,half,on)]
                if any(len(p)!=1 for p in source):continue
                a,b,c=[next(iter(p)) for p in source]
                if a[3]<180 and c[3]==255:
                    if b==c: samples[0].append((i,j,c[:3]))
                    elif b[3]<180:samples[1].append((i,j,c[:3]))
        assert min(map(len,samples))>=14, (name,'insufficient unambiguous discriminants')
        values=[]
        for n in range(10):
            left=318+n*16 if name=='heart_normal' else 664-n*16
            measures=[]
            for portion in samples:
                score=max(sum(max(abs(u-v) for u,v in zip(shot.getpixel((left+i+dx,604+j+dy)),rgb))<=4 for i,j,rgb in portion)/len(portion) for dx in [-1,0,1] for dy in [-1,0,1])
                if score<.25:measures.append(0)
                elif score>.90:measures.append(1)
                else:raise AssertionError(('ambiguous HUD surface',picpath.name,name,n,score))
            assert measures!=[0,1],('opposite half filled',name,n)
            values.append(sum(measures))
        assert values==sorted(values,reverse=True),('out-of-order survival meter',name,values)
        results[name]=sum(values)
    return results
