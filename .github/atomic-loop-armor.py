"""Seed-2 OS keyboard/mouse witness. Read-only sight and outcome receipts; no
world modifications except by in-game actions. Entire expected itinerary comes
from the verified from-empty Rust controller test, never a fixture save."""
import json
import math
from pathlib import Path
import re
import time

from PIL import Image

SEED = 2
ROOT = Path(__file__).resolve().parent
BOOTS = 'minecraft:copper_boots'

def read_armor(path):
    """Count real Atlas foreground half-pips; no screenshot editing.
    At 2× GUI scale, a 24x24 source is sampled into 18x18 pixels."""
    with Image.open(path) as f:
        img = f.convert('RGB')
    w,h = img.size
    assert min(w//320,h//240)==2, ('needs 2x native HUD scale',img.size)
    asset=ROOT.parent/'atomic-client/assets/hud/hybrid'
    with Image.open(asset/'atlas.png') as f:
        atlas=f.convert('RGBA')
    tiles=json.loads((asset/'index.json').read_text())['tiles']
    def tile(suffix):
        x,y,tw,th=tiles['armor_'+suffix]['rect']
        assert (tw,th)==(24,24)
        return atlas.crop((x,y,x+tw,y+th))
    forms=[tile(k) for k in ('empty','half','full')]
    signs=[[],[]]
    for j in range(1,17):
        for i in range(2,16):
            sx,rx=divmod((2*i+1)*2,3); sy,ry=divmod((2*j+1)*2,3)
            possibilities=[{t.getpixel((sx-dx,sy-dy)) for dx in range(1+int(rx==0))
                            for dy in range(1+int(ry==0))} for t in forms]
            if any(len(v)!=1 for v in possibilities):
                continue
            empty,half,full=(next(iter(v)) for v in possibilities)
            if empty[3]<180 and full[3]==255:
                if half==full: signs[0].append((i,j,full[:3]))
                elif half[3]<180: signs[1].append((i,j,full[:3]))
    assert min(map(len,signs))>=8, ('not enough evidence',list(map(len,signs)))
    start=math.floor((w-364)/2); y=max(0,h-46)-50
    result=[]
    for n in range(10):
        halves=[]
        for samples in signs:
            score=max(sum(max(abs(u-v) for u,v in zip(img.getpixel((start+16*n+i+dx,y+j+dy)),rgb))<=4
                          for i,j,rgb in samples)/len(samples) for dx in (-1,0,1) for dy in (-1,0,1))
            assert score<.25 or score>.90, ('ambiguous B3 armor pip',n,score,path.name)
            halves.append(int(score>.90))
        assert halves!=[0,1],('unexpected right half',n,halves)
        result.append(sum(halves))
    return result

def run(gui, win, log, out, win32, nav):
    out=Path(out)
    # A real game window is the only input target. Win32 and X11 movement
    # merely positions the ordinary pointer; clicks are never synthesized in Rust.
    if win32:
        import win32api,win32gui
        def to(x,y):
            assert win32gui.GetForegroundWindow()==win
            win32api.SetCursorPos(win32gui.ClientToScreen(win,(x,y)))
    else:
        def to(x,y):
            assert str(gui.xdo('getwindowfocus'))==str(win)
            gui.xdo('mousemove','--window',win,x,y)
    nav.frame('armor-00-new-seed')
    with Image.open(out/'armor-00-new-seed.png') as img:
        w,h=img.size
    scale=max(.01,min((w-14)/320,(h-14)/232,2))
    def click(x,y,right=False):
        px=round((w-320*scale)/2+x*scale);py=round((h-232*scale)/2+y*scale)
        if not right:gui.click(win,px,py);time.sleep(.14);return
        to(px,py);time.sleep(.13);tap('right');time.sleep(.13)
    def tap(button):
        nav.mouse(button,True)
        try:time.sleep(.14)
        finally:nav.mouse(button,False)
    def source(i):
        return (41+29*i,216) if i<9 else (41+29*((i-9)%9),130+26*((i-9)//9))
    def aim(c):
        x,y,z=nav.pose()[:3]
        dx,dy,dz=c[0]+.5-x,c[1]+.5-y-1.62,c[2]+.5-z
        nav.aim(math.atan2(dx,-dz),math.atan2(dy,math.hypot(dx,dz)),tuple(c))
    def waitnew(start,needle,seconds=25):
        nav.wait(lambda:needle in log()[start:],needle,seconds)
    def open_panel(c=None,furnace=False):
        if c is not None:aim(c)
        start=len(log())
        if c is None:nav.press('e')
        else:tap('right')
        waitnew(start,('Atomic normal furnace: opened' if furnace else 'Atomic survival inventory: Workbench') if c is not None else 'Atomic survival inventory: Hands')
    def close():
        nav.press('e');time.sleep(.28)
    def walk(cell, *, centered=False):
        dest=[cell[0]+.5,cell[2]+.5]
        # Face north and use actual cardinal keys. Re-observe after each pulse.
        nav.aim(0.,0.)
        for _ in range(32):
            x,y,z=nav.pose()[:3]
            delta=[dest[0]-x,dest[1]-z];axis=int(abs(delta[1])>abs(delta[0]))
            # The itinerary specifies a supported feet cell, not an exact
            # sub-pixel pose. A real OS jump can land against the adjacent
            # face at x=3.30 on seed 2 (Windows native evidence run 51986074739).
            # Only require the expected interior/feet height and a plausible
            # displacement. Subsequent mining or placement still demands the
            # actual target ray and exact world-edit receipt, never a guessed ray.
            # Above a planned one-cell shaft, the whole standing collision
            # box (half-width .30) must fit in its opening. The Linux trace of
            # run 51988131128 reached (.7434,.7266) within the voxel, leaving
            # its feet resting on neighbouring terrain after the dig below.
            # Never relax this support geometry to pass a descent.
            margin=.305 if centered else .20
            if (margin <= x-cell[0] <= 1.-margin
                    and margin <= z-cell[2] <= 1.-margin
                    and abs(y-cell[1]) < .12):
                return
            d=delta[axis]
            if abs(d)<.07:time.sleep(.28);continue
            key=('d' if d>0 else 'a') if axis==0 else ('s' if d>0 else 'w')
            jumping=cell[1]>.2+y
            if jumping:
                # Windows run 51988131128: the player really jumped above
                # the step repeatedly, but the short direction pulse ended
                # before the collision face opened. Hold both ordinary keys
                # until actual position crosses the ledge at its height, or
                # release and retry if blocked. No camera/position writes.
                sign=1 if d>0 else -1
                nav.key('space',True);nav.key(key,True)
                try:
                    until=time.monotonic()+1.10
                    while time.monotonic()<until:
                        now=nav.pose()
                        coordinate=now[0 if axis==0 else 2]
                        if (coordinate-dest[axis])*sign>=-.19 and now[1]>=cell[1]-.1:
                            break
                        time.sleep(.035)
                finally:
                    nav.key(key,False);nav.key('space',False)
            elif centered:
                # Approach the actual shaft centre along the diagonal as
                # necessary. This also avoids two-axis tick quantisation.
                nav.aim(math.atan2(delta[0],-delta[1]),0.)
                nav.press('w',min(.15,max(.035,math.hypot(*delta)/4.5)))
            else:
                nav.press(key,min(.27,max(.035,abs(d)/4.5)))
            time.sleep(.30)
        raise AssertionError(('blocked ordinary walk',cell,nav.pose()))
    def assert_gear(doc,worn):
        hot=doc['slots'];bag=doc.get('storage',[]);eq=doc.get('equipped',[None]*4)
        count=sum(v['count'] for v in hot+bag if v and v['item']==BOOTS)
        assert len(eq)==4 and all(v is None for v in eq[:3]), eq
        if worn:assert eq[3] and eq[3]['item']==BOOTS and eq[3]['count']==1 and eq[3]['wear']==0 and count==0, (count,eq)
        else:assert not eq[3] and count==1, (count,eq)
    events=json.loads((ROOT/'fixtures/seed2-earned-armor-actions.json').read_text())
    selected=None;broken=0
    def select(i):
        nonlocal selected
        if i!=selected:nav.press(str(i+1));selected=i
    initial=nav.read_save()
    assert initial['world']['terrain']['seed']==2 and not any(initial['slots']) and not any(initial.get('storage',[])), 'not a new empty seed-2 world'
    for step,event in enumerate(events):
        kind,*v=event
        # Check the actual step label in Actions if native graphics or motion
        # diverges. The log contains only game actions in the disposable profile.
        print('Armor natural input',step,event,flush=True)
        if kind=='walk':
            walk(v[0])
        elif kind=='land':
            c=v[0]
            def landed():
                x,y,z=nav.pose()[:3]
                return (abs(y-c[1])<.09 and math.floor(x)==c[0] and math.floor(z)==c[2])
            nav.wait(landed, 'natural shaft landing '+str(c),12)
        elif kind=='dig':
            c,slot,key=v
            # A subsequent land action proves the next natural block is the
            # player's floor. Center above that shaft *before* breaking it.
            # All other waypoints retain their tolerance for physical offsets.
            if step+1<len(events) and events[step+1][0]=='land':
                assert events[step+1][1]==c, (event,events[step+1])
                walk([c[0],c[1]+1,c[2]],centered=True)
            select(slot);aim(c);start=len(log())
            nav.mouse('left',True)
            try:waitnew(start,f'Atomic GUI ordinary broken: {key} at {c}',20)
            finally:nav.mouse('left',False)
            broken+=1;time.sleep(.3)
        elif kind=='place':
            c,support,slot,_=v;select(slot);aim(support);tap('right')
            time.sleep(.3);aim(c)
        elif kind=='craft':
            bench,ins,label=v;open_panel(bench);side=3 if bench is not None else 2
            for src,cells,_ in ins:
                click(*source(src))
                for n in cells:click((119 if side==2 else 93)+12+26*(n%3),42+26*(n//3),True)
                click(*source(src))  # release remaining input; empty/empty is a no-op
            start=len(log());click(222,67);waitnew(start,'Atomic survival craft: '+label+' x')
            close()
        elif kind=='to_hot':
            i,_=v;open_panel();click(*source(9+i));click(*source(8));click(*source(9+i));close()
        elif kind=='smelt':
            c,transfers=v
            # Adjacent bench and furnace were earned and placed with a real ray.
            open_panel(c,True)
            for j,(src,n,_) in enumerate(transfers):
                click(*source(src))
                for _ in range(n):click(105,41 if j==0 else 93,True)
                click(*source(src))
            close()
            nav.wait(lambda:sum(map(int,re.findall(r'Atomic normal furnace: produced (\d+)',log())))>=4,'four ingots from natural copper',100)
            open_panel(c,True);click(215,67);close()
        elif kind=='equip':
            before=nav.save_and_reopen();assert_gear(before,False)
            source_id=next(i for i,a in enumerate(before['slots']+before.get('storage',[])) if a and a['item']==BOOTS)
            assert source_id==v[0], ('headless/native item route differs',source_id,v[0])
            nav.frame('armor-01-crafted-not-equipped')
            assert read_armor(out/'armor-01-crafted-not-equipped.png')==[0]*10
            open_panel();click(*source(source_id));click(293,46) # chest must reject boots
            click(293,83);nav.frame('armor-02-in-feet-slot');close()
            nav.frame('armor-03-one-half-pip')
            assert read_armor(out/'armor-03-one-half-pip.png')==[1]+[0]*9
            after=nav.save_and_reopen();assert_gear(after,True)
            nav.frame('armor-04-reopened-wearing')
            assert read_armor(out/'armor-04-reopened-wearing.png')==[1]+[0]*9
            open_panel();click(293,83);click(*source(9));close()
            # The first backpack slot may contain another item. A cursor swap
            # returns that item on close; the save assertion verifies no duplication.
            last=nav.save_and_reopen();assert_gear(last,False);nav.frame('armor-05-returned-to-bag')
            assert read_armor(out/'armor-05-returned-to-bag.png')==[0]*10
        else:raise AssertionError(('unknown action',event))
    assert broken==96 and events[-1][0]=='equip'
    return {'seed':2,'os_input_digs':broken,'armor_points':[0,1,1,0],'slot':'feet','earned_item':BOOTS,'route':'empty spawn -> tree -> picks -> copper -> furnace -> boots -> equip -> reopen -> unequip -> reopen'}
