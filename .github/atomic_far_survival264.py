"""Native signed near-boundary Survival fixture witness, not origin traversal.

The independently pinned natural-terrain fixtures start just inside ±1024,
with no inventory, blocks, commands, flying, or edits. Before the game boots,
each fixture is copied byte-for-byte into its own empty disposable profile.
The ordinary launcher and Select World screen open it. All subsequent actions
are real OS keyboard/mouse inputs, never state writes or mode/pose commands.
Cross the threshold on foot, earn one natural dirt, place that earned dirt,
save/reopen each transaction, and verify actual rays and native pixels.
"""
from pathlib import Path
from collections import Counter
import argparse
import hashlib
import importlib.util
import json
import math
import os
import signal
import subprocess
import sys
import tempfile
import time
import traceback

ROOT=Path(__file__).resolve().parent
FIXTURES=ROOT/"fixtures"/"far-survival264"
BOUNDARY=1024
MISS=-2147483648


def sibling(name):
    spec=importlib.util.spec_from_file_location(name,ROOT/(name+".py"))
    obj=importlib.util.module_from_spec(spec);spec.loader.exec_module(obj);return obj


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def world_display_name(sign):
    # Ordinary user-visible world names must satisfy the existing strict
    # no-debug-control menu predicate. Fixture provenance is always disclosed
    # in immutable fixture bytes, artifact paths and fixture-receipt.json.
    return {"positive":"Eastern Meadow","negative":"Western Meadow"}[sign]


def replay_menu_name(text,sign):
    """Counterfactual parser regression against an actual failed native log.

    Only the world-row label is changed in memory. Original source log/PNG,
    menu geometry, controls, helper and negative predicate remain untouched.
    This is not a new native result.
    """
    from dataclasses import replace
    from atomic_menu_receipts import read_menus,clean
    menus=[m for m in read_menus(text) if m.screen=="solo"]
    assert menus,"no actual logged Select World frame"
    old_name="far-1024-"+sign+"-fixture"
    m=menus[-1]
    row=m.control("solo.world.0")
    assert row and row.label==old_name and row.enabled
    try:clean(m)
    except AssertionError as e:
        assert e.args==(("test/debug/practice control exposed on ordinary menu","solo",[(row.id,old_name)]),),e
    else:raise AssertionError("old incorrectly named world escaped unchanged strict predicate")
    renamed=replace(m,controls=tuple(replace(c,label=world_display_name(sign)) if c.id==row.id else c for c in m.controls))
    clean(renamed)
    assert renamed.control(row.id).label==world_display_name(sign)
    assert all(c.id==r.id and c.rect==r.rect and c.enabled==r.enabled
               for c,r in zip(m.controls,renamed.controls))
    return {"old_name_rejected":old_name,"normal_name_parser_accepted":world_display_name(sign),
            "menu":"solo","actual_control_count":len(m.controls),"native_run":False}


def owned(doc):
    return Counter((s["item"],s.get("wear",0)) for k in ("slots","storage","equipped")
                   for s in doc.get(k,[]) if s for _ in range(s["count"]))


def exact_fixture(doc,spec):
    assert doc["version"]==17 and doc["world"]["version"]==14
    t=doc["world"]["terrain"]
    assert t["version"]==2 and t["seed"]==spec["seed"]
    assert t["removed"]==[] and doc["world"]["blocks"]==[]
    assert not any(doc["world"].get(k) for k in ("materials","shared_cubes","wood_axes","gates"))
    assert owned(doc)==Counter() and not doc["drops"]
    assert not doc["life"]["dead"] and not doc["life"].get("sites")
    assert doc["vitals"]["health"]==20 and doc["vitals"]["food"]==20
    assert t["pose"]["flying"] is False
    assert t["pose"]["feet"]==spec["start"]
    assert abs(t["pose"]["yaw"]-spec["yaw"])<1e-6 and t["pose"]["pitch"]==0
    sign=spec["sign"];start=spec["start"];goal=spec["goal"]
    assert sign in (-1,1) and BOUNDARY-10<=sign*start[0]<BOUNDARY<sign*goal[0]<=BOUNDARY+15
    assert abs(start[2]-goal[2])<.01 and abs(start[1]-goal[1])<.01 and abs(start[2])<BOUNDARY
    assert abs(spec["yaw"]-sign*math.pi/2)<1e-6
    mine,anchor,place=(spec[k] for k in ("mine_cell","place_anchor","place_cell"))
    assert all(sign*c[0]>BOUNDARY for c in (mine,anchor,place))
    assert mine!=anchor and mine!=place and place==[anchor[0],anchor[1]+1,anchor[2]]
    assert all(math.hypot(c[0]+.5-goal[0],c[2]+.5-goal[2])>.70 for c in (mine,place))
    # Actual ordinary pickup radius is 3.25 measured from feet. Include
    # the full accepted .70 native walk-position tolerance before starting.
    assert math.dist(goal,[c+.5 for c in mine])+.70<3.25
    assert spec["break_key"] in ("atomic:grass","atomic:dirt")
    if "natural_strip" in spec:
        strip=spec["natural_strip"]
        assert strip["x"]==sorted([math.floor(start[0]),math.floor(goal[0])])
        assert strip["support_y"]==int(start[1])-1 and strip["z"]==math.floor(start[2])
        assert strip["grass_support"] is True and strip["air_clearance_blocks"]==3


def read_fixture(sign):
    manifest=json.loads((FIXTURES/"spec.json").read_bytes())
    assert manifest["scope"]=="pre-existing near-boundary survival fixture; no origin crossing"
    assert manifest["donor_commit"]=="4ac206015d13bf7475ecbd3648a648ca767d7bae" and manifest["donor_license"]=="MIT"
    spec=manifest["routes"][sign]
    raw=(FIXTURES/spec["file"]).read_bytes()
    assert digest(raw)==spec["sha256"],("unregistered fixture bytes",sign)
    doc=json.loads(raw);exact_fixture(doc,spec)
    return manifest,spec,raw


def validate_walk(rows,spec):
    assert len(rows)>15
    sign=spec["sign"]; start=spec["start"];goal=spec["goal"]
    assert math.dist(rows[0]["feet"],start)<.08
    assert sign*rows[0]["feet"][0]<BOUNDARY
    assert sign*rows[-1]["feet"][0]>BOUNDARY+1
    assert math.dist(rows[-1]["feet"],goal)<.70
    assert all(not r["flying"] and all(math.isfinite(x) for x in r["feet"]) for r in rows)
    assert all(abs(r["feet"][2]-start[2])<.65 and abs(r["feet"][1]-start[1])<.35 for r in rows)
    # Every captured frame is an actual game presentation. No one-step
    # jumps, loaded-pose substitutions, or discontinuous transits qualify.
    assert all(math.dist(a["feet"],b["feet"])<.55 for a,b in zip(rows,rows[1:]))
    crossing=next(i for i,r in enumerate(rows) if sign*r["feet"][0]>BOUNDARY)
    assert crossing>0 and sign*rows[crossing-1]["feet"][0]<=BOUNDARY
    return {"before":rows[crossing-1],"after":rows[crossing],"frames":len(rows),
            "first_feet":rows[0]["feet"],"final_feet":rows[-1]["feet"]}


def walk_forward_x(nav,gate,spec):
    # Start at the explicitly pinned existing pose, then physically press
    # normal W in the signed east/west direction. No pathfinding teleport.
    nav.aim(spec["yaw"],0.)
    deadline=time.monotonic()+120
    sign=spec["sign"];goal=spec["goal"][0]
    nav.key("w",True)
    try:
        while time.monotonic()<deadline:
            r=gate.latest(nav.log())
            if r and sign*r["feet"][0]>=sign*goal-.20:return r
            time.sleep(.025)
        raise AssertionError(("physical signed walk did not reach goal",spec,gate.latest(nav.log())))
    finally:nav.key("w",False)


def aim_cell(nav,cell,hit=True):
    p=nav.pose();eye=(p[0],p[1]+1.62,p[2])
    dx,dy,dz=(c+.5-e for c,e in zip(cell,eye))
    assert math.sqrt(dx*dx+dy*dy+dz*dz)<4.42,("beyond survival ray reach",p,cell)
    yaw=math.atan2(dx,-dz);pitch=math.atan2(dy,math.hypot(dx,dz))
    r=nav.aim(yaw,pitch,tuple(cell) if hit else None)
    if hit:assert tuple(r[5:])==tuple(cell)
    return r


def aim_placement_face(nav,anchor,place,slot):
    expected=f'Atomic placement ray: slot={slot} item=dirt anchor={",".join(map(str,anchor))} neighbor={",".join(map(str,place))}'
    def actual():
        rows=nav.log().rsplit("\n",1)[0].splitlines()
        for i in range(len(rows)-1,-1,-1):
            if rows[i].startswith("Atomic sight: "):
                return rows[i].split()[-3:]==list(map(str,anchor)) and expected in rows[i+1:]
        return False
    # Aim deliberately into the upper face rather than stopping as soon as
    # the voxel ID happens to match. Require exact actual neighbor before click.
    for fx,fz in ((.5,.5),(.35,.35),(.65,.65),(.35,.65),(.65,.35)):
        p=nav.pose();eye=(p[0],p[1]+1.62,p[2])
        dx=anchor[0]+fx-eye[0];dy=anchor[1]+.96-eye[1];dz=anchor[2]+fz-eye[2]
        nav.aim(math.atan2(dx,-dz),math.atan2(dy,math.hypot(dx,dz)))
        try:nav.wait(actual,"actual top-face neighbor not yet acquired",3)
        except RuntimeError:continue
        r=nav.pose()
        if tuple(r[5:])==tuple(anchor) and actual():return r,expected,actual
    raise AssertionError(("could not physically acquire the exact natural top face",anchor,place,nav.pose()))


def removed_ray(p,cell):
    """Independent 4.5-reach interior witness, not creative's 6-block ray."""
    gate=sibling("atomic_stream_gate264")
    yaw,pitch=p[3:5];eye=(p[0],p[1]+1.62,p[2])
    direction=(math.sin(yaw)*math.cos(pitch),math.sin(pitch),-math.cos(yaw)*math.cos(pitch))
    def clip(c,inset):
        interval=gate.ray_box(eye,direction,c,inset)
        if interval is None:return None
        near,far=interval[0],min(4.5,interval[1])
        return (near,far) if near<far else None
    old=clip(cell,.07);new=tuple(p[5:])
    assert old is not None and new!=tuple(cell),("missing natural cell not proven",p,cell,old)
    after=None
    if new!=(MISS,MISS,MISS):
        assert min(new)>MISS
        after=clip(new,0.)
        assert after is not None and after[0]>old[1],("actual ray occlusion",p,old,after)
    return {"sight":p,"removed":cell,"interior_entry_exit":old,"next_hit_entry_exit":after}


def verify_after_dig(doc,spec):
    t=doc["world"]["terrain"];mine=spec["mine_cell"]
    assert t["removed"]==[mine],("unexpected natural edits",t["removed"],mine)
    assert doc["world"]["blocks"]==[] and not doc["drops"]
    assert owned(doc)==Counter({("minecraft:dirt",0):1})
    assert spec["sign"]*t["pose"]["feet"][0]>BOUNDARY
    assert t["pose"]["flying"] is False and not doc["life"]["dead"]


def verify_after_place(doc,spec):
    t=doc["world"]["terrain"];mine=spec["mine_cell"];place=spec["place_cell"]
    assert t["removed"]==[mine]
    assert doc["world"]["blocks"]==[place] and [place,"dirt"] in doc["world"].get("materials",[])
    assert owned(doc)==Counter() and not doc["drops"]
    assert spec["sign"]*t["pose"]["feet"][0]>BOUNDARY
    assert t["pose"]["flying"] is False and not doc["life"]["dead"]


def native_route(exe,out,sign):
    gate=sibling("atomic_stream_gate264")
    driver=sibling("atomic-seeded-window")
    armor=sibling("atomic-loop-armor")
    gui,nm=driver.gui,driver.nm
    from atomic_menu_receipts import MenuInput
    from atomic_win_pointer import PhysicalPointer
    manifest,spec,raw=read_fixture(sign)
    out.mkdir(parents=True,exist_ok=True)
    name=world_display_name(sign)
    with tempfile.TemporaryDirectory() as td:
        root=Path(td);data=root/"data"
        profile=data/"AtomicIntegration26.4"/"standalone"/"worlds"/"created"/"world-0001"
        profile.mkdir(parents=True)
        path=profile/"world.json"; path.write_bytes(raw)
        meta={"version":1,"name":name,"mode":"survival"}
        (profile/"meta.json").write_text(json.dumps(meta),encoding="utf-8")
        assert path.read_bytes()==raw and digest(path.read_bytes())==spec["sha256"]
        (out/"initial-world-fixture.json").write_bytes(raw)
        (out/"fixture-receipt.json").write_text(json.dumps({
            "scope":manifest["scope"],"donor_commit":manifest["donor_commit"],
            "donor_license":manifest["donor_license"],"route":spec,
            "metadata":meta,"fixture_verified_sha256":digest(raw),
            "input_only_after_process_launch":True,"not_walked_from_origin":True},indent=2))
        log=root/"events.log"
        env=dict(os.environ,HOME=td,APPDATA=str(data),LOCALAPPDATA=str(data),USERPROFILE=td,
                 XDG_DATA_HOME=str(data),XDG_CACHE_HOME=str(root/"cache"),XDG_CONFIG_HOME=str(root/"cfg"),
                 ATOMIC_GUI_PROBE="1",ATOMIC_TEST_SIGHT="1",ATOMIC_TEST_STREAM="1",LIBGL_ALWAYS_SOFTWARE="1")
        env.pop("ATOMIC_TEST_DRY_JUMP",None)
        def lines():return log.read_text(encoding="utf-8",errors="replace")
        panel=nav=child=None
        try:
            with log.open("wb") as fp:
                child=subprocess.Popen([str(exe)],cwd=td,env=env,stdout=fp,stderr=fp,start_new_session=not driver.WIN)
            launch=gui.find("^Atomic Preview");gui.click(launch,314,337)
            win=gui.find("^Atomic Client")
            panel=MenuInput(gui,win,lines,out)
            nav=nm.Nav(gui,win,lines,out,driver.WIN,data,panel,spec["seed"],name,"survival",capture_menus=True)
            pointer=PhysicalPointer(nav,win,out,driver.WIN,name,verify_only=True)
            panel.wait("title")
            assert nav.reopen()==json.loads(raw)
            assert path.read_bytes()==raw, "existing fixture was rewritten before actual input"
            started=gate.settle(nav)
            assert math.dist(started["feet"],spec["start"])<.08 and not started["flying"]
            # The pinned supporting grass under the ordinary feet supplies
            # the independent pre-threshold ray, not unverified side cliffs.
            nav.aim(spec["yaw"],-1.50)
            before=nav.pose()
            assert min(before[5:])>MISS and spec["sign"]*before[0]<BOUNDARY
            nav.frame("near-boundary-before-walk")
            # Only existing normal ground W control, no jump or flying.
            nav.aim(spec["yaw"],0.)
            walk_mark=len(lines());walk_forward_x(nav,gate,spec)
            time.sleep(.45)
            after=gate.settle(nav);walk_rows=list(gate.json_rows(lines()[walk_mark:],gate.PREFIX))
            # Preserve the actual pre-input presented position, not a
            # fabricated interpolation at the threshold.
            walk_rows.insert(0,started)
            witness=validate_walk(walk_rows,spec)
            for row in walk_rows:gate.validate_frame(row)
            nav.frame("far-side-real-walked")
            mine,anchor,place=(spec[k] for k in ("mine_cell","place_anchor","place_cell"))
            mine_sight=aim_cell(nav,mine)
            assert spec["sign"]*mine_sight[0]>BOUNDARY and spec["sign"]*mine_sight[5]>BOUNDARY
            pointer.guard_aim("far-mine",mine)
            nav.frame("far-side-natural-target")
            mark=len(lines());tag=f'Atomic GUI ordinary broken: {spec["break_key"]} at {mine}'
            pointer.down("left","far-mine")
            try:nav.wait(lambda:tag in lines()[mark:],"no actual natural far block broken",45)
            finally:pointer.up("left","far-mine")
            nav.wait(lambda:"Atomic GUI ordinary pickup: 1" in lines()[mark:],"earned far dirt not picked up",35)
            assert [l for l in lines()[mark:].splitlines() if l.startswith("Atomic GUI ordinary broken:")]==[tag]
            nav.wait(lambda:nav.pose() and tuple(nav.pose()[5:])!=tuple(mine),"far target still present",20)
            mined_ray=removed_ray(aim_cell(nav,mine,hit=False),mine)
            nav.frame("far-side-mined-and-picked-up")
            first=nav.save_and_reopen();verify_after_dig(first,spec)
            (out/"after-dig-save.json").write_bytes(path.read_bytes())
            assert nav.read_save()==first
            gate.settle(nav);post_mine_ray=removed_ray(aim_cell(nav,mine,hit=False),mine)
            nav.frame("far-side-mined-reopen-ray")
            slot=next(i for i,s in enumerate(first["slots"]) if s and s["item"]=="minecraft:dirt")
            nav.press(str(slot+1))
            if armor._body_overlaps_target(nav.pose()[:3],place):
                # Actual collision body must be clear, never merely an
                # assumed nominal position. Correct with ordinary keys only.
                nav.aim(0.,0.)
                for axis in (0,2):
                    gate.move_axis(nav,axis,spec["goal"][axis],.15,30)
                    time.sleep(.35)
            assert not armor._body_overlaps_target(nav.pose()[:3],place),("player intersects intended far placement",nav.pose(),place)
            place_sight,expected_ray,actual_place_ray=aim_placement_face(nav,anchor,place,slot)
            pointer.guard_aim("far-place",anchor)
            assert actual_place_ray() and not armor._body_overlaps_target(nav.pose()[:3],place)
            nav.frame("far-side-earned-dirt-before-place")
            mark=len(lines())
            pointer.down("right","far-place")
            try:
                def accepted():
                    rows=[l for l in lines()[mark:].splitlines() if l.startswith("Atomic ordinary placement:")]
                    if not rows:return None
                    assert rows==[f"Atomic ordinary placement: slot={slot} item=dirt anchor={anchor} cell={place} changed=true"],rows
                    return rows[0]
                placement=nav.wait(accepted,"earned dirt not placed beyond boundary",30)
            finally:pointer.up("right","far-place")
            placed_ray=aim_cell(nav,place)
            nav.frame("far-side-earned-dirt-placed")
            second=nav.save_and_reopen();verify_after_place(second,spec)
            (out/"after-place-save.json").write_bytes(path.read_bytes())
            assert nav.read_save()==second and nav.reopens==3
            gate.settle(nav)
            reopened_placed_ray=aim_cell(nav,place)
            nav.frame("far-side-earned-dirt-reopened")
            reopened_removed_ray=removed_ray(aim_cell(nav,mine,hit=False),mine)
            nav.frame("far-side-natural-hole-reopened")
            report={"source":"actual ordinary native Survival from an openly pre-existing near-boundary fixture, not origin crossing",
                    "sign":sign,"seed":spec["seed"],"fixture_sha256":digest(raw),
                    "before_walk_sight":before,"walk_crossing":witness,"after_walk_frame":after,
                    "mine_sight":mine_sight,"mined_ray":mined_ray,"reopened_mined_ray":post_mine_ray,
                    "dig_saved":first,"place_anchor_sight":place_sight,"placement_face_receipt":expected_ray,"placement_receipt":placement,
                    "placed_ray":placed_ray,"reopened_placed_ray":reopened_placed_ray,
                    "reopened_removed_ray":reopened_removed_ray,"place_saved":second,
                    "initial_open_plus_real_reopens":nav.reopens,"ordinary_menu_receipts":panel.proofs,
                    "java_runtime_pair":False}
            (out/"outcomes.json").write_text(json.dumps(report,indent=2))
            print("Signed near-boundary Survival native route verified:",sign,flush=True)
        except Exception:
            (out/"driver-error.txt").write_text(traceback.format_exc(),encoding="utf-8")
            raise
        finally:
            if nav is not None:
                try:nav.release()
                except Exception:pass
            if panel is not None:(out/"menu-receipts.json").write_text(json.dumps(panel.proofs,indent=2))
            if child is not None:
                if driver.WIN:subprocess.run(["taskkill","/F","/T","/PID",str(child.pid)],stdout=subprocess.DEVNULL)
                else:
                    try:os.killpg(child.pid,signal.SIGTERM)
                    except ProcessLookupError:pass
                child.wait(timeout=15)
            if log.exists():
                (out/"native-events.log").write_bytes(log.read_bytes())


def self_test():
    # Deliberate fixture/receipt parser controls, not executed native evidence.
    spec={"sign":1,"seed":42,"start":[1018.5,2.,0.5],"goal":[1027.5,2.,0.5],
          "mine_cell":[1027,1,2],"place_anchor":[1028,1,-1],"place_cell":[1028,2,-1],"break_key":"atomic:dirt","yaw":math.pi/2}
    doc={"version":17,"world":{"version":14,"terrain":{"version":2,"seed":42,"removed":[],
            "pose":{"feet":spec["start"],"flying":False,"yaw":math.pi/2,"pitch":0.}},"blocks":[]},"slots":[None]*9,
         "drops":[],"life":{"dead":False},"vitals":{"health":20,"food":20}}
    exact_fixture(doc,spec)
    def rejects(fn):
        try:fn()
        except (AssertionError,KeyError,ValueError):return
        raise AssertionError("bad fixture accepted")
    rejects(lambda:exact_fixture(dict(doc,slots=[{"item":"minecraft:dirt","count":1}]+[None]*8),spec))
    rejects(lambda:exact_fixture(doc,dict(spec,goal=[1023.5,2.,.5])))
    rows=[{"feet":[1018.5+i*.2,2.,.5],"flying":False} for i in range(46)]
    assert validate_walk(rows,spec)["after"]["feet"][0]>1024
    rejects(lambda:validate_walk([rows[0]]*25+[rows[-1]],spec))
    rejects(lambda:validate_walk(rows[:-1]+[dict(rows[-1],flying=True)],spec))
    rejects(lambda:exact_fixture(doc,dict(spec,mine_cell=[1027,1,4]))) # outside pickup radius
    from atomic_menu_receipts import PREFIX as MENU_PREFIX
    for sign in ("positive","negative"):
        read_fixture(sign)
        # Synthetic parser unit fixture only; real failed CI replay uses
        # --replay-menu-log and retains the raw source independently.
        raw=MENU_PREFIX+json.dumps({"screen":"solo","language":"en","controls":[
            {"id":"solo.world.0","label":"far-1024-"+sign+"-fixture","enabled":True,"rect":[1,2,3,4]}]})+"\n"
        assert replay_menu_name(raw,sign)["normal_name_parser_accepted"]==world_display_name(sign)
    print("Near-boundary Survival fixture hashes, signed paths, menu name and continuity negative checks passed; no native game run.")


if __name__=="__main__":
    ap=argparse.ArgumentParser();ap.add_argument("exe",type=Path,nargs="?");ap.add_argument("out",type=Path,nargs="?")
    ap.add_argument("--sign",choices=("positive","negative"),default="positive");ap.add_argument("--self-test",action="store_true")
    ap.add_argument("--replay-menu-log",type=Path,help="parser-only recovery check using an actual failed native raw log")
    args=ap.parse_args()
    if args.self_test:self_test();sys.exit(0)
    if args.replay_menu_log:
        print(json.dumps(replay_menu_name(args.replay_menu_log.read_text(encoding="utf-8"),args.sign)))
        sys.exit(0)
    if not args.exe or not args.out:ap.error("exe and output folder required")
    native_route(args.exe.resolve(),args.out.resolve(),args.sign)
