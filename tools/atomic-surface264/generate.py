"""Atomic Atelier 26.4: original, repeatable 32px material studies. No external input images."""
from pathlib import Path
import argparse, math, json, hashlib, random
from PIL import Image,ImageDraw
BASE=Path(__file__).resolve().parents[2]; AS=BASE/'atomic-client/assets'; TILE=32
MASON=json.loads((AS/'creative-masonry-26.4.json').read_text())
DYES=dict(black='30313b',blue='45528c',brown='785238',cyan='357777',gray='646973',green='516b40',light_blue='76a8c0',light_gray='b2b4b1',lime='84ac55',magenta='a9508d',orange='c9703d',pink='d38a9a',purple='80558c',red='a84c4a',white='ddd9c9',yellow='d7ad50')
WOODS=dict(oak='a78354',spruce='735740',birch='d9bd8f',jungle='a26a43',acacia='b96a48',cherry='cc9496',dark_oak='5d4944',pale_oak='bcb9a6',mangrove='8c4949',poplar='c9ac71',bamboo='aa9d54',crimson='74435b',warped='397979')
ROCK=dict(granite='a07a6c',diorite='c7c7bd',andesite='777e80',brick='ab624b',mud_bricks='8c7358',nether_bricks='663748',red_nether_bricks='8b4340',end_stone='c4c08e',blackstone='555464',tuff='798778',sulfur='bda54d',cinnabar='a34f49',calcite='c9cebf',deepslate='606774',stone='929698',cobblestone='898e8c')
def col(h): return tuple(bytes.fromhex(h))
def tone(c,l, cool=0):
 return tuple(max(0,min(255,round(a+l*b+cool*t))) for a,b,t in zip(c,(1.02,1,.91),(-.58,.12,.8)))
def blend(a,b,t):return tuple(round(x*(1-t)+y*t) for x,y in zip(a,b))
def seed(k):return int.from_bytes(hashlib.sha256(k.encode()).digest()[:8],'little')
def noise(n,r):
 p=[r.uniform(-1,1) for _ in range(n*n)]
 def get(x,y):
  x=x*n/32;y=y*n/32; i=int(math.floor(x));j=int(math.floor(y));a=x-i;b=y-j;a=a*a*(3-2*a);b=b*b*(3-2*b)
  at=lambda dx,dy:p[((j+dy)%n)*n+(i+dx)%n]
  return (at(0,0)*(1-a)+at(1,0)*a)*(1-b)+(at(0,1)*(1-a)+at(1,1)*a)*b
 return get
def build(k):
 r=random.Random(seed(k)); n=noise(4,r); v=noise(8,r); s=noise(16,r); fine=noise(32,r); pi=math.pi; tau=2*pi
 def paint(fun): return Image.frombytes('RGB',(32,32),bytes(c for y in range(32) for x in range(32) for c in fun(x,y)))
 def lit(base,x,y,amp=7):return tone(base,n(x,y)*amp+v(x,y)*amp*.56+s(x,y)*2+fine(x,y)*2,-n(x,y)*amp*.3)
 def ground(x,y):
  a=n(x,y);b=v(x,y); d=blend(col('6f513e'),col('896646'),.48+.38*a)
  p=b+0.38*s(x,y); inset=(-10 if .61<p<.80 else (12 if p>=.8 else 0))
  return tone(d,9*a+7*b+3*s(x,y)+inset,-a*2)
 def grass(x,y):
  a=n(x,y); b=v(x,y); d=blend(col('5e7b49'),col('778c53'),.49+.30*a)
  blade=s(x,y+1)*.65+v(x+y*.17,y)*.35
  return tone(d,a*3.4+b*4+max(0,blade-.18)*15+fine(x,y)*1.6)
 def wood(base,mode='board'):
  def pixel(x,y):
   if mode=='bark':
    x,y=y,x; y+=int(1.7*n(x,y)); line=(y+1.6*math.sin(tau*x/32)+.8*v(x,y))%8
    cut=-21 if line<.85 else (8 if line<1.8 else 0); vein=math.cos(tau*(y*.21+n(x,y)*.3))*5
    return tone(base,cut+vein+n(x,y)*12+3*s(x,y),2*n(x,y))
   if mode=='end':
    radial=math.hypot((x-13)*.92,y-18)+1.4*n(x,y); band=(radial%4.5)
    return tone(base,(-16 if band<.95 else 5 if band<1.8 else 0)+n(x,y)*9+s(x,y)*2)
   row=y//8; shift=[7,23,2,18][row]; mort=(x-shift)%32
   seam= -23 if (y%8==7 or mort==0) else (9 if y%8==0 else 0)
   knot=math.hypot(((x+2*row+8)%32-16)*.54,(y%8-4)*1.3)
   grain=math.cos(tau*(y*.27+.20*math.sin(tau*x/32)+.21*math.exp(-knot*.35)))*4.5
   return tone(base,seam+grain+n(x,y)*7+v(x,y)*3-(9 if row%3==1 and 2.4<knot<3.1 else 0))
  return paint(pixel)
 def rock(base,style):
  points=[((i+r.uniform(.12,.87))*8,(j+r.uniform(.15,.83))*8,r.uniform(-1,1)) for j in range(4) for i in range(4)]
  def pix(x,y):
   a=n(x,y);b=v(x,y); c=s(x,y);f=fine(x,y);light=0; grain=a*10+b*6+c*3
   if 'brick' in style or 'tiles' in style or style=='masonry':
    span=8 if 'tile' in style else 16
    yy=y%8; xx=(x+(y//8%2)*span//2)%span
    light=-23 if yy==7 or xx==span-1 else (9 if yy==0 or xx==0 else 0); grain*=.7
    if 'cracked' in style and abs(x-(9+int(y*.35)+int(2*v(x,y))))<.9 and 4<y<27:light-=22
    if 'mossy' in style and a+.8*b>.48:return tone(col('718057'),grain)
    if 'chiseled' in style and (abs(abs((x%16)-7.5)+abs(y%16-7.5)-5)<.8):light+=20
   elif style=='cobble':
    ds=sorted(((min(abs(x-a),32-abs(x-a))**2+min(abs(y-b),32-abs(y-b))**2)**.5,i,z) for i,(a,b,z) in enumerate(points))
    d,e=ds[0],ds[1]; edge=e[0]-d[0];light= -25 if edge<.60 else (8 if edge<1.55 else 0);grain+=d[2]*8
   elif 'polished' in style:light=4+3*math.sin(tau*(x+y)/32);grain*=.45
   elif style in ['diorite','granite','andesite']:light=10 if c+.65*f>.75 else (-12 if c+.6*f<-.72 else 0)
   elif style in ['deepslate','blackstone','stone','tuff','cinnabar','sulfur','calcite']:
    vein=math.sin(tau*(y/16+x/32+.28*a));light=5*vein+(-8 if vein<-.91 and b>-.1 else 0)
   return tone(base,light+grain+f*2,-a*4)
  return paint(pix)
 def metal(base):
  return paint(lambda x,y:tone(base,n(x,y)*5+v(x,y)*2+3*math.sin(tau*(x+y)/32)+(-15 if x==31 or y==31 else 8 if x==0 or y==0 else 0)))
 if k=='grass_block_top':return paint(grass)
 if k=='grass_block_side':
  def sod(x,y):
   edge=round(8+2*n(x,0)+3*v(x,1));return tone(grass(x,y),-3 if y<edge-1 else -12) if y<=edge else tone(ground(x,y),-10 if y<edge+3 else 0)
  return paint(sod)
 if k=='dirt':return paint(ground)
 if k in ['oak_log','oak_log_top']:return wood(col('8c6c47' if k=='oak_log_top' else '75553c'),'end' if k=='oak_log_top' else 'bark')
 if k.endswith('_planks'):return wood(col(WOODS[k[:-7]]))
 if k in ('iron_block','coal_block','raw_iron_block'):
  if k=='iron_block':return metal(col('a8b4b9'))
  return rock(col('493f47' if k=='coal_block' else 'ac826a'),'cobble' if k.startswith('raw') else 'blackstone')
 if k.endswith(('_concrete','_wool','_terracotta')) or k=='terracotta':
  dye=k.rsplit('_',1)[0];base=col(DYES[dye]) if k!='terracotta' else col('b4755b')
  wool=k.endswith('wool');clay=k.endswith('terracotta')
  if clay:base=blend(base,col('ad714f'),.30)
  def dye_pixel(x,y):
   if wool:
    thread=math.sin(tau*(x+y)/8+int(y//4)*.9); warp=math.sin(tau*(x-y)/8+.8)
    relief=11*thread*(.66+.23*warp)+3*warp;return tone(base,relief+6*n(x,y)+2*fine(x,y))
   if clay:
    slip=math.sin(tau*(y/32+.10*math.sin(tau*x/32)+.16*n(x,y)))
    return tone(base,5*slip+6*n(x,y)+4*v(x,y)+2*s(x,y))
   return lit(base,x,y,4.5)
  return paint(dye_pixel)
 if k.startswith(('crafting_table_','furnace_','blast_furnace_','smoker_')):
  side=k.rsplit('_',1)[1]; family=k[:-(len(side)+1)]
  base=(wood(col('956d47')) if family in ('crafting_table','smoker') else metal(col('64747c')) if family=='blast_furnace' else rock(col('848585'),'stone_bricks'))
  d=ImageDraw.Draw(base);shadow='#353a40';edge='#b6a384';bronze='#ac8756';iron='#64737b';hi='#919e9f'
  if family=='crafting_table':
   if side=='top':
    d.rectangle((3,4,27,26),outline='#634f40',width=2);d.line((6,16,24,16),fill='#b69a69');d.line((15,7,15,23),fill='#b69a69')
    d.polygon([(7,8),(10,7),(23,19),(21,21)],fill='#525d64');d.line((7,23,23,7),fill=bronze,width=2)
   else:
    for x in [3,26]:d.rectangle((x,0,x+2,31),fill='#665340')
    d.rectangle((0,5,31,9),fill='#b38d5e'); d.rectangle((8,13,22,25),outline='#65503e')
    if side=='front':d.line((13,13,13,22),fill=hi,width=2);d.line((19,15,18,24),fill=bronze,width=2)
  elif family=='smoker':
   for y in [4,24]:d.rectangle((0,y,31,y+2),fill=iron)
   if side=='front':
    d.rounded_rectangle((5,8,26,24),radius=4,fill='#382e31',outline=bronze,width=2)
    for y in [14,18,22]:d.line((8,y,23,y),fill='#665646',width=2)
   if side=='top':
    d.ellipse((6,5,25,24),fill='#3a3737',outline=iron,width=3)
    for x in (11,16,21):d.line((x,10,x,19),fill=hi)
  else:
   if side=='front':
    d.rounded_rectangle((4,6,27,26),radius=4,fill=shadow,outline=hi,width=2)
    if family=='blast_furnace':
     for x in (8,13,18,23):d.rectangle((x,9,x+1,23),fill=iron)
     d.line((6,22,25,22),fill=bronze)
    else:
     d.rectangle((8,12,23,22),fill='#292a30');d.line((7,24,24,24),fill=edge)
   elif side=='top':
    d.rectangle((4,4,27,27),outline=iron,width=2)
    for a in range(9,24,4):d.line((8,a,23,a),fill=shadow)
   else:
    for a,b in [(4,4),(27,4),(4,27),(27,27)]:d.point((a,b),fill=hi)
  return base
 if k in ('stone_bricks','mossy_stone_bricks','cracked_stone_bricks','chiseled_stone_bricks'):return rock(col('93938a'),k)
 for name in sorted(ROCK,key=len,reverse=True):
  if name in k or (k=='bricks' and name=='brick'):
   style='cobble' if 'cobble' in k else k
   return rock(col(ROCK[name]),style)
 raise ValueError('unknown art '+k)
def relief(im,k):
 """Tile-safe authored micro-forms: cut stone has bevels, grass has blades, wood has grain.
 Stamp over nine wrapped tiles; identical seed independent of build host or Python hash salt."""
 r=random.Random(seed('relief:'+k));out=im.copy();d=ImageDraw.Draw(out)
 def color(x,y,delta,cool=0): return tone(im.getpixel((x%32,y%32)),delta,cool)
 def stamp(pts,colour):
  for dx in (-32,0,32):
   for dy in (-32,0,32):
    d.line([(x+dx,y+dy) for x,y in pts],fill=colour)
 def point(x,y,c):d.point((x%32,y%32),fill=c)
 if k.startswith(('furnace_','blast_furnace_','smoker_')):
  side=k.rsplit('_',1)[1];family=k[:-(len(side)+1)]
  if side=='front':
   metal=col('8c9697' if family=='blast_furnace' else '6d6863' if family=='furnace' else '9c7951')
   # Cast insert with ragged stone lip, shadowed throat, lower chamfer,
   # and separate cold firebrick. Unlit furnace has no painted flames.
   arch=[(3,25),(3,13),(6,8),(11,6),(22,6),(27,9),(29,13),(29,25)]
   d.polygon(arch,fill=tone(metal,-33));d.line(arch[:5],fill=tone(metal,20),width=2);d.line(arch[4:],fill=tone(metal,-18),width=2)
   d.polygon([(6,23),(6,14),(9,10),(13,9),(22,9),(25,12),(26,16),(26,23)],fill='#323334')
   d.polygon([(8,22),(8,15),(10,12),(15,11),(22,11),(24,15),(24,22)],fill='#24262b')
   for i in range(32):
    x=r.randrange(8,24);y=r.randrange(17,23);d.point((x,y),fill=('#3f3433' if r.random()<.48 else '#363032'))
   d.line([(6,24),(12,23),(25,23)],fill=tone(metal,20),width=1)
   d.line([(5,26),(15,27),(27,26)],fill=tone(metal,-26),width=1)
   if family=='blast_furnace':
    for x in [9,14,19,24]:
     d.line((x,11,x,22),fill='#747f7e',width=2);d.line((x+1,12,x+1,22),fill='#434950')
    d.line((6,16,24,16),fill='#44474a');d.line((6,15,24,15),fill='#9a8b72')
   elif family=='smoker':
    for y in (16,20):
     d.line((7,y,25,y),fill='#544137',width=2);d.line((8,y,24,y),fill='#9a7850')
    d.line((2,28,30,28),fill='#424a4d',width=2);d.line((2,27,30,27),fill='#89918e')
   else:
    for x in (11,16,21):
     d.line((x,21,x+1,19),fill='#53423e')
   for x,y in [(5,11),(26,11),(5,24),(27,24)]:
    d.point((x,y),fill='#b2a488');d.point((x+1,y+1),fill='#4e4b4a')
  else:
   if side=='top':
    for i in range(17):
     x=r.randrange(5,27);y=r.randrange(5,27);d.point((x,y),fill=color(x,y,-14,2))
   else:
    for _ in range(6):
     x=r.randrange(32);y=r.randrange(5,31);stamp([(x,y),(x+1,y),(x+3,y-1)],color(x,y,10))
  return out
 if k in ('grass_block_top','grass_block_side'):
  for i in range(72 if k.endswith('top') else 21):
   x=r.randrange(32);y=r.randrange(32 if k.endswith('top') else 6);h=r.choice([1,2,2,3])
   stamp([(x-2,y),(x,y+1),(x+2,y-1)],color(x,y,-9))
   stamp([(x-1,y),(x-2,y-h),(x,y)],color(x,y,9))
   stamp([(x,y),(x+1,y-h)],color(x,y,15 if i%5==1 else 7))
 elif k=='dirt':
  for _ in range(36):
   x=r.randrange(32);y=r.randrange(32);L=r.choice((1,1,2,3));v=r.randrange(-3,6)
   stamp([(x,y),(x+L,y-1)],color(x,y,9+v,-2));stamp([(x+1,y+1),(x+L+1,y)],color(x,y,-9,4))
  for x,y in [(0,13),(17,23)]:
   stamp([(x,y),(x+3,y+1),(x+5,y+4),(x+8,y+5)],color(x,y,11,-4))
 elif k.endswith('_planks') or k=='oak_log':
  bark=k=='oak_log'
  for _ in range(35):
   x=r.randrange(32);y=r.randrange(32);length=r.randrange(2,11);off=r.choice([-1,0,0,1]);px=lambda a,b:(b,a) if bark else (a,b)
   a,b=px(x,y); delta=r.choice([-15,-10,7,10]);stamp([px(x,y),px(x+length//2,y+off),px(x+length,y+off)],color(a,b,delta))
  for x,y in [(r.randrange(3,28),12),(r.randrange(3,28),27)]:
   px=lambda a,b:(b,a) if bark else (a,b);a,b=px(x,y)
   stamp([px(x-4,y),px(x-1,y-2),px(x+2,y-2),px(x+5,y)],color(a,b,-10))
   stamp([px(x-2,y),px(x,y-1),px(x+2,y)],color(a,b,-19));stamp([px(x-1,y+1),px(x+2,y+1)],color(a,b,10))
 elif any(word in k for word in ('bricks','tiles')) and 'furnace' not in k:
  span=8 if 'tile' in k else 16
  for row in range(4):
   for j in range(32//span):
    x=j*span-row%2*(span//2);y=row*8
    for i in range(1,span-1):
     if r.random()>.19:point(x+i,y+1,color(x+i,y+1,r.randint(6,14),-2))
    for z in range(2,7):
     if r.random()>.20:point(x+1,y+z,color(x+1,y+z,r.randint(4,8)))
     point(x+span-2,y+z,color(x+span-2,y+z,-r.randrange(6,15),3))
    corner=r.choice([1,span-3]);stamp([(x+corner,y+5),(x+corner+1,y+4)],color(x+corner,y+5,-r.randrange(8,19)))
    for _ in range(span//4):
     gx=x+r.randrange(2,span-1);gy=y+r.randrange(2,7);stamp([(gx,gy),(gx+1,gy)],color(gx,gy,r.choice([-9,7])))
 elif any(g in k for g in ('stone','slate','granite','tuff','cinnabar','sulfur','calcite','andesite','diorite')) and 'polished' not in k:
  for _ in range(25 if k in ('granite','diorite','andesite') else 9):
   x=r.randrange(32);y=r.randrange(32);L=r.randrange(2,7)
   steps=[(x,y),(x+L//2,y),(x+L,y-1)]
   stamp(steps,color(x,y,-r.randrange(7,15),2));stamp([(a,b-1) for a,b in steps[:2]],color(x,y,r.randrange(6,12),-2))
 return out
def icon(k):
 # All polygons are authored here in tile coordinates; type changes the silhouette,
 # not just the colour. Negative space must survive reduction to a 16px slot.
 kind=k.split('_')[-1]; h=k.split('_')[0]
 material=dict(wooden='ae8151',stone='99a3a2',copper='c28067',iron='b8c2c6',golden='e2bd65',diamond='62bfb5',netherite='786b7e')
 if kind=='stick' and k!='stick':return
 if k=='stick':kind='stick'
 if h not in material and kind not in ('stick',):return
 if kind not in ('pickaxe','axe','sword','shovel','hoe','stick','helmet','chestplate','leggings','boots'):return
 base=col(material.get(h,'967554')); shade=tone(base,-42,6); hi=tone(base,24,-3)
 im=Image.new('RGBA',(32,32));d=ImageDraw.Draw(im); dark=(44,42,45)
 def poly(poly,fill,outline=dark):d.polygon(poly,fill=fill,outline=outline)
 if kind in ('helmet','chestplate','leggings','boots'):
  hull={'helmet':[(5,23),(5,13),(10,7),(22,7),(27,13),(27,23),(22,25),(21,17),(12,17),(10,25)],'chestplate':[(7,6),(12,5),(14,10),(18,10),(21,5),(26,7),(29,15),(24,17),(23,27),(10,27),(9,17),(4,15)],'leggings':[(6,6),(25,6),(25,27),(19,27),(17,16),(15,16),(13,27),(6,27)],'boots':[(6,10),(13,10),(14,25),(4,26),(3,21),(7,18),(6,10),(18,10),(24,10),(26,19),(28,21),(27,25),(17,25),(18,10)]}[kind]
  if kind=='boots':
   for dx in (0,13):poly([(6+dx,10),(12+dx,10),(13+dx,25),(3+dx,25),(3+dx,21),(7+dx,18)],base);d.line((6+dx,12,11+dx,12),fill=hi,width=2)
  else:poly(hull,base);d.line((8,13,12,8),fill=hi,width=2);d.line((13,25,22,25),fill=shade)
  return im
 poly([(4,26),(6,28),(24,10),(22,8)],(142,99,59));d.line((6,25,21,10),fill=(191,145,86));d.line((6,26,10,22),fill=(94,64,45),width=2)
 if kind=='stick':return im
 hull={'pickaxe':[(7,8),(12,5),(20,6),(25,9),(28,15),(27,21),(23,15),(20,12),(15,10)],'axe':[(12,5),(19,4),(24,8),(25,13),(20,18),(16,16),(18,12),(15,10),(11,10)],'sword':[(12,16),(24,4),(29,3),(28,9),(17,21)],'shovel':[(16,12),(20,6),(26,5),(28,9),(25,15),(20,17)],'hoe':[(11,7),(17,6),(23,8),(26,15),(24,19),(20,12),(13,10)]}[kind]
 poly(hull,base);d.line(hull[:3],fill=hi,width=2);d.line(hull[3:6],fill=shade,width=2)
 if kind=='sword':d.line((10,15,19,24),fill=(92,71,55),width=3);d.line((11,14,20,23),fill=(181,148,91),width=2)
 return im
def run():
 keys=set(('grass_block_top grass_block_side dirt stone oak_log oak_log_top oak_planks cobblestone coal_block raw_iron_block iron_block stone_bricks mossy_stone_bricks cracked_stone_bricks chiseled_stone_bricks').split())
 keys.update(k+'_planks' for k in WOODS)
 keys.update(row['java'].split(':')[1] for row in MASON['rows'])
 keys.update(f'{k}_{family}' for family in ['concrete','terracotta','wool'] for k in DYES)
 keys.add('terracotta')
 keys.update(f'{family}_{face}' for family in ['crafting_table','furnace','blast_furnace','smoker'] for face in ['top','side','front'])
 keys=sorted(keys);out=Image.new('RGB',(12*TILE,math.ceil(len(keys)/12)*TILE))
 for i,k in enumerate(keys):out.paste(relief(build(k),k),(i%12*TILE,i//12*TILE))
 dest=AS/'atelier';dest.mkdir(exist_ok=True)
 out.save(dest/'surfaces.png',optimize=True); (dest/'keys.txt').write_text(''.join(f'block/{k}.png\n' for k in keys))
 rows=json.loads((AS/'registry-26.4.json').read_text())['items']
 sprites={k:im for row in rows if (k:=row[0].removeprefix('minecraft:')) and (im:=icon(k)) is not None}
 sprites=dict(sorted(sprites.items()))
 atlas=Image.new('RGBA',(12*TILE,math.ceil(len(sprites)/12)*TILE))
 for i,im in enumerate(sprites.values()):atlas.paste(im,(i%12*TILE,i//12*TILE))
 atlas.save(dest/'items.png',optimize=True); (dest/'items.txt').write_text(''.join(f'item/{k}.png\n' for k in sprites))
 print(len(sprites),'original equipment silhouettes')
 print(len(keys),'original 32px surfaces, unique pixels',len({hashlib.sha256(relief(build(k),k).tobytes()).digest() for k in keys}))
def export64(folder, raw32=False):
 # Small, controlled comparison of the same original materials. Edges gain
 # a split-pixel chamfer and wood gains fine grain. Never fetch any input PNG.
 # Read our freshly committed source atlas only. This is intentionally a *variant*,
 # not a claim that doubling a nearest-neighbour image adds material detail.
 src=AS/'atelier';keys=(src/'keys.txt').read_text().splitlines();atlas=Image.open(src/'surfaces.png')
 dest=Path(folder);dest.mkdir(exist_ok=True,parents=True)
 for i,path in enumerate(keys):
  name=Path(path).stem;im=atlas.crop((i%12*32,i//12*32,i%12*32+32,i//12*32+32)).convert('RGB')
  if raw32:
   im.save(dest/Path(path).name);continue
  out=Image.new('RGB',(64,64)); pix=im.load();dst=out.load();r=random.Random(seed('subpixel:'+name))
  def lum(p):return sum(c*w for c,w in zip(p,(.21,.72,.07)))
  for y in range(32):
   for x in range(32):
    current=pix[x,y];vx=lum(pix[(x+1)%32,y])-lum(pix[(x-1)%32,y]);vy=lum(pix[x,(y+1)%32])-lum(pix[x,(y-1)%32])
    for by in range(2):
     for bx in range(2):
      chamfer=max(-6,min(6,(vx*(bx-.5)+vy*(by-.5))*.22));fiber=0
      if 'planks' in name or name=='oak_log':
       fiber=math.sin((y*2+by)*.95+math.sin((x*2+bx)*.19))*(2.5 if y%8 else .8)
      dst[x*2+bx,y*2+by]=tone(current,chamfer+fiber+r.choice((-1,0,0,1)))
  out.save(dest/Path(path).name)
if __name__=='__main__':
 arg=argparse.ArgumentParser();arg.add_argument('--compare64',type=Path);arg.add_argument('--compare32',type=Path);cfg=arg.parse_args()
 if cfg.compare64:export64(cfg.compare64)
 elif cfg.compare32:export64(cfg.compare32,True)
 else:run()
