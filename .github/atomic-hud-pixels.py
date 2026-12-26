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
