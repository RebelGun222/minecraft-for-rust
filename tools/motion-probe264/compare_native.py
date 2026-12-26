"""Check actual outcomes independently; make a synchronized 3-way SILENT proof reel."""
import json,subprocess,sys,hashlib
from pathlib import Path
from PIL import Image,ImageDraw,ImageStat
out=Path(sys.argv[1]); picks=['Actual_f367835','Donor','Authored']
data=[json.loads((out/p/'frames.json').read_bytes()) for p in picks]; ledger={}
assert len(set(map(len,data)))==1
mov=[]
for i,(a,b,c) in enumerate(zip(*data)):
 for k in ['case','frame','feet','target','action','breaks','pickup']:
  assert a[k]==b[k]==c[k],(k,a,b,c)
 name=a['case']; f=a['frame']
 imgs=[Image.open(out/p/name/f'{f:03}.png').convert('RGB') for p in picks]
 assert all(im.size==(640,360) and max(ImageStat.Stat(im).stddev)>8 for im in imgs)
 # A has no external camera — tell the reviewer, do not fake a matched third-person view.
 canvas=Image.new('RGB',(1280,268),(23,23,32));draw=ImageDraw.Draw(canvas)
 for j,(im,label) in enumerate(zip(imgs,['A  f367835 (old game)','B  direct donor candidate','C  authored candidate'])):
  x=426*j; canvas.paste(im.resize((426,240)),(x,24));draw.text((x+6,4),label,fill='white')
 draw.text((303,252),f'{name} | frame {f:03} | {a["action"]} | break {a["breaks"]} / pickup {a["pickup"]}',fill='white')
 if name in ('view-wall','profile-walk') and not b['first']:draw.text((4,28),'A: no third-person view',fill='white',stroke_width=1,stroke_fill='black')
 mov.append(canvas)
 if f in [0,3,5,7,12,18,24,40]:
  s=out/'keyframes';s.mkdir(exist_ok=True);canvas.save(s/f'{name}-{f:03}.png')
 row=ledger.setdefault(name,{'frames':0,'maximum_breaks':0,'maximum_pickup':0,'first':0,'third':0})
 row['frames']+=1;row['maximum_breaks']=max(a['breaks'],row['maximum_breaks']);row['maximum_pickup']=max(a['pickup'],row['maximum_pickup'])
 row['first' if b['first'] else 'third']+=1
assert ledger['held-dig-switch']['maximum_breaks']==1 and ledger['held-dig-switch']['maximum_pickup']==1
assert ledger['view-wall']['third']>0
assert ledger['bare-hit']['maximum_breaks']==0
assert ledger['profile-walk']['third']>=24 and ledger['profile-walk']['first']>=32
if '--frames-only' in sys.argv[2:]:
 (out/'outcomes.json').write_text(json.dumps(ledger,indent=2));print(ledger);sys.exit(0)
with subprocess.Popen(['ffmpeg','-v','error','-y','-f','rawvideo','-pix_fmt','rgb24','-s','1280x268','-r','40','-i','-','-an','-c:v','libx264','-crf','17','-pix_fmt','yuv420p',str(out/'motion-ABC.mp4')],stdin=subprocess.PIPE) as p:
 for m in mov:p.stdin.write(m.tobytes())
 p.stdin.close();assert p.wait()==0
(out/'outcomes.json').write_text(json.dumps(ledger,indent=2))
print(ledger,hashlib.sha256((out/'motion-ABC.mp4').read_bytes()).hexdigest())
