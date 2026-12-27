"""Native food acquisition, small crafting UI and owned-block fall.
Seed and waypoints come from the actual collision/ray/pickup replay
food264_seed2792_route. No injected inventory, terrain or health.
"""
import math
import json
import os
import re
import time
from pathlib import Path
from atomic_sight264 import observations

SEED=2792

def inventory_panel_slots(path):
    """Read actual NormalLayout backpack recess pixels, not an input log.

    At this point the ordinary Hands overlay has been requested. Windows
    may return a previous swap's world image before that overlay presents.
    These fifteen spread-out corners lie outside the item picture/count.
    Both normal and hovered recesses are opaque; require a coherent grid.
    """
    from PIL import Image
    with Image.open(path) as raw: img=raw.convert('RGB')
    w,h=img.size
    scale=max(.01,min((w-14)/320,(h-14)/232,2))
    x,y=(w-320*scale)/2,(h-232*scale)/2
    colors=((54,58,77),(83,87,107))
    return sum(any(max(abs(a-b) for a,b in zip(img.getpixel((
        round(x+(29+29*col+2)*scale),round(y+(118+26*row+2)*scale))),color))<=2
        for color in colors) for row in range(3) for col in (0,2,4,6,8))


def capture_visible_inventory(nav, label, seconds=12):
    """Wait on a real presented panel, then keep its original native PNG.

    This is not a retry of input and does not accept a world frame on the
    strength of a menu-open event. Keep stale captures for failure evidence.
    """
    attempt=0
    scores=[]
    last_at=0.
    def presented():
        nonlocal attempt,last_at
        now=time.monotonic()
        if now-last_at<.30:return None
        last_at=now
        attempt+=1
        frame=nav.frame(f'{label}-presentation-{attempt:02d}')
        score=inventory_panel_slots(frame)
        scores.append(score)
        if score>=13:
            # Rename only; the real PNG bytes are never changed.
            final=frame.with_name(label+'.png')
            frame.rename(final)
            return (final, scores)
        return None
    return nav.wait(presented,f'ordinary inventory was not actually presented after {label}',seconds)


def stock_mushroom_crop(path, *, inventory=False):
    """Actual slot-zero pixels must sample the existing Atelier brown cutout.
    Use only fully opaque source interiors, away from the count overlay. The
    bounded ±1 screen pixel alignment accounts for native raster rounding.
    No image used for proof is painted or modified.
    """
    from PIL import Image
    import hashlib
    with Image.open(Path(__file__).resolve().parent.parent/'atomic-client/assets/atelier/nature.png') as atlas:
        source=atlas.convert('RGBA').crop((64,128,128,192))
    with Image.open(path) as raw: img=raw.convert('RGB')
    w,h=img.size
    if inventory:
        scale=max(.01,min((w-14)/320,(h-14)/232,2))
        cx=(w-320*scale)/2+41*scale;cy=(h-232*scale)/2+216*scale
        side=18*scale
    else:
        scale=max(1,min(8,math.floor(min(w/320,h/240))))
        scale=min(scale,(w-4)/182,h/23)
        cx=math.floor((w-182*scale)/2)+11*scale
        cy=max(0,math.floor(h-23*scale))+11*scale
        side=14*scale
    x0,y0=cx-side/2,cy-side/2
    samples=[]
    for y in range(math.ceil(y0)+1,math.floor(y0+side)-1):
        for x in range(math.ceil(x0)+1,math.floor(x0+side)-1):
            if x>=cx and y>=cy:continue # count digits
            u=math.floor(64*(x+.5-x0)/side);v=math.floor(64*(y+.5-y0)/side)
            if not (1<=u<=62 and 1<=v<=62):continue
            candidates=[source.getpixel((u+du,v+dv)) for du in (-1,0,1) for dv in (-1,0,1)]
            if any(c[3]!=255 for c in candidates):continue
            samples.append((x,y,[c[:3] for c in candidates]))
    assert len(samples)>=30, ('too few source foreground witnesses',len(samples),path)
    def matches(offset_x,offset_y):
        return sum(any(max(abs(a-b) for a,b in zip(img.getpixel((x+offset_x,y+offset_y)),color))<=4
                       for color in palette) for x,y,palette in samples)
    matched=max(matches(dx,dy) for dx in (-1,0,1) for dy in (-1,0,1))
    ratio=matched/len(samples)
    assert ratio>=.85, ('brown mushroom did not render its existing RGBA cutout',path,matched,len(samples),ratio)
    return {'frame':Path(path).name,'region':[x0,y0,side,side],'foreground_match':round(ratio,4),
            'sample_count':len(samples),'source_rgba_sha256':hashlib.sha256(source.tobytes()).hexdigest()}


# Player::body uses a +/-0.3 horizontal extent. Sight prints four decimals;
# expand by .0001 for the rounded-position uncertainty, never accept a
# corner that could overlap a neighboring column. This is intentionally a
# square footprint, not an arbitrary radial distance from its center.
BODY_WITNESS_HALF = .3001


def footprint_in_column(pose, cell):
    px, _, pz = pose[:3]
    x, _, z = cell
    return all(math.floor(cx) == x and math.floor(cz) == z
               for cx in (px-BODY_WITNESS_HALF, px+BODY_WITNESS_HALF)
               for cz in (pz-BODY_WITNESS_HALF, pz+BODY_WITNESS_HALF))


def settled_footprint(poses, cell, *, require_support_ray=True):
    """Four fresh, stable native positions at the requested level.

    A real downward ray must also see the supporting neighbor for the
    final verdict. Turning the camera changes no world or player state.
    """
    poses = poses[-4:]
    x, y, z = cell
    return (len(poses)==4
            and all(abs(p[1]-y)<.04 and footprint_in_column(p,cell) for p in poses)
            and max(math.dist(p[:3],poses[-1][:3]) for p in poses)<.035
            and (not require_support_ray or all(p[4]<-1.45 and tuple(p[5:])==(x,y-1,z)
                                                for p in poses)))


def step_heading(px, pz, cell, observed_step=None):
    """Physical feedback for coarse native frame quanta near a column.

    On slow Windows frames the smallest attempted key press can move .45
    blocks. If a straight correction would overshoot both safe bounds, try
    an angled W-only impulse whose measured-length projection can fit.
    This is a camera/input choice; no direct pose/velocity edits.
    """
    x,_,z=cell;x+=.5;z+=.5
    dx,dz=x-px,z-pz
    heading=math.atan2(dx,-dz)%(2*math.pi)
    d=math.hypot(dx,dz)
    if observed_step is None or not (0.<d<.45 and observed_step>d):
        return heading
    def score(angle):
        nx=px+observed_step*math.sin(angle)
        nz=pz-observed_step*math.cos(angle)
        return max(abs(nx-x),abs(nz-z)),math.hypot(nx-x,nz-z)
    angles=[heading+math.radians(a) for a in (0,15,-15,25,-25,35,-35,45,-45,60,-60)]
    return min(angles,key=score)%(2*math.pi)


def applied_walk(text):
    """Only fully written post-physics receipts. A buffered OS event alone is not movement."""
    for line in text.split("\n")[:-1]:
        if not line.startswith("Atomic walk input: "):continue
        fields=line[19:].split()
        if len(fields)!=4 or fields[0] not in ("0","1"):continue
        try: xyz=tuple(map(float,fields[1:]))
        except ValueError: continue
        if all(map(math.isfinite,xyz)):yield int(fields[0]),xyz


def complete_receipts(text):
    return [row.rstrip("\r") for row in text.split("\n")[:-1]]


def receipt_mark(text):
    # A buffered partial line is not proof of any action. Keep its start in
    # the next interval rather than dropping a late, unexpected receipt.
    return text.rfind("\n")+1


def placement_prefix(slot,item,anchor,target):
    return f"Atomic ordinary placement: slot={slot} item={item} anchor={list(anchor)} cell={list(target)} changed="


def one_placement_receipt(text,slot,item,anchor,target):
    rows=complete_receipts(text)
    edges=[r for r in rows if r.startswith("Atomic native pointer edge:") and "right_pressed=true" in r]
    actions=[r for r in rows if r.startswith("Atomic ordinary placement:")]
    prefix=placement_prefix(slot,item,anchor,target)
    assert len(edges)<=1 and len(actions)<=1,("multiple actual edges/placements for one physical request",edges,actions)
    assert all(a in (prefix+"true",prefix+"false") for a in actions),("unexpected placement contact",prefix,actions)
    if edges:
        press=edges[0]
        flags=("left_pressed=false","left_down=false","right_pressed=true right_released=false right_down=true",
               "bind_use_pressed=true bind_use_down=true","captured=true switched=false active=true",
               f"slot={slot} ","food_handled=false",f"target=Some(({list(anchor)}, Some({list(target)})))")
        assert all(f in press for f in flags),("wrong/collapsed actual placement press",prefix,press)
    if not actions:return None
    assert len(edges)==1 and rows.index(edges[0])<rows.index(actions[0]),("missing actual press before transaction",edges,actions)
    return {"changed":actions[0]==prefix+"true","press":edges[0],"placement":actions[0]}


def one_placement_release(text):
    rows=complete_receipts(text)
    edges=[r for r in rows if r.startswith("Atomic native pointer edge:")]
    actions=[r for r in rows if r.startswith("Atomic ordinary placement:")]
    assert not actions and not any("right_pressed=true" in r for r in edges),("unexpected placement or new press before release",actions,edges)
    release=[r for r in edges if "right_released=true" in r]
    assert len(release)<=1,("duplicate actual release",release)
    if not release:return None
    assert all(f in release[0] for f in ("right_pressed=false right_released=true right_down=false",
        "bind_use_pressed=false bind_use_down=false","captured=true switched=false active=true")),("wrong actual release",release)
    return release[0]


def hotbar_receipts(text):
    prefix="Atomic hotbar state: "
    return [json.loads(r[len(prefix):]) for r in complete_receipts(text) if r.startswith(prefix)]


def selected_count(frame,slot,key):
    assert frame['mode']=='survival' and frame['selected']==slot,("unexpected selected slot",slot,frame)
    stack=frame['slots'][slot]
    if stack is None:return 0
    assert stack['item']==key and type(stack['count']) is int and stack['count']>0,("unexpected actual selected stack",key,stack)
    return stack['count']


def current_selected_count(text,slot,key):
    prefix="Atomic hotbar state: "
    row=next((r for r in reversed(complete_receipts(text)) if r.startswith(prefix)),None)
    if row is None:return None
    frame=json.loads(row[len(prefix):])
    if frame['selected']!=slot:return None
    return selected_count(frame,slot,key)


def placement_count_receipt(text,slot,key,before,changed):
    # All actual submitted snapshots after the request must be consistent.
    # A late pre-edit frame is allowed before, never after, the exact debit.
    after=before-int(changed)
    saw_after=not changed
    for row in hotbar_receipts(text):
        count=selected_count(row,slot,key)
        assert count==after or (changed and not saw_after and count==before),("unexpected actual placement count",before,after,count)
        if count==after:saw_after=True
    return after if saw_after else None


def observed_forward(nav, lines, out, cell, before, heading, distance, jump):
    """Drive physical Windows keys until the ordinary controller consumes them.
    Real-time durations are only hard bounds on a stalled poll, not a movement
    model. Shorter pulses must still have at least one applied key-down frame.
    """
    x,y,z=before[:3]
    projection=lambda q:(q[0]-x)*math.sin(heading)-(q[2]-z)*math.cos(heading)
    desired=min(.80,max(.045,distance-.065))
    mark=len(lines());start=time.monotonic();consumed=None;goal=False
    if jump:nav.key("space",True)
    nav.key("w",True)
    try:
        while time.monotonic()-start<2.5:
            for down,q in applied_walk(lines()[mark:]):
                if not down:continue
                consumed=q
                if projection(q)>=desired:
                    goal=True;break
            if goal:break
            # A jump/obstacle can prevent motion. Limit every real hold;
            # use fresh traces to steer again; never accept stillness.
            if consumed is not None and time.monotonic()-start>.75:break
            time.sleep(.018)
    finally:
        nav.key("w",False)
        if jump:nav.key("space",False)
    def release():
        return next((q for down,q in applied_walk(lines()[mark:]) if down==0),None)
    released=nav.wait(release,f"no physical forward-up frame after {cell}: before={before[:3]} down={consumed}",seconds=5) if consumed is not None else None
    with (Path(out)/"food-walk-steps.jsonl").open("a",encoding="utf8") as trace:
        trace.write(json.dumps(dict(cell=cell,start=before[:3],down_pose=consumed,release_pose=released,goal=goal,requested_blocks=desired,wall_seconds=round(time.monotonic()-start,3)))+"\n")
    if released is None:
        raise AssertionError(("Windows game did not consume real forward input even once",cell,before[:3]))
    return released


def run(gui,win,log,out,win32,nav):
    def lines():
        return log() if callable(log) else Path(log).read_text(encoding="utf8",errors="replace")
    def event(text,base=0,seconds=35):
        return nav.wait(lambda:lines().count(text)>base,f"missing {text}",seconds=seconds)
    def xyzo():
        p=nav.pose()
        return p[0],p[1],p[2],p[3],p[4]
    def aim_point(x,y,z,cell=None):
        px,py,pz,_,_=xyzo()
        dx,dy,dz=x-px,y-py-1.62,z-pz
        nav.aim(math.atan2(dx,-dz)%(2*math.pi),math.atan2(dy,math.hypot(dx,dz)),cell)
    def supported_center(cell,seconds=9):
        # Verify actual support, not a plausible coordinate. The ray looks
        # nearly vertically down at the exact neighbor, including on planks.
        nav.aim(0.,-1.50)
        start=len(lines())
        nav.wait(lambda:settled_footprint(list(observations(lines()[start:])),cell),
                 f"no stable grounded footprint and support ray for {cell}",seconds=seconds)
    def walk(cell,settle=False):
        x,y,z=cell
        x+=.5;z+=.5
        observed_step=None
        for retry in range(18):
            px,py,pz,_,_=xyzo()
            dx,dz=x-px,z-pz
            d=math.hypot(dx,dz)
            in_column=footprint_in_column((px,py,pz),cell)
            if settle and in_column and abs(py-y)<.04:
                # The footprint may be at a legal noncentered position:
                # actual Win32 z=12.6986 fits, while z=12.2512 does not.
                # The exact level, fresh stable samples and downward ray
                # remain mandatory for both the base and each pillar layer.
                supported_center(cell)
                return
            if not settle and d<.24 and abs(py-y)<.14:
                return
            descending=py-y>.14
            if (not settle and d<.24 and not descending) or (settle and in_column and not descending and abs(py-y)<=.14):
                time.sleep(.22)
                continue
            if descending and in_column:
                # Four body corners are in the lower column, so allow the
                # real gravity tick to settle. Never accept the old y=18
                # ledge as the requested y=17, even if the center is close.
                time.sleep(.42)
                continue
            heading=step_heading(px,pz,cell,observed_step if settle else None)
            nav.aim(heading,0.)
            jump=y-py>.5
            if win32:
                # A short down/up pair can arrive between two software-GPU
                # frames; use the post-physics witness instead of blind sleeps.
                observed_forward(nav,lines,out,cell,(px,py,pz),heading,d,jump)
            else:
                if jump:nav.key("space",True)
                try:nav.press("w",seconds=min(.24,max(.04,d/4.5)))
                finally:
                    if jump:nav.key("space",False)
            if jump or descending:time.sleep(.45)
            elif not settle and not win32:time.sleep(.10)
            if settle or win32:
                # Use a NEW complete sight receipt after key release. A
                # stale sample cannot steer the next reverse impulse.
                start=len(lines())
                q=nav.wait(lambda: (rows[-1] if (rows:=list(observations(lines()[start:]))) else None),
                           f"no fresh released-movement pose for {cell}",seconds=5)
                moved=math.hypot(q[0]-px,q[2]-pz)
                if d<.45 and .045<=moved<=.65:
                    observed_step=moved
        raise AssertionError(("ordinary waypoint not reached",cell,nav.pose()))
    def collect(cell,kind,route,offset=(.5,.5,.5)):
        for c in route:walk(c)
        x,y,z=cell
        aim_point(x+offset[0],y+offset[1],z+offset[2],cell)
        break_key=f"Atomic GUI ordinary broken: {kind} at [{x}, {y}, {z}]"
        pickup="Atomic GUI ordinary pickup:"
        b=lines().count(break_key);n=lines().count(pickup)
        nav.mouse("left",True)
        try:event(break_key,b)
        finally:nav.mouse("left",False)
        # Releasing LMB is material: never hold it blindly over the next block.
        event(pickup,n)
    collect((2,17,13),"Brown Mushroom",[(1,14,5),(2,14,5),(2,15,6),(2,15,7),(2,16,8),(2,17,9),(2,17,10)])
    collect((1,17,14),"Brown Mushroom",[(2,17,11),(2,17,12)])
    collect((0,17,15),"atomic:wood",[(2,17,13)])
    collect((0,18,15),"atomic:wood",[(2,17,14)])
    collect((0,19,15),"atomic:wood",[(1,17,14)])
    collect((6,19,12),"atomic:wood",[(2,17,14),(3,18,14),(4,19,14)],offset=(.1,.5,.25))
    nav.press("1") # actual acquired mushroom slot; no inventory mutation
    event("Atomic first-person carried sprite presented: item=brown_mushroom",seconds=8)
    time.sleep(.3)
    mushroom_art={"hotbar":stock_mushroom_crop(nav.frame("food-earned-ingredients"))}
    uploaded="Atomic GUI texture upload: item/brown_mushroom.png 64x64 rgba="+mushroom_art["hotbar"]["source_rgba_sha256"]
    assert uploaded in lines(), "actual mushroom upload did not use the exact source RGBA"

    # Native NormalLayout scale and exact center coordinates on 1000×680.
    def hot(i):return (262+58*i,540)
    def ing(i,side=2):return ((442 if side==2 else 390)+52*(i%3),192+52*(i//3))
    output=(624,242)
    def click(p,button="left"):
        nav.click(p[0],p[1],button=button)
        time.sleep(.14)
    def open_hands():
        s="Atomic survival inventory: Hands";n=lines().count(s)
        nav.press("e");event(s,n)
    def close():
        s="Atomic survival inventory: closed";n=lines().count(s)
        nav.press("e");event(s,n)
    def craft_output(label,count=1):
        s=f"Atomic survival craft: {label} x{count}";n=lines().count(s)
        click(output);event(s,n)
    # Hot0 two mushrooms, hot1 four logs. Four outputs consume all logs.
    open_hands()
    visible, panel_scores = capture_visible_inventory(nav,"food-earned-mushroom-inventory")
    # Once the panel really exists, require exactly the original source-pixel
    # proof; a visible inventory with a missing mushroom still fails.
    mushroom_art["inventory"]=stock_mushroom_crop(visible,inventory=True)
    mushroom_art["inventory"]["panel_recess_scores"]=panel_scores
    click(hot(1));click(ing(0))
    for _ in range(4):craft_output("Planks",4)
    click(hot(1))
    click(hot(1))
    for i in (0,1,3,4):click(ing(i),"right")
    click(hot(1));craft_output("Crafting table");click(hot(2))
    close()
    # Independently check what normal inventory clicks actually committed. Do not
    # add/move any content through the save; reopen normally, then select it.
    earned=nav.save_and_reopen()
    actual=[i for i,stack in enumerate(earned["slots"]) if stack and stack["item"]=="atomic:crafting_table" and stack["count"]==1]
    assert actual==[2],("earned table not in the expected real slot",earned["slots"],earned.get("storage"))
    assert sum(s["count"] for s in earned["slots"]+earned.get("storage",[]) if s and s["item"]=="atomic:planks")==12
    from atomic_win_pointer import PhysicalPointer
    pointer=PhysicalPointer(nav,win,out,win32,"food")
    guard_aim=pointer.guard_aim
    def real_use_down(label):pointer.down("right",label)
    def real_use_up(label):pointer.up("right",label)
    def tap_use(seconds=.16,label="tap"):pointer.tap("right",label,seconds)
    def ray_tag(slot,item,anchor,target):
        fmt=lambda cell: ",".join(map(str,cell))
        return f"Atomic placement ray: slot={slot} item={item} anchor={fmt(anchor)} neighbor={fmt(target)}"
    def complete_lines(start):
        return complete_receipts(lines()[start:])
    def fresh_ray(tag,start,seconds=5):
        def matches():
            rows=[r for r in complete_lines(start)
                  if r.startswith("Atomic placement ray:")]
            return rows and rows[-1]==tag
        nav.wait(matches,"no current selected/anchor/neighbor: "+tag,seconds=seconds)
    def placement_status(slot,item,anchor,target,start):
        prefix=placement_prefix(slot,item,anchor,target)
        seen=[r for r in complete_lines(start) if r.startswith("Atomic ordinary placement:")]
        assert all(r.startswith(prefix) for r in seen), ("unexpected placement contact",prefix,seen)
        assert sum(r.startswith(prefix+"true") for r in seen)<=1, ("duplicate placement",seen)
        return True if any(r.startswith(prefix+"true") for r in seen) else False
    def wait_selected_count(slot,key,count):
        nav.wait(lambda:current_selected_count(lines(),slot,key)==count,
                 f"no exact actual selected slot {slot} {key} count {count}",seconds=5)
    def request_placement(slot,item,key,anchor,target,before,label,on_success=None):
        # Never send another OS press while the previous request is in
        # flight. At low FPS even a nominally long tap may still be buffered.
        assert current_selected_count(lines(),slot,key)==before,(label,"wrong pre-request count",before)
        mark=receipt_mark(lines())
        try:
            real_use_down(label)
            receipt=nav.wait(lambda:one_placement_receipt(lines()[mark:],slot,item,anchor,target),
                 f"no consumed actual placement request for {label}",seconds=5)
            if receipt['changed'] and on_success:on_success()
        finally:
            release_at=receipt_mark(lines())
            real_use_up(label)
        released=nav.wait(lambda:one_placement_release(lines()[release_at:]),
                f"no separate actual placement button-up for {label}",seconds=5)
        after=before-int(receipt['changed'])
        nav.wait(lambda:placement_count_receipt(lines()[mark:],slot,key,before,receipt['changed']) is not None,
                 f"no actual post-present placement inventory debit for {label}",seconds=5)
        assert current_selected_count(lines(),slot,key)==after,(label,"wrong post-request count",after)
        assert one_placement_receipt(lines()[mark:],slot,item,anchor,target)==receipt
        with (Path(out)/"food-placement-requests.jsonl").open("a",encoding="utf8") as proof:
            proof.write(json.dumps(dict(label=label,slot=slot,item=item,anchor=anchor,target=target,
                count_before=before,count_after=after,release=released,**receipt)) + "\n")
        return receipt['changed']
    # No artificial table or inventory injection. The actual placement result
    # must identify the earned item, anchor, neighbor and exact changed=true.
    # A single physical RMB may be missed while a fresh window is acquiring
    # input after reopening (observed on the native Windows runner); a bounded
    # retry requires a *new* still-held/aimed receipt, never clicks a placed table.
    at=len(lines());nav.press("3",seconds=.25)
    anchor=(4,18,15);table=(4,19,15)
    px,py,pz,_,_=xyzo()
    dx,dy,dz=4.5-px,18.999-py-1.62,15.5-pz
    nav.aim(math.atan2(dx,-dz)%(2*math.pi),math.atan2(dy,math.hypot(dx,dz)))
    tag=ray_tag(2,"Crafting table",anchor,table)
    fresh_ray(tag,at,seconds=8)
    wait_selected_count(2,"atomic:crafting_table",1)
    place_at=receipt_mark(lines())
    for attempt in range(5):
        if placement_status(2,"Crafting table",anchor,table,place_at):
            break
        # Fresh same-table evidence ensures no second placement after depletion.
        guard_aim("earned-table",anchor)
        fresh_ray(tag,receipt_mark(lines()),seconds=5)
        if request_placement(2,"Crafting table","atomic:crafting_table",anchor,table,1,"earned-table"):
            break
    assert placement_status(2,"Crafting table",anchor,table,place_at),"earned table was not placed on the verified support"
    aim_point(4.5,19.5,15.5,(4,19,15))
    n=lines().count("Atomic survival inventory: Workbench")
    guard_aim("open-workbench",table)
    tap_use(.13,"open-workbench")
    event("Atomic survival inventory: Workbench",n)
    click(hot(1))
    for i in (0,2,4):click(ing(i,3),"right")
    click(hot(1));craft_output("bowl",4);click(hot(2))
    close()
    open_hands()
    click(hot(0));click(ing(0),"right");click(ing(1),"right")
    click(hot(2));click(ing(3),"right");click(hot(2))
    craft_output("mushroom_stew");click(hot(0))
    close()
    nav.frame("food-crafted-stew")
    # Full hunger must refuse consuming the earned stew. Aim above the table.
    nav.press("1");nav.aim(0.,1.1)
    starts=lines().count("Atomic survival food start:")
    finishes=lines().count("Atomic survival food complete:")
    guard_aim("full-food-refusal")
    try:
        real_use_down("full-food-refusal");time.sleep(2.)
    finally:real_use_up("full-food-refusal")
    assert lines().count("Atomic survival food start:")==starts, "ate while full"
    assert lines().count("Atomic survival food complete:")==finishes
    # Ordinary pillar built entirely from the nine earned remaining planks.
    for c in [(3,18,14),(3,18,13)]:walk(c)
    walk((3,17,12),settle=True)
    nav.press("2")
    wait_selected_count(1,"atomic:planks",9)
    for y in range(17,26):
        anchor=(3,y-1,12);target=(3,y,12)
        # Looking almost vertically keeps the exact top face under the eye
        # throughout the jump. Do not return early on merely hitting its block.
        nav.aim(0.,-1.50)
        tag=ray_tag(1,"Planks",anchor,target)
        fresh_ray(tag,len(lines()))
        began=receipt_mark(lines())
        count_before=26-y
        for attempt in range(5):
            if placement_status(1,"Planks",anchor,target,began):
                break
            # Wait for an actual rested player at the previous layer before
            # repeating a rejected physical jump, never count apex as support.
            supported_center((3,y,12),seconds=9)
            guard_aim(f"pillar-{y}",anchor)
            fresh_ray(tag,len(lines()))
            nav.key("space",True)
            try:
                # Start before the narrow legal window. Previous script
                # waited for y>y+1.01 from a .24s sight sample, then pressed;
                # CI observed y+1.142 at the sample but the click was too late.
                # A normal player can repeatedly press use during one jump.
                nav.wait(lambda:xyzo()[1]>y+.35,
                        f"jump did not begin for owned block {y}",seconds=5)
                for tap in range(6):
                    if placement_status(1,"Planks",anchor,target,began):
                        break
                    # Each new request after a rejected one needs a new live
                    # same-anchor ray. A successful one releases Jump before
                    # waiting for the independently consumed RMB-up frame.
                    if tap: fresh_ray(tag,receipt_mark(lines()),seconds=5)
                    if request_placement(1,"Planks","atomic:planks",anchor,target,count_before,
                                         f"pillar-{y}",on_success=lambda:nav.key("space",False)):
                        break
            finally:
                nav.key("space",False)
                nav.mouse("right",False)
            if placement_status(1,"Planks",anchor,target,began):
                break
            supported_center((3,y,12),seconds=9)
        # Require an exact positive placement transaction, PLUS four
        # successive physical sight samples at the new supported level.
        assert placement_status(1,"Planks",anchor,target,began),f"no successful owned plank placement at {y}"
        supported_center((3,y+1,12),seconds=9)
    nav.frame("food-owned-plank-pillar")
    walk((2,17,12),settle=True)
    vitals_re=r"Atomic survival vitals: health=([0-9.]+) food=(\d+) saturation=([0-9.]+) exhaustion=([0-9.]+)"
    def vitals():return [(float(h),int(f),float(s),float(e)) for h,f,s,e in re.findall(vitals_re,lines())]
    hurt=nav.wait(lambda:next((v for v in vitals() if 0<v[0]<20),None),"owned pillar did not cause real fall damage",seconds=8)
    hungry=nav.wait(lambda:next((v for v in reversed(vitals()) if v[1]<20),None),"real donor hunger did not deplete",seconds=40)
    nav.frame("food-hungry-after-owned-fall")
    nav.press("1");nav.aim(0.,.8)
    # Press/release before completion, confirm cancellation rather than consumption.
    n=lines().count("Atomic survival food start: mushroom_stew")
    c=lines().count("Atomic survival food cancelled")
    prove_pose=os.environ.get("ATOMIC_CAPTURE_FOOD_POSE")=="1"
    visual=None
    pre=mid=post=None
    pose_end=lines().count("Atomic first-person food pose ended")
    guard_aim("eat-cancel")
    try:
        real_use_down("eat-cancel");event("Atomic survival food start: mushroom_stew",n,seconds=5)
        if prove_pose:
            nav.wait(lambda:"Atomic first-person food pose presented: item=mushroom_stew" in lines(),
                     "actual stew relief never appeared in a completed eating frame",seconds=5)
        time.sleep(.2)
    finally:real_use_up("eat-cancel")
    event("Atomic survival food cancelled",c,seconds=5)
    assert lines().count("Atomic survival food complete:")==finishes
    if prove_pose:
        event("Atomic first-person food pose ended",pose_end,seconds=5)
        event("Atomic first-person carried sprite presented: item=mushroom_stew",seconds=5)
        # With actual input released the source use matrix is already off.
        pre=nav.frame("food-pose-before-use")
    n=lines().count("Atomic survival food start: mushroom_stew")
    # Only accept post-press observations. The transaction receipt comes from
    # actual immediate Vitals before/after the donor's completion, prior to
    # subsequent regeneration ticks. Never select a historical full-food sample.
    guard_aim("eat-complete")
    offset=len(lines())
    try:
        real_use_down("eat-complete")
        event("Atomic survival food start: mushroom_stew",n,seconds=5)
        if prove_pose:
            def during():
                rows=re.findall(r"Atomic first-person food pose presented: item=mushroom_stew remaining=(\d+) total=32",lines()[offset:])
                return next((int(r) for r in rows if 18<=int(r)<=26),None)
            remaining=nav.wait(during,"no actually presented mid-eating sprite frame",seconds=4)
            assert lines().count("Atomic survival food complete:")==finishes
            mid=nav.frame("food-pose-mid-use")
            assert lines().count("Atomic survival food complete:")==finishes,"capture missed the live eating interval"
        event("Atomic survival food complete: mushroom_stew remainder=bowl",finishes,seconds=12)
    finally:real_use_up("eat-complete")
    complete_text="Atomic survival food complete: mushroom_stew remainder=bowl"
    tx_re=(r"Atomic survival food transaction: item=mushroom_stew "
           r"before_health=([0-9.]+) before_food=(\d+) before_saturation=([0-9.]+) before_exhaustion=([0-9.]+) "
           r"after_health=([0-9.]+) after_food=(\d+) after_saturation=([0-9.]+) after_exhaustion=([0-9.]+)")
    def post_completion():
        fresh=lines()[offset:]
        i=fresh.find(complete_text)
        return fresh[i+len(complete_text):] if i>=0 else ""
    if prove_pose:
        nav.wait(lambda:"Atomic first-person food pose ended" in post_completion(),
                 "completion retained a stale eating pose",seconds=5)
        nav.wait(lambda:"Atomic first-person carried sprite presented: item=bowl" in post_completion(),
                 "owned bowl sprite not actually presented after consumption",seconds=5)
        # Preserve the existing equip swap and wait until its ordinary lowering
        # / raising motion settles, not replacing it with a test-only pose.
        time.sleep(.38)
        post=nav.frame("food-pose-after-use")
        from PIL import Image,ImageChops
        def changes(a,b):
            # Scene-only crop: exclude menus, health/hotbar and message overlay.
            a,b=Image.open(a).convert("RGB"),Image.open(b).convert("RGB")
            assert a.size==b.size
            w,h=a.size
            box=(int(w*.15),int(h*.20),int(w*.96),int(h*.81))
            diff=ImageChops.difference(a.crop(box),b.crop(box))
            return sum(1 for r,g,bl in diff.getdata() if max(r,g,bl)>20)
        motion_pixels=changes(pre,mid)
        bowl_pixels=changes(mid,post)
        assert motion_pixels>=120 and bowl_pixels>=120,(motion_pixels,bowl_pixels)
        visual={"before":Path(pre).name,"mid":Path(mid).name,"after":Path(post).name,
                "remaining_at_mid_receipt":remaining,"before_to_mid_pixels":motion_pixels,
                "mid_to_after_pixels":bowl_pixels}
    tx=nav.wait(lambda:re.search(tx_re,post_completion()),"missing actual post-completion food transaction",seconds=5)
    bh,bf,bs,be,ah,af,ass,ae=map(float,tx.groups())
    assert bf<20 and af==min(20,bf+6),(bf,af)
    assert math.isclose(ass,min(af,bs+7.2000003),abs_tol=2e-6) and ass>bs,(bs,ass)
    assert ah==bh and math.isclose(ae,be,abs_tol=1e-6),"eating fabricated health/exhaustion directly"
    def post_vitals():
        return [(float(h),int(f),float(sa),float(e)) for h,f,sa,e in re.findall(vitals_re,post_completion())]
    recovered=nav.wait(lambda:next((v for v in post_vitals() if v[1]==af),None),"post-completion food level never rose in actual GUI",seconds=8)
    healed=None
    if ah<20:
        healed=nav.wait(lambda:next((v for v in post_vitals() if v[0]>ah),None),"food did not allow later natural regeneration",seconds=12)
    nav.frame("food-eaten-bowl-returned")
    saved=nav.save_and_reopen()
    slots=saved["slots"]+saved.get("storage",[])
    def count(item):return sum(s["count"] for s in slots if s and s["item"]==item)
    assert count("minecraft:bowl")==4 and count("minecraft:mushroom_stew")==0
    assert count("minecraft:brown_mushroom")==0
    assert count("atomic:planks")==0 and count("atomic:wood")==0
    expected_pillar={(3,y,12) for y in range(17,26)}
    persisted_planks=[tuple(c) for c,material in saved["world"].get("materials",[]) if material=="planks"]
    assert len(persisted_planks)==9 and set(persisted_planks)==expected_pillar,("persisted pillar is not exactly nine owned placements",persisted_planks)
    assert expected_pillar.issubset(set(map(tuple,saved["world"]["blocks"])))
    assert saved["vitals"]["food"]>bf
    assert lines()[offset:].count(complete_text)==1, "duplicate food completion"
    nav.frame("food-reopened")
    return {"seed":SEED,"natural_mushrooms":2,"natural_logs":4,"owned_pillar_blocks":9,"persisted_pillar_cells":[list(c) for c in sorted(expected_pillar)],"hurt":hurt,"hungry":hungry,"fed":recovered,"transaction":{"before":[bh,bf,bs,be],"after":[ah,af,ass,ae]},"healed":healed,"first_person_visual":visual,"mushroom_art":mushroom_art,"saved_vitals":saved["vitals"],"bowls":4}
