"""Actual captured native seed-2 windows. No assertions on video encoder or generated mocks."""
from pathlib import Path
from PIL import Image,ImageDraw
import json,sys
root=Path(sys.argv[1]);names=('A','B','C','B-profile')
cases=('witness-2-view-Eyes','witness-2-held-planks','witness-2-view-Follow','witness-2-view-Front','witness-2-empty-again')
canvas=Image.new('RGB',(1400,5*253),(21,24,31));d=ImageDraw.Draw(canvas);res={}
for i,n in enumerate(names):
 folder=root/n;profile=json.loads((folder/'profile-linked.json').read_text());route=json.loads((folder/'survival-2-route.json').read_text())
 assert route['physical_oak_to_planks'] and route['removed']>=1
 notes=route['avatar_observations'];expected={'A':'Integration','B':'Donor','C':'Authored','B-profile':'Donor'}[n]
 kind={'A':'old-glove','B':'original-human','C':'old-glove','B-profile':'profile'}[n]
 for v in ['Eyes','Follow','Front']:
  assert any(f'{expected} {v} ' in l and l.endswith('skin='+kind) for l in notes),(n,notes)
 assert any(f'{expected} Eyes first=true held=true' in l for l in notes),notes
 for j,case in enumerate(cases):
  im=Image.open(folder/(case+'.png')).convert('RGB')
  x,y=im.size;assert x>=800 and y>=500
  thumb=im.resize((350,238));canvas.paste(thumb,(350*i,253*j+15));d.text((350*i+5,253*j+2),f'{n}: {case}',fill='white')
  # Compare uncluttered bottom right; no hotbar, text or central world.
  roi=im.crop((int(x*.72),int(y*.65),int(x*.96),int(y*.94)))
  pixels=list(roi.getdata())
  pale=sum(1 for r,g,b in pixels if r>110 and r>1.35*g and g>1.12*b and b>34)
  profile_red=sum(1 for r,g,b in pixels if r>130 and r>2.0*g and r>2.0*b and 20<g<100)
  res[f'{n}/{case}']={'warm_pixels':pale,'profile_red_pixels':profile_red,'size':list(im.size)}
# Retain pixel counts even when an unexpectedly obstructed screenshot fails, so no
# hidden assumptions about color metrics or renderer output.
canvas.save(root/'native-skin-comparison.jpg',quality=92)
(root/'skin-native-results.json').write_text(json.dumps(res,indent=2))
print(res,flush=True)
def get(n,c,k):return res[f'{n}/{c}'][k]
assert get('B-profile','witness-2-view-Eyes','profile_red_pixels')>150,'uploaded diagnostic right arm not visibly rendered'
assert get('B-profile','witness-2-empty-again','profile_red_pixels')>150,'skin disappeared on switching back to empty hand'
assert get('B','witness-2-view-Eyes','warm_pixels')>150,'default human bare hand not visibly rendered'
# Unlike A/C, direct donor shows the held standard object, not a permanent robotic glove.
# Pixel counts are supporting observations, not proof of Java item display transform.
