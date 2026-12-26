"""Repack the two supplied, original Atomic source ZIPs verbatim per sprite. No painting, network or executing archived scripts."""
import hashlib,io,json,pathlib,sys,zipfile
from PIL import Image
base=pathlib.Path(__file__).resolve().parents[2];dest=base/'atomic-client/assets/hud/hybrid'
inputs=[(sys.argv[1],'8bace6d12da67c8bd2ec5f621ca9851fd5eb97d51a2a4e7b021a4ccb2c61c74c','variants/B-obsidian/'),(sys.argv[2],'e607b54e78966770f23c3cda48517537827dd8095fe1c61054e31c09f1a4a7b2','')]
bags=[]
for f,d,prefix in inputs:
 assert hashlib.sha256(pathlib.Path(f).read_bytes()).hexdigest()==d
 a=zipfile.ZipFile(f);bags.append((a,prefix))
squares={'hotbar_frame','slot_idle','slot_active','slot_hover','selection','offhand'}
rects=json.loads(bags[1][0].read('index.json'))['rects'];assert len(rects)==67
atlas=Image.new('RGBA',(512,256));srcs={};files={}
for k,(x,y,w,h) in rects.items():
 which=0 if k in squares else 1;a,pre=bags[which];raw=a.read(pre+'sprites/'+k+'.png');img=Image.open(io.BytesIO(raw)).convert('RGBA');assert img.size==(w,h)
 atlas.paste(img,(x,y));files[k]=raw;srcs[k]={'source':'B2' if which==0 else 'B3','sha256_rgba':hashlib.sha256(img.tobytes()).hexdigest(),'rect':[x,y,w,h]}
dest.mkdir(parents=True,exist_ok=True);atlas.save(dest/'atlas.png',compress_level=9)
manifest={'title':'Atomic HUD: Lunar Obsidian B2 frame / B3 detail','atlas_rgba_sha256':hashlib.sha256(atlas.tobytes()).hexdigest(),'tiles':srcs}
(dest/'index.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n')
if len(sys.argv)>3:
 with zipfile.ZipFile(sys.argv[3],'w',zipfile.ZIP_DEFLATED) as z:
  for k in sorted(files):z.writestr('sprites/'+k+'.png',files[k])
  for k in ['atlas.png','index.json']:z.write(dest/k,k)
print(len(rects),len(squares),manifest['atlas_rgba_sha256'])
