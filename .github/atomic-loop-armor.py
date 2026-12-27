"""Seed-2 OS keyboard/mouse witness. Read-only sight and outcome receipts; no
world modifications except by in-game actions. Entire expected itinerary comes
from the verified from-empty Rust controller test, never a fixture save."""
import json
import math
from pathlib import Path
import re
import time

from PIL import Image
from atomic_armor_hover import armor_hover
from atomic_sight264 import observations

SEED = 2
ROOT = Path(__file__).resolve().parent
BOOTS = 'minecraft:copper_boots'

def _complete(text):
    # Never interpret an in-flight decimal/target or half-written receipt.
    return text.rsplit("\n",1)[0] if "\n" in text else ""

def _body_overlaps_target(feet,cell):
    # Player::can_place uses the actual ordinary 0.6x1.8 half-open AABB.
    lo=(-.3,0.,-.3);hi=(.3,1.8,.3);eps=.00001
    return all(feet[i]+lo[i]<cell[i]+1-eps and feet[i]+hi[i]>cell[i]+eps for i in range(3))

def _lane_axis(previous, cell, feet):
    """Axis of the known cardinal itinerary edge, not largest sub-cell error."""
    for origin in (previous, tuple(math.floor(v) for v in feet[:3])):
        if origin is None:continue
        dx=cell[0]-origin[0];dz=cell[2]-origin[2]
        if abs(dx)+abs(dz)==1:return 0 if dx else 1
    return None

def _goal_progress(delta,remainder):
    # A component away from the intended lane is not progress (old code
    # counted any motion, including the drift that made its error worse).
    return math.hypot(*delta)-math.hypot(*remainder)

def _ray_count(text,slot,anchor,neighbor=None):
    a=",".join(map(str,anchor))
    n=",".join(map(str,neighbor)) if neighbor is not None else r"-?\d+,-?\d+,-?\d+"
    return len(re.findall(rf"^Atomic placement ray: slot={slot} item=[^\r\n]+ anchor={a} neighbor={n}\r?$",_complete(text),re.M))

def _latest_ray_matches(text,slot,anchor,neighbor=None):
    # A new exact receipt must belong to the latest complete sight. In
    # particular, an earlier correct face cannot authorize a click after
    # physical recentering or after a newer sight no longer hits the cell.
    rows=_complete(text).splitlines()
    for i in range(len(rows)-1,-1,-1):
        if rows[i].startswith("Atomic sight: "):
            if rows[i].split()[-3:]!=list(map(str,anchor)):
                return False
            return _ray_count("\n".join(rows[i+1:])+"\n",slot,anchor,neighbor)==1
    return False

def _mine_signal(text,slot,cell,key):
    expected=f"Atomic GUI ordinary broken: {key} at {cell}"
    rows=[x.rstrip("\r") for x in _complete(text).split("\n")]
    observed=[x for x in rows if x.startswith("Atomic GUI ordinary broken:")]
    if any(x!=expected for x in observed) or observed.count(expected)>1:
        raise AssertionError(("unexpected or duplicated mined block",expected,observed))
    if expected in observed:return "broken"
    if any(x.startswith("Atomic motion action Mining started=") for x in rows):return "mining"
    # Four fresh actual camera/slot receipts on the exact cell span ~0.96s
    # of game time. Only a completely unobserved attack is eligible for
    # another real button-down; accepted mining is never restarted.
    if _ray_count(text,slot,cell)>=4:return "no-action"
    return None


def _panel_mouse_edge(text,button,held):
    """Only accept an independent native frame press or release in a stable panel."""
    assert button in ("left","right")
    for row in _complete(text).splitlines():
        if not row.startswith("Atomic native pointer edge: "):
            continue
        fields=dict(re.findall(r"\b([a-z_]+)=(true|false)\b",row))
        if fields.get("captured")!="false" or fields.get("switched")!="false":
            continue
        pressed,released,down=(fields.get(button+"_"+k) for k in ("pressed","released","down"))
        if held and (pressed,released,down)==("true","false","true"):
            return True
        if not held and (pressed,released,down)==("false","true","false"):
            return True
    return None

def _stack_amount(stack,item):
    if stack is None:return 0
    assert stack["item"]==item and type(stack["count"]) is int and stack["count"]>0, (item,stack)
    assert stack["wear"]==0,stack
    return stack["count"]

def _smelt_stock(doc,cell,transfers):
    inventory=doc["slots"]+doc.get("storage",[])
    furnace=dict((tuple(k),v) for k,v in doc["thermal"])[tuple(cell)]
    counts={}
    for src,n,item in transfers:
        assert _stack_amount(inventory[src],item)>=n,("earned source missing",src,n,item,inventory[src])
        counts[item]=sum(_stack_amount(s,item) for s in inventory if s and s["item"]==item)
    assert all(furnace[k] is None for k in ("input","fuel","output")),furnace
    assert furnace["lit"]==0 and furnace["cook"]==0 and not furnace["used"],furnace
    return counts

def _smelt_loaded(doc,cell,transfers,before):
    inventory=doc["slots"]+doc.get("storage",[])
    furnace=dict((tuple(k),v) for k,v in doc["thermal"])[tuple(cell)]
    assert furnace["version"]=="26.4" and furnace["station"]=="furnace",furnace
    deltas={}
    for _,n,item in transfers:
        remaining=sum(_stack_amount(s,item) for s in inventory if s and s["item"]==item)
        deltas[item]=before[item]-remaining
        assert deltas[item]==n,("exact native furnace source transfer differs",item,n,deltas[item],furnace)
    raw=_stack_amount(furnace["input"],"minecraft:raw_copper")
    output=_stack_amount(furnace["output"],"minecraft:copper_ingot")
    fuel=_stack_amount(furnace["fuel"],"minecraft:oak_planks")
    assert raw+output==4,("native furnace lost raw copper",furnace)
    # Fuel may have begun burning before the UI save. An oak plank supplies
    # 300 ticks, and copper takes 200. The persisted clocks distinguish a
    # real partial transfer from the slow native software-render clock.
    spent=furnace["cook"]+200*output
    remaining=furnace["lit"]+300*fuel
    assert furnace["cook_total"]==200 and furnace["lit_total"] in (0,300),furnace
    # The donor consumes the first fuel tick and initializes burn=300
    # before incrementing cook, so one newly lit tick can overlap.
    assert 0<=spent<=800 and 0<=remaining<=900 and spent+remaining<=901,furnace
    # No fuel can be extinguished/replaced on this unchanged route; prove
    # sufficient remaining fuel for all four before accepting the wait.
    assert remaining>=200*raw-furnace["cook"],("native furnace lacks fuel",furnace)
    return {"source_debits":deltas,"thermal":furnace,"raw_plus_output":raw+output}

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
    from atomic_win_pointer import PhysicalPointer
    pointer=PhysicalPointer(nav,win,out,win32,'armor')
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
        to(px,py);time.sleep(.13);tap_gui('right');time.sleep(.13)
    def tap_gui(button):
        nav.mouse(button,True)
        try:time.sleep(.14)
        finally:nav.mouse(button,False)
    def smelt_click(x,y,right=False):
        # Wait for actual native held/down then separately released frame;
        # a same-frame down+up was observed on 4 of 7 old Windows deposits.
        # The physical OS pointer remains at the exact visible slot.
        px=round((w-320*scale)/2+x*scale);py=round((h-232*scale)/2+y*scale)
        to(px,py);time.sleep(.35)
        button="right" if right else "left"
        label=f"smelt-{px}-{py}-{button}"
        at=len(log())
        try:
            if win32:
                observed=pointer.sample()
                assert observed["safe"] and observed["client"]==[px,py],observed
            pointer.down(button,label)
            nav.wait(lambda:_panel_mouse_edge(log()[at:],button,True),"native furnace held press not observed "+label,8)
            at=len(log())
        finally:
            pointer.up(button,label)
        nav.wait(lambda:_panel_mouse_edge(log()[at:],button,False),"native furnace released frame not observed "+label,8)
    def source(i):
        return (41+29*i,216) if i<9 else (41+29*((i-9)%9),130+26*((i-9)//9))
    def aim(c):
        x,y,z=nav.pose()[:3]
        dx,dy,dz=c[0]+.5-x,c[1]+.5-y-1.62,c[2]+.5-z
        nav.aim(math.atan2(dx,-dz),math.atan2(dy,math.hypot(dx,dz)),tuple(c))
    def waitnew(start,needle,seconds=25):
        nav.wait(lambda:needle in log()[start:],needle,seconds)

    def fresh_ray(cell,slot,neighbor=None,seconds=8):
        at=len(log())
        nav.wait(lambda:_latest_ray_matches(log()[at:],slot,cell,neighbor),
                 f"fresh exact native ray {cell} slot {slot} neighbour {neighbor}",seconds)
    def hold_dig(c,slot,key):
        attempts=[]
        for attempt in range(3):
            # Win32 run 51990596277 held the correct lower log ray for 68
            # observations without a single Mining action. The exact three
            # observed backend rays all succeeded normally in 60 hand ticks.
            # Re-issue physical input only if no accepted action was observed.
            label=f'mine-{c}-{attempt+1}'
            pointer.up('left',label+'-prepare');time.sleep(.12)
            ready_world(label,c,slot)
            at=len(log())
            try:
                pointer.down('left',label)
                signal=nav.wait(lambda:_mine_signal(log()[at:],slot,c,key),
                                f"no mining or stable ray receipt for {c}",8)
                if signal=="mining":
                    nav.wait(lambda:_mine_signal(log()[at:],slot,c,key)=="broken",
                             f"accepted native mining did not break {key} at {c}",20)
                    return
                if signal=="broken":return
                attempts.append((attempt,nav.pose()))
                print("Armor physical attack not observed; release/retry exact ray",c,attempt+1,flush=True)
            finally:pointer.up('left',label)
            time.sleep(.2)
            # A late receipt after button release is still a real completed
            # action; never attack again if the target already broke.
            late=_mine_signal(log()[at:],slot,c,key)
            if late=="broken":return
            if late=="mining":
                raise AssertionError(("late accepted mining after release; no silent retry",c,attempts))
        raise AssertionError(("native attack never observed on exact target",c,attempts))
    def aim_place(support,c,slot):
        aim(support)
        try:
            fresh_ray(support,slot,c,seconds=2)
            return
        except RuntimeError:
            pass
        # Same support and same destination, use an interior point on
        # their shared face (ordinary physical look, no pose override).
        delta=[c[i]-support[i] for i in range(3)]
        assert sum(abs(v) for v in delta)==1,(support,c)
        axis=next(i for i,v in enumerate(delta) if v)
        side=[i for i in range(3) if i!=axis]
        for off in [(0.,0.),(.12,-.12),(-.12,.12)]:
            point=[support[i]+.5+delta[i]*.49 for i in range(3)]
            for i,q in zip(side,off):point[i]+=q
            x,y,z=nav.pose()[:3]
            dx,dy,dz=point[0]-x,point[1]-y-1.62,point[2]-z
            nav.aim(math.atan2(dx,-dz),math.atan2(dy,math.hypot(dx,dz)))
            try:
                fresh_ray(support,slot,c,seconds=2)
                return
            except RuntimeError:
                pass
        raise AssertionError(("cannot physically acquire exact placement face",support,c,nav.pose()))
    def ready_world(label,cell,slot,neighbor=None):
        # Guard only world-bound mouse input, never inventory GUI coordinates.
        # Windows recentering itself may rotate the view. A matching block
        # before guard_aim isn't enough: re-observe the exact slot and current
        # physical face afterwards. No mouse-down on a rejected acquisition.
        for _ in range(3):
            if neighbor is None:aim(cell)
            else:aim_place(cell,neighbor,slot)
            pointer.guard_aim(label,cell)
            try:
                fresh_ray(cell,slot,neighbor,seconds=2)
                if tuple(nav.pose()[5:])==tuple(cell):return
            except RuntimeError:
                pass
        raise AssertionError(("no current exact ray after physical pointer guard",label,cell,neighbor,nav.pose()))
    def open_panel(c=None,furnace=False):
        label=f'open-{"furnace" if furnace else "bench"}-{c}'
        if c is not None:
            assert selected is not None
            ready_world(label,c,selected)
        start=len(log())
        if c is None:nav.press('e')
        else:pointer.tap('right',label)
        waitnew(start,('Atomic normal furnace: opened' if furnace else 'Atomic survival inventory: Workbench') if c is not None else 'Atomic survival inventory: Hands')
    def close():
        nav.press('e');time.sleep(.28)
    last_waypoint=None
    def walk(cell, *, centered=False):
        nonlocal last_waypoint
        dest=[cell[0]+.5,cell[2]+.5]
        origin=last_waypoint
        lane=_lane_axis(origin,cell,nav.pose())
        no_progress=0
        pulse_cap=.27
        nav_steps=out/'armor-walk-steps.jsonl'
        margin=.305 if centered else .20
        def inside(pos):
            x,y,z=pos[:3]
            if not (margin<=x-cell[0]<=1.-margin and margin<=z-cell[2]<=1.-margin
                    and abs(y-cell[1])<.12):
                return False
            # On a known cardinal transition the orthogonal coordinate
            # must clear the next row's full .6-wide body, not just be in
            # the same voxel. .17 + .30 leaves .03 clearance on either side.
            if lane is not None and not centered:
                return abs((x,z)[1-lane]-dest[1-lane])<.17
            return True
        def fresh_position(why,seconds=6):
            mark=len(log())
            def sample():
                rows=list(observations(log()[mark:]))
                return rows[-1] if rows else None
            return nav.wait(sample,why,seconds)
        for attempt in range(56):
            before=nav.pose()
            x,y,z=before[:3]
            delta=[dest[0]-x,dest[1]-z];axis=int(abs(delta[1])>abs(delta[0]))
            if inside(before):
                if inside(fresh_position("actual waypoint position not refreshed")):
                    last_waypoint=tuple(cell)
                    return
                continue
            jumping=cell[1]>.2+y
            same_level=abs(y-cell[1])<.15
            # General loaded tunnel route: continuously steer the *actual*
            # 2-D goal vector on same-height cardinal transitions. A constant
            # yaw error of .016 rad previously drifted east/west movement
            # across the lane edge. On an inside corner, the production
            # swept AABB naturally slides along the open component until the
            # orthogonal clearance is restored. If two observed pulses don't
            # move the goal-distance, choose a real orthogonal correction.
            vector_mode=not jumping and (centered or (same_level and lane is not None))
            mode='vector' if vector_mode else 'cardinal'
            if vector_mode and lane is not None and no_progress>=2 and abs(delta[1-lane])>.17:
                axis=1-lane;vector_mode=False;mode='orthogonal-lane-recovery'
            d=delta[axis]
            distance=math.hypot(*delta)
            if distance<.025:
                time.sleep(.28);continue
            if vector_mode:
                key='w'
                heading=math.atan2(delta[0],-delta[1])
                duration=min(.15 if centered else .27,pulse_cap,max(.035,distance/4.5))
            else:
                if abs(d)<.035:time.sleep(.28);continue
                key=('d' if d>0 else 'a') if axis==0 else ('s' if d>0 else 'w')
                heading=0.
                duration=min(pulse_cap,max(.035,abs(d)/4.5))
            if no_progress:
                duration=max(duration,min(.27,.120+.035*(no_progress-1)))
            if jumping:
                nav.aim(0.,0.)
                sign=1 if d>0 else -1
                nav.key('space',True);nav.key(key,True)
                duration=1.10
                try:
                    until=time.monotonic()+duration
                    while time.monotonic()<until:
                        now=nav.pose()
                        coordinate=now[0 if axis==0 else 2]
                        if (coordinate-dest[axis])*sign>=-.19 and now[1]>=cell[1]-.1:
                            break
                        time.sleep(.035)
                finally:
                    nav.key(key,False);nav.key('space',False)
            else:
                # Normal keyboard and mouse only; never assign an angle.
                nav.aim(heading%(2*math.pi),0.)
                nav.press(key,duration)
            after=fresh_position(f"no new native position after {key} hold")
            motion=math.hypot(after[0]-x,after[2]-z)
            remainder=[dest[0]-after[0],dest[1]-after[2]]
            progress=_goal_progress(delta,remainder)
            with nav_steps.open('a',encoding='utf8') as f:
                f.write(json.dumps(dict(cell=cell,centered=centered,before=before[:5],after=after[:5],
                    key=key,heading=heading,lane_axis=lane,mode=mode,hold=duration,jumping=jumping,
                    motion=motion,goal_progress=progress,no_progress=no_progress))+"\n")
            if progress<.012:
                no_progress+=1
            else:no_progress=0
            crossed=any(d*r<0 for d,r in zip(delta,remainder))
            if crossed and progress<.04 and motion>.02 and not inside(after):
                pulse_cap=max(.045,min(.27,duration*.65))
                # A real overshoot needs a shorter pulse, not escalation
                # just because its final error didn't shrink.
                no_progress=0
            else:pulse_cap=.27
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
            select(slot);hold_dig(c,slot,key)
            broken+=1;time.sleep(.3)
        elif kind=='place':
            c,support,slot,_=v;select(slot)
            feet=nav.pose()[:3]
            if _body_overlaps_target(feet,c):
                # Linux run 51990596277: a legal ray to [-14,-7,-13]
                # could not place the furnace at [-14,-6,-13] because
                # native feet z=-13.2669 extended into it by 0.0331.
                # Preserve the body's actual collision, and move to the
                # supported cell centre using the same physical keys.
                assert abs(feet[1]-round(feet[1]))<.12,feet
                stand=[math.floor(feet[0]),round(feet[1]),math.floor(feet[2])]
                walk(stand,centered=True)
                assert not _body_overlaps_target(nav.pose()[:3],c),(c,nav.pose())
            label=f'place-{c}'
            ready_world(label,support,slot,c)
            assert not _body_overlaps_target(nav.pose()[:3],c),(c,nav.pose())
            at=len(log());pointer.tap('right',label)
            def placed():
                rows=[line for line in _complete(log()[at:]).splitlines()
                      if line.startswith('Atomic ordinary placement:')]
                if not rows:return None
                assert len(rows)==1 and rows[0].startswith(f'Atomic ordinary placement: slot={slot} ') and rows[0].endswith(f'anchor={support} cell={c} changed=true'),(c,support,rows,nav.pose())
                return True
            nav.wait(placed,f'exact accepted placement {c}',8)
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
            # Read only the ordinary disposable save, created through UI.
            old_slot=selected
            stock=nav.save_and_reopen();stock_counts=_smelt_stock(stock,c,transfers)
            (out/'armor-smelt-stock.json').write_text(json.dumps({"counts":stock_counts,"slots":stock["slots"],"thermal":stock["thermal"]},indent=2))
            selected=None;select(old_slot)
            open_panel(c,True)
            for j,(src,n,_) in enumerate(transfers):
                smelt_click(*source(src))
                for _ in range(n):smelt_click(105,41 if j==0 else 93,True)
                smelt_click(*source(src))
            close()
            loaded=nav.save_and_reopen()
            (out/'armor-smelt-loaded.json').write_text(json.dumps({"slots":loaded["slots"],"thermal":loaded["thermal"]},indent=2))
            smelt_receipt=_smelt_loaded(loaded,c,transfers,stock_counts)
            selected=None;select(old_slot)
            wait_mark=len(log());wait_started=time.monotonic()
            def wait_receipt(success):
                duration=time.monotonic()-wait_started
                text=_complete(log()[wait_mark:])
                samples=[json.loads(line.removeprefix("Atomic world clock: "))
                         for line in text.splitlines() if line.startswith("Atomic world clock: ")]
                receipt={"success":success,"wall_seconds":duration,"deadline_seconds":100,
                         "actual_produced_total":sum(map(int,re.findall(r'Atomic normal furnace: produced (\d+)',log()))),
                         "actual_aggregates":samples,
                         "aggregate_ticks":sum(x["ticks"] for x in samples),
                         "aggregate_elapsed_ms":sum(x["elapsed_ms"] for x in samples),
                         "boundary_note":"First complete 1s aggregate can start before the wait; final incomplete aggregate is not reported. These sums are not exact boundary-aligned counts."}
                (out/'armor-smelt-wait.json').write_text(json.dumps(receipt,indent=2))
                return receipt
            try:
                nav.wait(lambda:sum(map(int,re.findall(r'Atomic normal furnace: produced (\d+)',log())))>=4,'four ingots from natural copper',100)
            except RuntimeError:
                wait_receipt(False)
                # Do not extend or turn the failed wait into a success.
                # Ordinary save/quit in this disposable QA profile gives
                # the actual terminal input/fuel/cook/output clocks.
                try:
                    produced=sum(map(int,re.findall(r'Atomic normal furnace: produced (\d+)',log())))
                    terminal=nav.save_and_quit()
                    (out/'armor-smelt-timeout-readonly.json').write_text(json.dumps({
                        "produced_at_timeout":produced,"thermal_after_diagnostic_save":terminal["thermal"],
                        "clock_receipts":[line for line in log().splitlines()
                                          if line.startswith("Atomic world clock: ")][-130:],
                    },indent=2))
                except Exception as diagnostic_error:
                    (out/'armor-smelt-timeout-diagnostic-error.txt').write_text(repr(diagnostic_error))
                raise
            smelt_wait=wait_receipt(True)
            open_panel(c,True);smelt_click(215,67);close()
        elif kind=='equip':
            before=nav.save_and_reopen();assert_gear(before,False)
            source_id=next(i for i,a in enumerate(before['slots']+before.get('storage',[])) if a and a['item']==BOOTS)
            assert source_id==v[0], ('headless/native item route differs',source_id,v[0])
            nav.frame('armor-01-crafted-not-equipped')
            assert read_armor(out/'armor-01-crafted-not-equipped.png')==[0]*10
            open_panel();click(*source(source_id));click(293,46) # chest must reject boots
            click(293,83);nav.frame('armor-02-in-feet-slot')
            hover_receipt=armor_hover(nav,'armor-equipped-hover')
            close()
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
    return {'seed':2,'os_input_digs':broken,'armor_points':[0,1,1,0],'slot':'feet','earned_item':BOOTS,'hover_receipt':hover_receipt,'smelt_loaded':smelt_receipt,'smelt_wait':smelt_wait,'route':'empty spawn -> tree -> picks -> copper -> furnace -> boots -> equip -> reopen -> unequip -> reopen'}


def replay_smelt_evidence(windows_zip, linux_zip):
    """Offline checks on the original 2c22c839 Windows red and Linux green.
    Real native logs only; no reconstruction of missing historical save state,
    no simulated GUI input, and no claim of rerunning the physical route.
    """
    import hashlib
    import zipfile

    cases = [(windows_zip,
              "7869f46ff1565c8aea9ff25cbe1c0f6507fb3323e86612af84adcc7db6186fda",
              3, 4),
             (linux_zip,
              "66725102110f503d78185085718e815c5f4d183223ad5cab2a933d12c4825a30",
              4, 0)]
    for path, digest, ingots, collapsed in cases:
        assert hashlib.sha256(Path(path).read_bytes()).hexdigest() == digest
        with zipfile.ZipFile(path) as archive:
            text = archive.read("events-tail.txt").decode("utf8")
            panel = text.split("Atomic normal furnace: opened", 1)[1].split("Atomic container closed", 1)[0]
            rows = [r for r in panel.splitlines() if r.startswith("Atomic native pointer edge:") and "switched=false" in r]
            same = [r for r in rows if "right_pressed=true right_released=true right_down=false" in r]
            held = [r for r in rows if "right_pressed=true right_released=false right_down=true" in r]
            release = [r for r in rows if "right_pressed=false right_released=true right_down=false" in r]
            assert len(same) == collapsed and len(held) == 7-collapsed and release
            assert all(not _panel_mouse_edge(r+"\n", "right", True)
                       and not _panel_mouse_edge(r+"\n", "right", False) for r in same)
            assert all(_panel_mouse_edge(r+"\n", "right", True)
                       and not _panel_mouse_edge(r+"\n", "right", False) for r in held)
            assert all(_panel_mouse_edge(r+"\n", "right", False)
                       and not _panel_mouse_edge(r+"\n", "right", True) for r in release)
            assert sum(map(int, re.findall(r"Atomic normal furnace: produced (\d+)", text))) == ingots
            print(f"{Path(path).name}: {len(held)} independent press frames, "
                  f"{len(same)} ambiguous combined frames rejected, actual ingots={ingots}")


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description="Replay exact archived furnace input evidence; no native input.")
    parser.add_argument("windows_zip")
    parser.add_argument("linux_zip")
    args = parser.parse_args()
    replay_smelt_evidence(args.windows_zip,args.linux_zip)
