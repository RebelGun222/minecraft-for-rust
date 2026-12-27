"""V2: read-only evidence from normal game, real window, physical buttons.
Does not inject state, set position or edit config/saves. No Java parity claim.
"""
import json, math, time
from pathlib import Path

FLIGHT = "Atomic stream flight: "
STREAM = "Atomic stream frame: "
JUMP = "Atomic stream jump sample: "
NATIVE = "Atomic stream native jump: "
ARM = "Atomic stream native jump arm: "

def rows(s,prefix):
    return [json.loads(l[len(prefix):]) for l in s.splitlines(keepends=True) if l.endswith("\n") and l.startswith(prefix)]

def wanted(row, before, after, *, edge=False, ground=False):
    assert all(type(row[k]) is bool for k in ("edge","flying_before","flying_after","ground_contact"))
    assert type(row["tick"]) is int and 0 <= row["window"] <= 7
    assert len(row["feet"])==3 and all(math.isfinite(x) for x in row["feet"])
    return row["flying_before"]==before and row["flying_after"]==after and (not edge or row["edge"]) and (not ground or row["ground_contact"])

class Tail:
    # Read the existing native stdout/stderr log incrementally, not by
    # re-decoding/scanning its entire history during a human double-tap.
    prefixes=(JUMP,NATIVE,ARM,FLIGHT,STREAM)
    def __init__(self,fp):
        self.fp=fp;self.pending=b"";self.events=[]
    def poll(self):
        incoming=self.fp.read()
        if not incoming:return
        lines=(self.pending+incoming).split(b"\n")
        self.pending=lines.pop()
        for row in lines:
            for prefix in self.prefixes:
                raw=prefix.encode("ascii")
                if row.startswith(raw):
                    self.events.append((prefix,json.loads(row[len(raw):])))
                    break
    def wait(self,after,kind,predicate,reason,seconds=5):
        stop=time.monotonic()+seconds
        while time.monotonic()<stop:
            self.poll()
            for index,(prefix,row) in enumerate(self.events[after:],after):
                if prefix==kind and predicate(row):return index,row
            time.sleep(.005)
        raise AssertionError((reason,self.events[after:]))

def actual_tap(nav,key,tail,after,was_flying,expected):
    t0=time.monotonic()
    nav.key(key,True)
    try:
        down_i,down=tail.wait(after,JUMP,
                             lambda r:r["down"] is True and r["pressed"] is True,
                             "real remapped Jump down was not sampled")
        edge_i,edge=tail.wait(down_i+1,FLIGHT,lambda r:r["edge"],"bound physical rising edge not received by Creative")
    finally:
        nav.key(key,False)
    released_i,released=tail.wait(edge_i+1,JUMP,
                                  lambda r:r["down"] is False and r["pressed"] is False,
                                  "real remapped Jump release was not sampled")
    after_state=edge["flying_after"] if expected is None else expected
    assert wanted(edge,was_flying,after_state,edge=True),("unexpected actual bound-edge state",edge,(was_flying,expected))
    assert down["tick"]<=edge["tick"]<=released["tick"],(down,edge,released)
    span=tail.events[after:released_i+1]
    assert [r for k,r in span if k==JUMP]==[down,released],("extra physical Jump samples in tap",span)
    assert sum(1 for k,r in span if k==FLIGHT and r["edge"])==1
    return released_i+1,{"down":down,"edge":edge,"release":released,"sent_monotonic":t0}

def fresh(nav,mark):
    return nav.wait(lambda:(xs:=rows(nav.log()[mark:],STREAM)) and xs[-1],"no new real presented frame",10)

def logical_gap(first,second):
    if "input_tick" in first or "input_tick" in second:
        assert "input_tick" in first and "input_tick" in second and second["ordinal"]==first["ordinal"]+1
        gap=second["input_tick"]-first["input_tick"] # explicit native phase; not render execution tick
    else:gap=second["tick"]-first["tick"]
    assert 1<=gap<7,("double input did not land within decrement-before-edge donor window",first,second)
    return gap

def native_toggle(nav,key,was_flying):
    # Two complete physical OS taps at human cadence. No waiting through
    # four rendered samples: the timestamped selected-button backend is
    # the independent release/rising evidence even if frames coalesce.
    with nav.log_path.open("rb",buffering=0) as fp:
        fp.seek(0,2);tail=Tail(fp);t0=time.monotonic();calls=[]
        if nav.windows:
            try:
                for offset,down in ((0.,True),(.045,False),(.150,True),(.195,False)):
                    time.sleep(max(0.,t0+offset-time.monotonic()))
                    before=time.monotonic();nav.key(key,down);after=time.monotonic()
                    calls.append({"down":down,"start_ms":(before-t0)*1000,"return_ms":(after-t0)*1000})
            finally:
                if key in nav.pressed:nav.key(key,False)
        else:
            from atomic_x11_key_schedule264 import physical_schedule
            calls=physical_schedule(nav,key,[(0,True),(45,False),(150,True),(195,False)])
        # Real raw transition ordering and timestamps, then donor edge
        # receipts. For an intentionally stalled frame all four raw events
        # can precede both actual edge executions in one physics frame.
        def collect():
            tail.poll()
            raw=[(i,r) for i,(k,r) in enumerate(tail.events) if k==NATIVE]
            es=[(i,r) for i,(k,r) in enumerate(tail.events) if k==FLIGHT and r["edge"]]
            return raw,es
        stop=time.monotonic()+5.
        while time.monotonic()<stop:
            raw,es=collect()
            if len(raw)>=4 and len(es)>=2:break
            time.sleep(.005)
        else:raise AssertionError(("two physical complete timestamped taps not received",calls,raw,es))
        assert len(raw)==4 and len(es)==2,(calls,raw,es)
        rr=[r for _,r in raw];first,second=[r for _,r in es]
        assert [r["down"] for r in rr]==[True,False,True,False] and all(not r["repeat"] and not r["reset"] for r in rr)
        assert len({r["epoch_ms"] for r in rr})==1
        deltas=[(b["timestamp_ms"]-a["timestamp_ms"])%(1<<32) for a,b in zip(rr,rr[1:])]
        assert all(d<1<<31 for d in deltas)
        assert first["native_timestamp_ms"]==rr[0]["timestamp_ms"] and second["native_timestamp_ms"]==rr[2]["timestamp_ms"]
        x11_timing=None
        if not nav.windows:
            from atomic_x11_key_schedule264 import verify_schedule
            x11_timing=verify_schedule(calls,rr)
        gap=logical_gap(first,second)
        assert wanted(first,was_flying,was_flying,edge=True) and first["window"]==7 and first["toggled"] is False
        assert wanted(second,was_flying,not was_flying,edge=True) and second["window"]==0 and second["toggled"] is True
        after=max(raw[-1][0],es[-1][0])+1
        _,shown=tail.wait(after,STREAM,lambda r:r["flying"] is (not was_flying),
                           "toggle was never actually presented after physical release",10)
    result={"first":first,"second":second,"logical_gap":gap,"presented":shown,
            "native_transitions":rr,"native_down_gap_ms":sum(deltas[:2]),"dispatch":calls,
            "sampled_actions":[r for k,r in tail.events if k==JUMP]}
    if x11_timing is not None:result["x11_physical_timing"]=x11_timing
    return result

def toggle(nav,key,was_flying):
    # Native Windows / X11 acceptance requires the selected-button
    # timestamp subscription; don't silently bless a fallback backend.
    if rows(nav.log(),ARM):return native_toggle(nav,key,was_flying)
    raise AssertionError("native timed input clock did not arm in the normal game window")

def nonflight(nav,action,keys,hold=.85):
    # A no-op is not inferred from silence: require subsequent live frames.
    at=len(nav.log()); before=nav.pose()
    for k in keys:nav.key(k,True)
    try:time.sleep(hold)
    finally:
        for k in reversed(keys):nav.key(k,False)
    fresh(nav,len(nav.log()))
    shown=rows(nav.log()[at:],STREAM)
    assert len(shown)>=3 and all(not x["flying"] for x in shown),(action,len(shown))
    transitions=[x for x in rows(nav.log()[at:],FLIGHT) if x["flying_before"]!=x["flying_after"]]
    assert not transitions,(action,transitions)
    return {"purpose":action,"keys":keys,"presented_count":len(shown),"before":before[:3],"after":shown[-1]["feet"],"y_span":max(x["feet"][1] for x in shown)-min(x["feet"][1] for x in shown)}

def bind_from_pause(nav,actions):
    panel=nav.menu
    nav.open_pause();panel.open("pause","pause.settings","settings")
    panel.open("settings","settings.controls","controls");menu=panel.open("controls","controls.bindings","bindings")
    import importlib
    native=importlib.import_module('atomic-loop-nav')
    receipt={}
    for action,key in actions.items():
        # Menu probe emits only changed presented frames. Never ask for a
        # fresh frame after scrolling upward at offset zero: that correctly
        # produces no new receipt. Scroll towards the actual localized row.
        from atomic_bindings_contract264 import order,context
        ident="bindings.key."+action
        for step in range(30):
            if menu.control(ident):break
            index=["bindings."+k.lower() for k in order(menu.language)].index(ident)
            current=context(menu)["offset"]
            direction=1 if index<current else -1
            ks=[v for v in menu.controls if v.id.startswith("bindings.key.")]
            assert ks,("no actual visible binding control",menu)
            row=ks[len(ks)//2];x,y,w,h=row.rect
            at=panel.mark();native.physical_wheel(nav.gui,nav.win,nav.windows,x+w/2,y+h/2,direction)
            menu=panel.wait("bindings",after=at,predicate=lambda m:context(m)["offset"]!=current)
        assert menu.control(ident),("real remappable control missing",ident)
        original=menu.control(ident).detail
        at=panel.click("bindings",ident);panel.wait("bindings",after=at,predicate=lambda m:m.control(ident) and m.control(ident).detail!=original)
        at=panel.mark();nav.press(key)
        menu=panel.wait("bindings",after=at,predicate=lambda m:m.control(ident) and m.control(ident).detail.casefold()==key.casefold())
        files=list(nav.data.rglob("client-bindings.json"));assert len(files)==1
        doc=json.loads(files[0].read_bytes())
        assert doc["bindings"]["key."+action]=="key.keyboard."+key,(action,key,doc)
        receipt[action]={"id":ident,"label":menu.control(ident).label,"from":original,"to":menu.control(ident).detail}
    nav.frame("physical-rebind-jump-sneak")
    panel.open("bindings","bindings.done","controls");panel.open("controls","controls.done","settings")
    at=panel.mark();nav.press("escape");panel.wait("pause",after=at)
    at=panel.click("pause","pause.resume");fresh(nav,at)
    return receipt

def held_after_remap(nav,key,changes):
    at=len(nav.log())
    nav.key(key,True)
    try:
        nav.wait(lambda:(xs:=rows(nav.log()[at:],STREAM)) and len(xs)>=4 and xs[-1]["feet"][1]-changes>=2.,
                 "held remapped Jump did not ascend two blocks",12)
    finally:nav.key(key,False)
    rr=rows(nav.log()[at:],FLIGHT)
    assert all(r["flying_before"] and r["flying_after"] for r in rr),rr
    s=rows(nav.log()[at:],STREAM)
    assert all(r["flying"] for r in s)
    return {"edges":rr,"feet_begin_y":changes,"feet_end":s[-1]["feet"],"presented":len(s)}

def in_band(feet,axis,band):
    return band[0]<=feet[axis]<=band[1]

def settled(nav,mark,flying):
    # Require two actually presented neutral frames after keyup. A
    # keyup sent to the OS isn't itself evidence that the game consumed it.
    def still():
        rr=rows(nav.log()[mark:],STREAM)
        if len(rr)>=2 and math.dist(rr[-2]["feet"],rr[-1]["feet"])<.002:
            assert rr[-1]["flying"]==flying,("unexpected flight state during steering",rr[-1])
            return rr[-1]
    return nav.wait(still,"physical steering did not settle",5)["feet"]

def movement_until(nav,key,predicate,reason,*,flying,seconds=8):
    # Real physical held input until an actual presented geometric
    # condition. Incremental log read avoids re-scanning the render
    # history. The natural-contact route uses broad approach inequalities
    # or a solid swept face, never narrow airborne altitude targets.
    at=len(nav.log())
    with nav.log_path.open("rb",buffering=0) as fp:
        fp.seek(0,2);tail=Tail(fp);nav.key(key,True)
        try:
            stop=time.monotonic()+seconds
            while time.monotonic()<stop:
                tail.poll()
                rr=[r for k,r in tail.events if k==STREAM]
                assert all(r["flying"]==flying for r in rr),(reason,rr[-1])
                if rr and predicate(rr[-1]):break
                time.sleep(.005)
            else:raise AssertionError((reason,rr[-1] if rr else None))
        finally:nav.key(key,False)
    return rows(nav.log()[at:],STREAM)

def descend_to_support(nav,reason):
    before=settled(nav,len(nav.log()),True);at=len(nav.log())
    nav.key("v",True)
    try:
        landed=nav.wait(lambda:next((e for e in rows(nav.log()[at:],FLIGHT) if wanted(e,True,False,ground=True)),None),
                        reason,14)
    finally:nav.key("v",False)
    after=settled(nav,len(nav.log()),False)
    assert math.hypot(after[0]-before[0],after[2]-before[2])<.08,(before,after,landed)
    return landed,after

def body_contacts(nav,report):
    # Seed 2 natural leaves have a contiguous collision underside y=5
    # at x=3..6,z=3. Use that actual geometric surface to fix the flying
    # center height at y=3.20 (head top exactly y=5), instead of chasing
    # the unreachable .95-block height band on a 200–300ms renderer.
    # The original natural oak wall and its two lower logs remain intact.
    stream=__import__('atomic_stream_gate264')
    report["wall_approach_aim"]=nav.aim(0.,0.)
    landing,spawn_ground=descend_to_support(nav,"initial remapped descent did not reach actual spawn support")
    assert abs(spawn_ground[1]-1.)<.02 and math.hypot(spawn_ground[0]-2.5,spawn_ground[2]-3.5)<.08
    movement_until(nav,"w",lambda r:abs(r["feet"][2]-3.30)<.015,
                   "natural raised north support not contacted from spawn",flying=False)
    south=settled(nav,len(nav.log()),False)
    assert abs(south[1]-1.)<.02 and abs(south[2]-3.30)<.015
    # Walk diagonally along that actual solid support face. Its collision
    # constrains north movement while the shallow yaw slides east beneath
    # the broad natural canopy; this is ordinary speed, not a slow mode.
    nav.aim(.45,0.)
    movement_until(nav,"w",lambda r:r["feet"][0]>=4.72,
                   "grounded approach beneath natural canopy not reached",flying=False)
    anchor=settled(nav,len(nav.log()),False)
    assert 4.70<=anchor[0]<=6.28 and abs(anchor[1]-1.)<.02 and abs(anchor[2]-3.30)<.025,("wrong actual canopy ground anchor",anchor)
    report["natural_leaf_anchor"]={"initial_ground_contact":landing,"grounded_anchor":anchor,"north_support":south}
    nav.aim(0.,1.50)
    report["natural_leaf_anchor"]["enable"]=toggle(nav,"j",False)
    time.sleep(.7)
    at=len(nav.log());nav.key("j",True)
    try:
        def capped():
            rr=rows(nav.log()[at:],STREAM)
            hits=[r for r in rr if abs(r["feet"][1]-3.20)<.012]
            return hits if len(hits)>=3 else None
        leaf_hits=nav.wait(capped,"natural leaf underside y=5 did not fix flight altitude at y=3.20",8)
    finally:nav.key("j",False)
    rr=rows(nav.log()[at:],STREAM)
    assert all(r["flying"] and r["feet"][1]<=3.202 for r in rr)
    nav.aim(0.,1.50)
    # Sight logging is slower than the render receipts: require the
    # actual ray from the already settled collision height, not a stale
    # ascent sight sample that happens to identify the same overhead cell.
    leaf=nav.wait(lambda:(q:=nav.pose()) and abs(q[1]-3.20)<.012 and q[6:]==(5,3) and 3<=q[5]<=6 and q,
                  "actual capped natural leaf underside ray missing",5)
    report["natural_leaf_anchor"].update({"actual_leaf_ray":leaf,"fixed_cap":leaf_hits[-1],"held_contact_frames":len(leaf_hits)})
    nav.frame("creative-flying-natural-leaf-height-anchor")
    nav.aim(0.,0.)
    movement_until(nav,"s",lambda r:r["feet"][2]>=4.65,
                   "actual physical retreat from natural trunk insufficient",flying=True)
    p=settled(nav,len(nav.log()),True)
    assert abs(p[1]-3.20)<.012 and 4.70<=p[0]<=6.30 and p[2]>=4.65,("actual canopy-fixed approach region lost",p)
    report["wall_approach_pose"]=p
    # Real ray to the south oak face; approach obliquely if necessary,
    # then settle and press straight into exactly the same natural face.
    dx,dz=5.5-p[0],3.0001-p[2]
    actual=nav.aim(math.atan2(dx,-dz),math.atan2(4.5-p[1]-1.62,math.hypot(dx,dz)),(5,4,2))
    assert tuple(actual[5:])==(5,4,2)
    rr=movement_until(nav,"w",lambda r:abs(r["feet"][2]-3.30)<.015,
                      "no real 0.30 body south-face contact with natural trunk",flying=True)
    first_hits=[r for r in rr if abs(r["feet"][2]-3.30)<.015]
    assert first_hits and p[2]-first_hits[0]["feet"][2]>.45 and all(r["feet"][2]>=3.298 for r in rr)
    stopped=settled(nav,len(nav.log()),True)
    assert abs(stopped[2]-3.30)<.015 and 4.70<=stopped[0]<=6.30
    nav.aim(0.,0.)
    at=len(nav.log());nav.key("w",True)
    try:
        def held_wall():
            rr=rows(nav.log()[at:],STREAM)
            hits=[r for r in rr if abs(r["feet"][2]-3.30)<.015]
            return hits if len(hits)>=3 else None
        hits=nav.wait(held_wall,"no sustained measured natural oak south-face contact",8)
    finally:nav.key("w",False)
    rr=rows(nav.log()[at:],STREAM)
    assert len(rr)>=3 and all(r["flying"] and r["feet"][2]>=3.298 for r in rr)
    report["natural_wall"]={"actual_sight":actual,"start":p,"stopped":hits[-1],"held_contact_frames":len(hits),
                            "first_oblique_contact":first_hits[0]}
    nav.frame("creative-flying-tree-wall")
    # Two separate ordinary attacks, not a fixture or hidden edit.
    report["natural_log_edits"]=[]
    for yy in (2,3):
        xyz=(5,yy,2);p=nav.pose()
        dx,dz=5.5-p[0],3.0001-p[2]
        aiming=nav.aim(math.atan2(dx,-dz),math.atan2(yy+.5-p[1]-1.62,math.hypot(dx,dz)),xyz)
        assert tuple(aiming[5:])==xyz
        at=len(nav.log());nav.mouse("left",True)
        try:
            edit=nav.wait(lambda:next((r for r in rows(nav.log()[at:],stream.EDIT) if tuple(r["cell"])==xyz),None),
                          "failed to mine real lower tree log",12)
        finally:nav.mouse("left",False)
        report["natural_log_edits"].append({"ray":aiming,"edit":edit})
        nav.wait(lambda:(q:=nav.pose()) and tuple(q[5:])!=xyz,"removed natural log still in actual sight",12)
    assert [tuple(e["edit"]["cell"]) for e in report["natural_log_edits"]]==[(5,2,2),(5,3,2)]
    nav.aim(0.,0.)
    # Use the remaining real raised natural support as a steering guide.
    # Land south of the trunk at y=1. North pressure against its solid
    # y=1 face physically clips Z while shallow yaw slides the body into
    # the center x=[5.31,5.69]. Ordinary jump-forward can then enter the
    # 2-high gap; neither an airborne y target nor east ledge pixels.
    landed,outside=descend_to_support(nav,"south natural support did not cancel flight")
    assert abs(outside[1]-1.)<.02 and abs(outside[2]-3.30)<.015,("wrong actual south support",outside)
    p=outside
    for attempt in range(3):
        if 5.31<=p[0]<=5.69:break
        sign=1. if p[0]<5.31 else -1.
        nav.aim(math.asin(sign*.10),0.)
        movement_until(nav,"w",lambda r:(r["feet"][0]>=5.31 if sign>0 else r["feet"][0]<=5.69),
                       "grounded steering along actual support did not center",flying=False)
        p=settled(nav,len(nav.log()),False)
        assert abs(p[1]-1.)<.02 and abs(p[2]-3.30)<.025
    assert 5.31<=p[0]<=5.69,("actual support-guided center missed",p)
    nav.aim(0.,0.)
    at=len(nav.log());nav.key("j",True);nav.key("w",True)
    try:
        nav.wait(lambda:(rr:=rows(nav.log()[at:],STREAM)) and rr[-1]["feet"][2]<=2.40,
                 "ordinary centered jump did not enter natural roof gap",8)
    finally:nav.key("w",False);nav.key("j",False)
    time.sleep(.48)
    p=settled(nav,len(nav.log()),False)
    assert abs(p[1]-2.)<.02 and 5.0<p[0]<6.0 and 2.0<p[2]<3.0,("wrong actual raised natural floor under roof",p)
    assert all(not r["flying"] for r in rows(nav.log()[at:],STREAM))
    assert len([r for r in rows(nav.log()[at:],FLIGHT) if r["edge"]])==1
    sight=nav.aim(0.,1.50,(5,4,2))
    # Two new physical J rising edges under the roof must toggle; the
    # grounded ray and real y=2 floor are independent of the squeeze test.
    roof_toggle=toggle(nav,"j",False)
    time.sleep(.7) # not a second half of the activation double-tap
    at=len(nav.log());nav.key("j",True)
    try:
        nav.wait(lambda:(rr:=rows(nav.log()[at:],STREAM)) and abs(rr[-1]["feet"][1]-2.20)<.012,
                 "no real 1.80 flying head collision at natural underside y=4",8)
        time.sleep(.65)
    finally:nav.key("j",False)
    rr=rows(nav.log()[at:],STREAM);hits=[r for r in rr if abs(r["feet"][1]-2.20)<.012]
    assert len(hits)>=3 and all(r["flying"] and r["feet"][1]<=2.202 for r in rr) and hits[-1]["feet"][1]-p[1]>.15
    assert all(math.hypot(r["feet"][0]-p[0],r["feet"][2]-p[2])<.05 for r in rr)
    assert all(r["flying_before"] and r["flying_after"] for r in rows(nav.log()[at:],FLIGHT))
    report["natural_ceiling"]={"before_sight":sight,"grounded_before":p,"outside_contact":landed,"outside_pose":outside,"entry":"ordinary centered jump from south while guide support clips Z",
                               "enable_under_roof":roof_toggle,"capped":hits[-1],"held_contact_frames":len(hits)}
    nav.frame("creative-flying-tree-ceiling")
    return hits[-1]["feet"]

def physical_input(gui,win,log,out,win32,nav):
    assert nav.mode=='creative' and nav.seed==2
    report={"base":"new ordinary Creative seed 2, no custom world/edit/position", "java_runtime_pair":False}
    out=Path(out)
    def record(): (out/"physical-flight.json").write_text(json.dumps(report,indent=2))
    try:
        report["bindings"]=bind_from_pause(nav,{"jump":"j","sneak":"v"});record()
        assert not fresh(nav,len(log()))["flying"]
        report["legacy_f"]=nonflight(nav,"F does not toggle flight",["f"])
        report["old_space"]=nonflight(nav,"old Space is unbound",["space"])
        assert report["old_space"]["y_span"]<.03,("old Space still causes a jump",report["old_space"])
        # Make sure repeated/typematic edges of a held Jump alone cannot fly.
        at=len(log());report["held_single"]=nonflight(nav,"holding bound Jump is not double tap",["j"],1.35)
        es=rows(log()[at:],FLIGHT)
        assert len([e for e in es if e["edge"]])==1 and all(not e["flying_after"] for e in es),es
        time.sleep(.9);report["enable"]=toggle(nav,"j",False);record()
        # Once toggle window expires, hold Jump, then a neutral key, then Sneak.
        time.sleep(.7)
        begin=fresh(nav,len(log()))["feet"]
        report["ascend"]=held_after_remap(nav,"j",begin[1]);record()
        nav.frame("physical-creative-ascend")
        report["ascend_actual_pose"]=nav.pose()
        standing=fresh(nav,len(log()))["feet"]
        at=len(log());nav.press("shift",.75);last=fresh(nav,len(log()))
        assert last["flying"] and abs(last["feet"][1]-standing[1])<.09,("old Shift still descends",last)
        roof=body_contacts(nav,report);record()
        at=len(log());nav.key("v",True)
        try:
            landed=nav.wait(lambda:next((e for e in rows(log()[at:],FLIGHT) if wanted(e,True,False,ground=True)),None),
                            "ordinary remapped descent did not land and cancel flight",14)
        finally:nav.key("v",False)
        after=fresh(nav,len(log()))
        assert not after["flying"] and abs(after["feet"][1]-landed["feet"][1])<.12
        ds=rows(log()[at:],STREAM);assert roof[1]-after["feet"][1]>.15 and abs(after["feet"][1]-2.)<.02
        # Ground collision must preserve same x/z, not silently teleport to spawn.
        assert math.hypot(after["feet"][0]-roof[0],after["feet"][2]-roof[2])<.08 and math.dist(begin,after["feet"])>.45
        report['descend_land']={"ground_contact":landed,"after":after["feet"],"presented":len(ds)}
        nav.frame("physical-creative-landed")
        doc=nav.save_and_reopen();wp=doc.get("world",doc)["terrain"]["pose"];assert wp["flying"] is False and math.dist(wp["feet"],after["feet"])<.2
        report["save"]=wp
        assert not fresh(nav,len(log()))["flying"]
    finally:
        nav.release();record()
        (out/'physical-flight-raw.txt').write_text(''.join(line for line in log().splitlines(keepends=True) if line.startswith((STREAM,FLIGHT,JUMP,NATIVE,ARM))))
    assert nav.reopens==1
    return report

def self_test():
    def rejects(f):
        try:f()
        except AssertionError:return
        raise AssertionError("invalid observation accepted")
    t={"tick":14,"edge":True,"flying_before":False,"flying_after":True,"ground_contact":False,"feet":[0,1,0],"window":0}
    assert wanted(t,False,True,edge=True) and not wanted(t,True,False,ground=True)
    rejects(lambda:wanted(dict(t,feet=[float("nan"),0.,0.]),False,True));rejects(lambda:wanted(dict(t,window=8),False,True))
    assert logical_gap(dict(t,tick=8),t)==6
    rejects(lambda:logical_gap(dict(t,tick=7),t));rejects(lambda:logical_gap(t,t))
    assert rows(FLIGHT+"{",FLIGHT)==[] and len(rows(FLIGHT+json.dumps(t)+"\n",FLIGHT))==1
    # Exact native Windows stream 52153028040 capture: this was not a
    # product toggle defect. Two real edges landed 8 ticks apart, so the
    # second correctly opened a fresh window without toggling.
    late_first={"edge":True,"feet":[-2.5,15.249186515808105,5.5],"flying_after":False,
                "flying_before":False,"ground_contact":False,"tick":128,"toggled":False,"window":7}
    late_second={"edge":True,"feet":[-2.5,14.420000076293945,5.5],"flying_after":False,
                "flying_before":False,"ground_contact":False,"tick":136,"toggled":False,"window":7}
    assert wanted(late_first,False,False,edge=True) and wanted(late_second,False,False,edge=True)
    assert not wanted(late_second,False,True,edge=True)
    rejects(lambda:logical_gap(late_first,late_second))
    # A delayed execution frame does not rewrite genuine input ticks.
    native_first=dict(late_first,input_tick=70,ordinal=1,native_timestamp_ms=3500,tick=179)
    native_second=dict(late_second,input_tick=73,ordinal=2,native_timestamp_ms=3650,tick=179)
    assert logical_gap(native_first,native_second)==3
    rejects(lambda:logical_gap(native_first,dict(native_second,input_tick=77)))
    rejects(lambda:logical_gap(native_first,dict(native_second,ordinal=3)))

    # Unit-test incremental framing (partials/CRLF) and ordered complete
    # rising/release witnesses. No real input or native run is claimed.
    import io
    fp=io.BytesIO()
    tail=Tail(fp)
    def append(data):
        cursor=fp.tell();fp.seek(0,2);fp.write(data);fp.seek(cursor)
    def receipt(kind,row):
        append((kind+json.dumps(row)+"\r\n").encode("ascii"))
    append(b"diagnostics unrelated to input\r\n"+JUMP.encode("ascii")+b'{"tick":12')
    tail.poll();assert tail.events==[]
    append(b',"down":true,"pressed":true}\r\n')
    tail.poll();tail.poll();assert tail.events==[(JUMP,{"tick":12,"down":True,"pressed":True})]
    receipt(FLIGHT,dict(t,tick=13,flying_after=False,toggled=False))
    receipt(JUMP,{"tick":13,"down":False,"pressed":False})
    receipt(STREAM,{"flying":False})
    assert tail.wait(1,FLIGHT,lambda r:r["edge"],"test edge")[0]==1
    assert tail.wait(2,JUMP,lambda r:not r["down"],"test release")[0]==2
    assert tail.wait(3,STREAM,lambda r:not r["flying"],"test present")[0]==3

    class InputReplay:
        def __init__(self,late=False):
            self.late=late;self.presses=0;self.events=[]
        def key(self,key,down):
            assert key=="j"
            self.events.append(down)
            if down:
                self.presses+=1
                tick=128 if self.presses==1 else (136 if self.late else 131)
                self.tick=tick
                receipt(JUMP,{"tick":tick-1,"down":True,"pressed":True})
                receipt(FLIGHT,dict(late_first,tick=tick,flying_after=self.presses==2 and not self.late,
                                    toggled=self.presses==2 and not self.late))
            else:receipt(JUMP,{"tick":self.tick,"down":False,"pressed":False})
    for late in (False,True):
        fp=io.BytesIO();tail=Tail(fp);nav=InputReplay(late)
        i,a=actual_tap(nav,"j",tail,0,False,False)
        i,b=actual_tap(nav,"j",tail,i,False,None)
        if late:
            rejects(lambda:logical_gap(a["edge"],b["edge"]))
            assert not wanted(b["edge"],False,True,edge=True)
        else:
            assert logical_gap(a["edge"],b["edge"])==3
            assert wanted(b["edge"],False,True,edge=True)
            assert b["down"]["tick"]>=a["release"]["tick"]
        assert nav.events==[True,False,True,False]
    # Original Linux 52153028040 presented z trace: the real held input
    # repeatedly skipped the old exact target 4.30 ± .16 *after* keyup.
    observed_neutral_z=[3.851912498474121,4.502818584442139,3.851912498474121]
    old=(4.14,4.46);new=(3.85,4.85)
    assert not any(in_band([2.5,4.445,z],2,old) for z in observed_neutral_z)
    assert all(in_band([2.5,4.445,z],2,new) for z in observed_neutral_z)
    assert not in_band([5.5,2.95,3.30],2,new) # actual wall contact isn't a pre-contact region
    assert not in_band([4.99,2.95,4.35],0,(5.06,5.94))
    assert not in_band([5.5,1.91,4.35],1,(2.20,3.15))
    assert not in_band([5.5,3.6602,4.3885],1,(2.20,3.15))
    # Exact signed Windows native flight failure 52162115973: each
    # correction had TWO real sampled displacements. Seven of the eight
    # first movement receipts passed the old altitude band, then the
    # second legitimately moved the physical body out of it. This is
    # not stale rendering or ignored input; the route no longer chases y.
    win_pairs=[(2.20980,1.02574),(2.42190,3.84610),(2.29912,1.15262),
               (2.35511,3.82693),(2.69990,1.49418),(2.70194,4.16708),
               (2.97098,1.78907),(3.19236,2.058955430984497)]
    old_y=(2.20,3.15)
    assert sum(in_band([0.,a,0.],1,old_y) for a,_ in win_pairs)==7
    assert not any(in_band([0.,b,0.],1,old_y) for _,b in win_pairs)
    print("Physical-flight incremental parser, ordered physical-sample replay, captured late-gap and overshoot negative controls passed; not a native test.")

if __name__=="__main__":
    import argparse,importlib.util,os
    from types import SimpleNamespace
    parser=argparse.ArgumentParser();parser.add_argument("exe",type=Path,nargs="?");parser.add_argument("out",type=Path,nargs="?")
    parser.add_argument("--self-test",action="store_true");args=parser.parse_args()
    if args.self_test:self_test()
    else:
        assert args.exe and args.out
        os.environ["ATOMIC_TEST_STREAM"]="1";os.environ["ATOMIC_TEST_SIGHT"]="1"
        spec=importlib.util.spec_from_file_location("atomic_seeded_window",Path(__file__).with_name("atomic-seeded-window.py"))
        driver=importlib.util.module_from_spec(spec);spec.loader.exec_module(driver)
        target=args.out.resolve();target.mkdir(parents=True,exist_ok=True)
        driver.run(args.exe.resolve(),target,2,"creative",extension=SimpleNamespace(run=physical_input))
