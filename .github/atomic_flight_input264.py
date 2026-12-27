"""V2: read-only evidence from normal game, real window, physical buttons.
Does not inject state, set position or edit config/saves. No Java parity claim.
"""
import json, math, time
from pathlib import Path

FLIGHT = "Atomic stream flight: "
STREAM = "Atomic stream frame: "

def rows(s,prefix):
    return [json.loads(l[len(prefix):]) for l in s.splitlines(keepends=True) if l.endswith("\n") and l.startswith(prefix)]

def wanted(row, before, after, *, edge=False, ground=False):
    assert all(type(row[k]) is bool for k in ("edge","flying_before","flying_after","ground_contact"))
    assert type(row["tick"]) is int and 0 <= row["window"] <= 7
    assert len(row["feet"])==3 and all(math.isfinite(x) for x in row["feet"])
    return row["flying_before"]==before and row["flying_after"]==after and (not edge or row["edge"]) and (not ground or row["ground_contact"])

def pressed_edge(nav, key, expect=None, last=-1):
    at=len(nav.log())
    nav.key(key,True)
    try:
        def receipt():
            es=[e for e in rows(nav.log()[at:],FLIGHT) if e["edge"] and e["tick"]>last]
            assert len(es)<=1,("held physical key repeated a flight toggle edge",es)
            return es[0] if es else None
        e=nav.wait(receipt,"bound physical rising edge not received by Creative",5)
        if expect is not None:
            assert wanted(e,*expect,edge=True),("unexpected actual bound-edge state",e,expect)
        return e
    finally:nav.key(key,False)

def fresh(nav,mark):
    return nav.wait(lambda:(xs:=rows(nav.log()[mark:],STREAM)) and xs[-1],"no new real presented frame",10)

def logical_gap(first,second):
    gap=second["tick"]-first["tick"]
    assert 1<=gap<7,("double input did not land within decrement-before-edge donor window",first,second)
    return gap

def toggle(nav,key,was_flying):
    # Each keydown stays until the live game sees its rising edge. Keyup
    # must be seen in a subsequent render frame before the next keydown.
    first=pressed_edge(nav,key,(was_flying,was_flying))
    fresh(nav,len(nav.log()))
    second=pressed_edge(nav,key,(was_flying,not was_flying),first["tick"])
    gap=logical_gap(first,second)
    marked=len(nav.log())
    shown=nav.wait(lambda:(xs:=rows(nav.log()[marked:],STREAM)) and xs[-1]["flying"]== (not was_flying) and xs[-1],"toggle was never actually presented",10)
    return {"first":first,"second":second,"logical_gap":gap,"presented":shown}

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

def position(nav,axis,target,keys,tolerance=.16):
    # Physical neutral-facing steering. Each step reads actual post-keyup
    # feet; no teleport / save or simulation state injection. Keep distinct
    # corrective Jump presses outside the flight-toggle window.
    for _ in range(10):
        ft=fresh(nav,len(nav.log()))["feet"];d=target-ft[axis]
        if abs(d)<=tolerance:return ft
        k=keys[0] if d>0 else keys[1]
        nav.key(k,True);stop=time.monotonic()+min(4.,max(.15,abs(d)/2.))
        try:
            start=len(nav.log())
            while time.monotonic()<stop:
                rr=rows(nav.log()[start:],STREAM)
                if rr:
                    assert rr[-1]["flying"],("flight ended during alignment",rr[-1],axis,target)
                    if (rr[-1]["feet"][axis]-target)*(1 if d>0 else -1)>=-tolerance:break
                time.sleep(.025)
        finally:nav.key(k,False)
        time.sleep(.48 if k=='j' else .18)
    raise AssertionError(("actual physical alignment not reached",axis,target,ft))

def body_contacts(nav,report):
    # Seed 2 ordinary tree independently exercised in the existing seed-2
    # Survival gate: actual logs [5,2,2],[5,3,2],[5,4,2]. Confirm all
    # necessary anchors with the native ray; do not query/set world cells.
    stream=__import__('atomic_stream_gate264')
    nav.aim(0.,0.)
    position(nav,2,4.30,("s","w"));position(nav,0,5.50,("d","a"));position(nav,1,2.36,("j","v"),.12)
    nav.aim(0.,0.);p=fresh(nav,len(nav.log()))["feet"];at=len(nav.log())
    actual=nav.pose();assert tuple(actual[5:]) in ((5,3,2),(5,4,2)),("expected directly visible natural wall",actual)
    nav.key("w",True)
    try:
        nav.wait(lambda:(rr:=rows(nav.log()[at:],STREAM)) and abs(rr[-1]["feet"][2]-3.30)<.015,
                 "no real 0.30 body face collision with trunk south face z=3",8)
        time.sleep(.65)
    finally:nav.key("w",False)
    rr=rows(nav.log()[at:],STREAM)
    assert len(rr)>=4 and all(r["flying"] and r["feet"][2]>=3.298 for r in rr)
    hits=[r for r in rr if abs(r["feet"][2]-3.30)<.015]
    assert len(hits)>=3 and p[2]-hits[0]["feet"][2]>.45,("no sustained measured wall contact",p,hits)
    report["natural_wall"]={"actual_sight":actual,"start":p,"stopped":hits[-1],"held_contact_frames":len(hits)}
    nav.frame("creative-flying-tree-wall")
    # Remove only the lower two logs using the actual attack. The third log
    # remains overhead. This is a route through existing terrain, not a fixture.
    for yy in (2,3):
        xyz=(5,yy,2);p=nav.pose();dx,dz=5.5-p[0],2.5-p[2]
        aiming=nav.aim(math.atan2(dx,-dz),math.atan2(yy+.5-p[1]-1.62,math.hypot(dx,dz)),xyz)
        assert tuple(aiming[5:])==xyz
        at=len(nav.log());nav.mouse("left",True)
        try:nav.wait(lambda:any(tuple(r["cell"])==xyz for r in rows(nav.log()[at:],stream.EDIT)),"failed to mine real lower tree log",12)
        finally:nav.mouse("left",False)
        time.sleep(.35)
    nav.aim(0.,0.)
    # Enter the 2-block gap above support top 2, below roof bottom 4.
    position(nav,1,2.08,("j","v"),.065)
    position(nav,2,2.50,("s","w"),.17)
    p=nav.aim(0.,1.50);assert tuple(p[5:])==(5,4,2),("remaining natural roof not hit by actual ray",p)
    at=len(nav.log());nav.key("j",True)
    try:
        nav.wait(lambda:(rr:=rows(nav.log()[at:],STREAM)) and abs(rr[-1]["feet"][1]-2.20)<.012,
                 "no real 1.80 flying head collision at natural underside y=4",8)
        time.sleep(.65)
    finally:nav.key("j",False)
    rr=rows(nav.log()[at:],STREAM);hits=[r for r in rr if abs(r["feet"][1]-2.20)<.012]
    assert len(hits)>=3 and all(r["flying"] and r["feet"][1]<=2.202 for r in rr) and hits[-1]["feet"][1]-p[1]>.04
    report["natural_ceiling"]={"before_sight":p,"capped":hits[-1],"held_contact_frames":len(hits)}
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
        (out/'physical-flight-raw.txt').write_text(''.join(line for line in log().splitlines(keepends=True) if line.startswith((STREAM,FLIGHT))))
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
    print("Physical-flight parser negative controls passed; not a native test.")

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
