"""Native V2 streaming gate: actual Play/Create, OS input, presentation and Save/Reopen.
No fixture save, commands, world write, teleport, input injection into the engine,
camera mutation, simulated frames or Java-world equivalence claim.
"""
from pathlib import Path
from types import SimpleNamespace
import argparse
import importlib.util
import json
import math
import os
import re
import sys
import time
import traceback

PREFIX = "Atomic stream frame: "
MESH = "Atomic stream mesh: "
EDIT = "Atomic stream edit: "
LIFECYCLE = re.compile(r"^Atomic stream (request|ready|stale|commit|initial)\b(.*)$")
MISS = -2147483648


def json_rows(text, prefix):
    for line in text.splitlines(keepends=True):
        if line.endswith("\n") and line.startswith(prefix):
            row = json.loads(line[len(prefix):])
            assert isinstance(row, dict), line
            yield row


def latest(log):
    # A newline is the commit: never consume a truncated concurrent output.
    end=log.rfind("\n")
    if end<0:return None
    # Avoid splitting the entire long native log on every feedback sample.
    start=log.rfind("\n"+PREFIX,0,end)
    if start>=0:start+=1
    elif log.startswith(PREFIX):start=0
    else:return None
    stop=log.find("\n",start,end+1)
    assert stop>=0
    return json.loads(log[start+len(PREFIX):stop])


def tile(cell):
    return (math.floor(cell[0]) // 32, math.floor(cell[2]) // 32)


def columns(row, key="columns"):
    values = row[key]
    assert all(len(pair) == 2 and all(type(x) is int for x in pair) for pair in values)
    out = set(map(tuple, values))
    assert len(out) == len(values)
    return out


def validate_frame(row):
    p = row["feet"]
    assert len(p) == 3 and all(math.isfinite(x) for x in p)
    assert math.isfinite(row["dt_ms"]) and row["dt_ms"] >= 0
    resident = columns(row)
    low = min(x for x,z in resident), min(z for x,z in resident)
    assert resident == {(x,z) for x in range(low[0], low[0]+4) for z in range(low[1],low[1]+4)}, resident
    ready, queued = columns(row,"mesh_ready"), columns(row,"mesh_queued")
    assert ready <= resident and queued <= resident, (ready,queued,resident)
    assert ready | queued == resident, ("holes in tracked geometry coverage", row)
    assert tile(p) in resident, ("player escaped committed terrain", row)
    assert type(row["flying"]) is bool
    return resident


def lifecycle(text):
    result = []
    for line in text.splitlines(keepends=True):
        if line.endswith("\n") and (m := LIFECYCLE.match(line.rstrip())):
            result.append({"event":m[1], "detail":m[2].strip(), "line":line.strip()})
    return result


def percentile(xs, q):
    xs = sorted(xs)
    return xs[max(0, math.ceil(q * len(xs))-1)]


def summarize(texts):
    # Inputs are individually marked active traversal phases. Do not mix
    # pause/save/reload or disjoint phase boundaries into timing statistics.
    sessions = [list(json_rows(text,PREFIX)) for text in texts]
    rows = [row for session in sessions for row in session]
    assert len(rows) >= 10, "insufficient physically presented frames"
    for r in rows:
        validate_frame(r)
    mesh = [row for text in texts for row in json_rows(text,MESH)]
    assert mesh, "no actual mesh build/commit evidence"
    dts = [r["dt_ms"] for r in rows]
    def timings(xs):
        return dict(count=len(xs),median_ms=percentile(xs,.5),p95_ms=percentile(xs,.95),
                    p99_ms=percentile(xs,.99),max_ms=max(xs),
                    over_16_7ms=sum(x>16.7 for x in xs),over_33_3ms=sum(x>33.3 for x in xs),
                    over_50ms=sum(x>50 for x in xs),over_100ms=sum(x>100 for x in xs))
    # The first presented frame after a resident-set change includes the
    # actual commit/render frame; do not compare a worker CPU duration to FPS.
    boundaries = [r["dt_ms"] for session in sessions for previous,r in zip(session,session[1:]) if columns(previous) != columns(r)]
    assert boundaries, "no actual changed committed window"
    return {"presented_frame_interval":timings(dts),"commit_frame_interval":timings(boundaries),
            "mesh_stage_duration":timings([m["ms"] for m in mesh]),
            "mesh_commit_stage_duration":timings([m["ms"] for m in mesh if m.get("added") or m.get("removed")]),
            "window_changes_after_present":len(boundaries),
            "samples_over_50ms":sum(x>50 for x in dts), "samples_over_100ms":sum(x>100 for x in dts),
            "host_note":"Native runner graphics/CPU only, not user GPU or Java parity"}


def sibling(name):
    spec=importlib.util.spec_from_file_location(name,Path(__file__).with_name(name+".py"))
    mod=importlib.util.module_from_spec(spec); spec.loader.exec_module(mod); return mod


def frame(nav):
    return nav.wait(lambda:latest(nav.log()),"no actual post-present streaming frame",40)


def settle(nav):
    def check():
        r=latest(nav.log())
        return r if r and not columns(r,"mesh_queued") and columns(r,"mesh_ready")==columns(r) else None
    r=nav.wait(check,"no complete actually presented resident geometry",120)
    validate_frame(r)
    return r


class ReturnFlightLost(AssertionError):
    pass


def move_axis(nav, axis, target, tolerance=1.0, timeout=260, reverse=None, require_flight=False):
    # Physical cardinal controls; feedback reads only normal presented position.
    # Y uses normal creative flight Space/Shift, not a state-setting mechanism.
    keys = [("d","a"), ("space","shift"), ("s","w")]
    start=frame(nav)
    if require_flight and not start["flying"]:raise ReturnFlightLost(("grounded before return movement",start))
    if abs(start["feet"][axis]-target)<=tolerance:
        return start
    pos=target>start["feet"][axis]
    key=keys[axis][0 if pos else 1]
    deadline=time.monotonic()+timeout
    nav.key(key,True)
    try:
        while time.monotonic()<deadline:
            r=latest(nav.log())
            if r:
                if require_flight and not r["flying"]:raise ReturnFlightLost(("grounded during return movement",r))
                if reverse and reverse(r):
                    return r
                if (r["feet"][axis]>=target-tolerance if pos else r["feet"][axis]<=target+tolerance):
                    return r
            time.sleep(.025 if reverse or tolerance<=.3 else .13)
        raise AssertionError(("native movement target not reached",axis,target,latest(nav.log())))
    finally:
        nav.key(key,False)


def return_near(nav, initial):
    # Use ordinary timed key transitions and actual feedback, allowing the
    # tolerance required by software-rendering frame cadence and OS key latency.
    nav.aim(0.,-.4)
    for axis in (0,2,1):
        for _ in range(5):
            r=frame(nav)
            if abs(r["feet"][axis]-initial[axis])<=.45:break
            move_axis(nav,axis,initial[axis],.24,260)
            time.sleep(.45)
        assert abs(frame(nav)["feet"][axis]-initial[axis])<=.85,(axis,frame(nav),initial)


def terrain(doc):
    return doc.get("world",doc)["terrain"]


def verify_far_edits(doc, placed, far_removed):
    """Strict independent far removal and placement in an ordinary saved world."""
    w=doc.get("world",doc)
    d=w["terrain"]
    placed,far_removed=tuple(placed),tuple(far_removed)
    assert abs(placed[0])>64 and abs(far_removed[0])>64
    # Neither the wood itself nor its natural supporting column can be the
    # independent mining witness. Require horizontally separated cells.
    assert abs(placed[0]-far_removed[0])+abs(placed[2]-far_removed[2])>=2
    assert list(far_removed) in d["removed"],("far natural removal lost",far_removed,d["removed"])
    assert list(placed) not in d["removed"],("far wood is not an independent placement",placed,d["removed"])
    assert list(placed) in w["blocks"] and [list(placed),"wood"] in w.get("materials",[]),("far wood lost",placed,w)
    assert list(far_removed) not in w["blocks"],("far natural hole refilled",far_removed,w["blocks"])
    assert all(tuple(c)!=far_removed for field in ("materials","shared_cubes","wood_axes","gates")
               for c,_ in w.get(field,[])),("far natural hole has explicit replacement metadata",far_removed,w)


def save(nav, edit, minimum_abs_x=None, placed=None, pending=False, far_removed=None):
    mark=len(nav.log())
    doc=nav.save_and_quit()
    save_rows=[line for line in nav.log()[mark:].splitlines() if line.startswith("Atomic stream save pending ")]
    witnessed_pending=any("generation=" in line for line in save_rows)
    before_mark=len(nav.log())
    assert nav.reopen()==doc, "ordinary reopen changed the persisted document"
    d=terrain(doc)
    assert d["version"]==2 and d["seed"]==nav.seed
    assert list(edit) in d["removed"],("ordinary persisted removal missing",edit,d["removed"])
    p=d["pose"]["feet"]
    if minimum_abs_x is not None:assert abs(p[0])>=minimum_abs_x,p
    if placed is not None:
        w=doc.get("world",doc)
        assert [list(placed),"wood"] in w.get("materials",[]),("placed wood absent from persisted ordinary world",placed,w.get("materials"))
    if far_removed is not None:
        assert placed is not None
        verify_far_edits(doc,placed,far_removed)
        verify_far_edits(nav.read_save(),placed,far_removed)
    def reopened():
        rows=list(json_rows(nav.log()[before_mark:],PREFIX))
        # The actual launcher/menu driver also requires a new first-frame marker.
        return rows[-1] if rows and math.dist(rows[-1]["feet"],p)<.06 else None
    r=nav.wait(reopened,"saved signed position not actually presented on reopen",75)
    return {"saved_feet":p,"reopened_feet":r["feet"],"removed":d["removed"],"terrain_version":d["version"],
            "placed":placed,"far_removed":far_removed,"pending_save_receipts":save_rows,
            "pending_save_requested":pending,"pending_save_verified":witnessed_pending}


def safe_edit_target(p):
    cell=tuple(p[5:])
    # Same existing exclusion: never mine the standing block or a nearby
    # player-body intersection. A ray miss is not an editable target.
    return min(cell)>MISS and math.hypot(cell[0]+.5-p[0],cell[2]+.5-p[2])>1.4


def choose_edit(nav, mode):
    # A natural ray target revealed by actual camera; no hidden terrain reads.
    initial=nav.pose()
    if nav.seed==42 and math.dist(initial[:3],(-2.5,14.,5.5))<.10:
        # Actual Linux native observation from run 52137755056, ZIP
        # sha256 e0f8bbbecdca46223b82ce290b43e53247d033430324ebbaef70e99c95bbde85.
        # The old sparse sweep passed THROUGH this valid ray at a transient
        # yaw, then continued to a closer rejected target. Aim at that exact
        # observed natural face with the original native mouse driver.
        observed=(-4,14,6)
        try:p=nav.aim(3.95399,-.60200,observed)
        except RuntimeError:p=None
        if p and tuple(p[5:])==observed and safe_edit_target(p):
            return p,observed
    for yaw,pitch in ((0.,-.52),(0.,-.75),(.8,-.67),(-.8,-.67),(3.95399,-.602),(math.pi,-.60)):
        p=nav.aim(yaw,pitch)
        if safe_edit_target(p):
            return p,tuple(p[5:])
    raise AssertionError(("no natural editable ray target",initial))


def edit_creative(nav):
    p,cell=choose_edit(nav,"creative")
    nav.frame("creative-natural-before-edit")
    mark=len(nav.log())
    nav.mouse("left",True)
    try:
        nav.wait(lambda:any(tuple(r["cell"])==cell for r in json_rows(nav.log()[mark:],EDIT)),
                 "physical creative removal not witnessed by actual mesh edit",25)
    finally:
        nav.mouse("left",False)
    nav.wait(lambda:nav.pose() and tuple(nav.pose()[5:])!=cell,"edited natural target still hit",20)
    nav.frame("creative-natural-after-edit")
    return list(p[:3]),cell


def place_far_wood(nav):
    """Reach an actual natural surface, place via ordinary slot4 & right mouse."""
    nav.aim(0.,-1.50)
    nav.key("shift",True)
    try:
        nav.wait(lambda:(p:=nav.pose()) and min(p[5:])>MISS,
                 "no actual terrain surface detected while descending",65)
    finally:
        nav.key("shift",False)
    time.sleep(.35)
    pose=nav.pose()
    anchor=tuple(pose[5:])
    assert abs(anchor[0])>64 and min(anchor)>MISS,("far placement has no actual natural anchor",pose)
    # Select the default native wood hotbar slot; no inventory seeding.
    nav.press("4")
    nav.frame("creative-far-before-placement")
    mark=len(nav.log())
    nav.mouse("right",True)
    try:
        rows=nav.wait(lambda:list(json_rows(nav.log()[mark:],EDIT)),
                      "far physical right click did not edit a cell",30)
    finally:
        nav.mouse("right",False)
    placed=tuple(rows[0]["cell"])
    assert abs(placed[0])>64 and sum(abs(a-b) for a,b in zip(anchor,placed))==1,(anchor,placed)
    p=nav.pose();dx,dy,dz=(placed[i]+.5-(p[i]+(1.62 if i==1 else 0.)) for i in range(3))
    p=nav.aim(math.atan2(dx,-dz),math.atan2(dy,math.hypot(dx,dz)),placed)
    assert tuple(p[5:])==placed
    nav.frame("creative-far-wood-presented")
    return placed,list(p[:3])


def check_placed_ray(nav,cell):
    p=nav.pose();dx,dy,dz=(cell[i]+.5-(p[i]+(1.62 if i==1 else 0.)) for i in range(3))
    p=nav.aim(math.atan2(dx,-dz),math.atan2(dy,math.hypot(dx,dz)),cell)
    assert tuple(p[5:])==tuple(cell)
    nav.frame("creative-far-wood-returned")
    return {"feet":p[:3],"ray_hit":p[5:],"yaw_pitch":p[3:5]}


def ray_box(eye, direction, cell, inset=0.):
    """Near/far distances to an actual voxel box within creative reach."""
    assert 0. <= inset < .5
    near,far=0.,5.  # target Creative block-interaction reach, not the former six
    for e,d,n in zip(eye,direction,cell):
        if abs(d)<1e-8:
            if not n+inset<e<n+1.-inset:return None
            continue
        a,b=sorted(((n+inset-e)/d,(n+1.-inset-e)/d))
        near=max(near,a);far=min(far,b)
    return (near,far) if near<far else None


def verify_removed_sight(p, cell):
    yaw,pitch=p[3:5]
    eye=(p[0],p[1]+1.62,p[2])
    direction=(math.sin(yaw)*math.cos(pitch),math.sin(pitch),-math.cos(yaw)*math.cos(pitch))
    # The *removed* cube must be pierced through its interior, not just grazed.
    interior=ray_box(eye,direction,cell,.07)
    hit=tuple(p[5:])
    assert interior is not None and hit!=tuple(cell),("actual return ray did not cross the missing cube",p,cell)
    returned=None
    if hit!=(MISS,MISS,MISS):
        assert len(hit)==3 and min(hit)>MISS,("incomplete native ray hit",p)
        # The real engine may legitimately hit the next cube near a corner.
        # Test its true full AABB, NOT a shrunken duplicate. Its first visible
        # surface must lie beyond the entire proven interior segment.
        returned=ray_box(eye,direction,hit)
        assert returned is not None and returned[0]>interior[1],("return ray occluded before edited cube",p,cell,interior,returned)
    return interior,returned


def far_hole_inspection_y(feet, cell):
    # Physically move to a vantage inside genuine interaction reach, not
    # merely within return_near's allowed per-axis positioning tolerance.
    # The far hole was mined looking down from outside the body. A foot
    # height 2.5 above its lower face keeps us above the empty cube.
    assert len(feet)==3 and len(cell)==3 and all(math.isfinite(n) for n in (*feet,*cell))
    return min(feet[1],cell[1]+2.5)


def check_ray_misses_original(nav, cell, label="creative-evicted-edit-returned"):
    p=nav.pose(); eye=(p[0],p[1]+1.62,p[2])
    delta=tuple(c+.5-e for c,e in zip(cell,eye))
    distance=math.sqrt(sum(d*d for d in delta))
    assert distance<5.,("return not close enough to verify removed cell",p,cell)
    nav.aim(math.atan2(delta[0],-delta[2]), math.atan2(delta[1],math.hypot(delta[0],delta[2])))
    p=nav.pose()
    interior,returned=verify_removed_sight(p,cell)
    nav.frame(label)
    return {"feet":p[:3],"yaw_pitch":p[3:5],"removed_cell":cell,"observed_hit":tuple(p[5:]),
            "removed_interior_entry_exit":interior,"visible_voxel_entry_exit":returned}


def observe_near_return_ray(p, cell):
    """Use the strict verifier. Only a geometrically proven obstruction or
    a mis-aim may request another real viewpoint; a restored target, invalid
    sentinel, or off-ray claimed voxel is terminal, never a search success."""
    assert len(p)==8 and all(math.isfinite(v) for v in p)
    hit=tuple(p[5:])
    assert hit!=tuple(cell),("removed cell is selected again",p,cell)
    assert hit==(MISS,MISS,MISS) or min(hit)>MISS,("incomplete live ray",p)
    eye=(p[0],p[1]+1.62,p[2]);yaw,pitch=p[3:5]
    direction=(math.sin(yaw)*math.cos(pitch),math.sin(pitch),-math.cos(yaw)*math.cos(pitch))
    assert math.dist(eye,tuple(c+.5 for c in cell))<5.,("actual viewpoint outside existing return bound",p,cell)
    try:
        interior,returned=verify_removed_sight(p,cell)
        return {"removed_interior_entry_exit":interior,"visible_voxel_entry_exit":returned}
    except AssertionError:
        interior=ray_box(eye,direction,cell,.07)
        blocker=None if hit==(MISS,MISS,MISS) else ray_box(eye,direction,hit)
        # A claimed off-ray voxel or overlapping/non-orderable hit cannot
        # be explained away by choosing another angle.
        if hit!=(MISS,MISS,MISS) and blocker is None:raise
        if interior is None:
            return {"retry":"actual mouse ray missed removed interior", "blocker":blocker}
        if blocker is not None and blocker[1]<=interior[0]:
            return {"retry":"actual unrelated voxel completely before removed interior",
                    "blocker":blocker,"removed_interior_entry_exit":interior}
        raise


def _fresh_sight(nav):
    at=len(nav.log());sight=sibling("atomic_sight264")
    return nav.wait(lambda:sight.latest(nav.log()[at:]),
                    "no fresh complete physical sight after viewpoint change",20)


def _align_viewpoint_axis(nav, axis, target, tolerance=.25):
    # A software-rendered OS key release can arrive one frame after crossing
    # the target. Re-check the actual stopped body, not the requested position.
    for _ in range(6):
        r=frame(nav)
        assert r["flying"],("ordinary flight lost during return inspection",r)
        if abs(r["feet"][axis]-target)<=tolerance:return r
        move_axis(nav,axis,target,.15,35)
        time.sleep(.35)
    return frame(nav)


def check_near_removed_from_independent_view(nav, cell, label="creative-evicted-edit-returned"):
    # The original near return can be blocked by a real hillside voxel:
    # seed 42 [−4,14,6] is top grass with [−3,14,6] dirt in front from
    # (−2.1815,13.6645,5.2188). The genuine Linux failure (52147216387)
    # must remain red at that ray. Approach from open height instead of
    # accepting a near miss or changing any geometric verifier threshold.
    # Every candidate is relative to the actually edited voxel, not a
    # fixture block, and reached by ordinary flight keys/native mouse.
    center=(cell[0]+.5,cell[1]+3.35,cell[2]+.5)
    candidates=(center,(center[0]-.75,center[1]-.10,center[2]),
                (center[0],center[1]-.10,center[2]-.75))
    attempts=[]

    def inspect(desired):
        p=_fresh_sight(nav);eye=(p[0],p[1]+1.62,p[2])
        delta=tuple(c+.5-e for c,e in zip(cell,eye))
        if math.sqrt(sum(d*d for d in delta))>=5.:
            attempts.append({"desired_feet":desired,"actual_sight":p,
                             "retry":"actual viewpoint outside existing bound; no ray credited"})
            return None
        nav.aim(math.atan2(delta[0],-delta[2]),max(-1.53,min(1.53,math.atan2(delta[1],math.hypot(delta[0],delta[2])))))
        p=_fresh_sight(nav)
        assert math.dist(p[:3],frame(nav)["feet"])<.10,("camera receipt and presented body diverge",p,frame(nav))
        result=observe_near_return_ray(p,cell)
        attempts.append({"desired_feet":desired,"actual_sight":p,**result})
        if "retry" in result:
            nav.frame(f"{label}-view-{len(attempts)}-occluded")
            return None
        # Strict verifier has passed on the fresh physical ray. Preserve the
        # accepted PNG and every earlier rejected/obstructed actual sight.
        nav.frame(label)
        return {"feet":p[:3],"yaw_pitch":p[3:5],"removed_cell":cell,"observed_hit":tuple(p[5:]),
                **result,"viewpoint_attempts":attempts}

    # The ordinary previously attained return remains a valid first attempt:
    # multiple authentic Linux/Windows receipts passed there. Only actual
    # obstruction/mis-aim or out-of-reach starts use the physical fallback.
    first=settle(nav)
    if proof:=inspect(first["feet"]):return proof
    for desired in candidates:
        nav.aim(0.,-.4)
        current=frame(nav)
        assert current["flying"],("return inspection requires ordinary Creative flight",current)
        # First ascend at the current horizontal position, then translate
        # above the edited column and descend only after actual alignment.
        transit=max(current["feet"][1],cell[1]+9.5)
        up=_align_viewpoint_axis(nav,1,transit,.3)
        assert up["feet"][1]>=cell[1]+8.,("did not reach overhead transit",up,cell)
        _align_viewpoint_axis(nav,0,desired[0])
        _align_viewpoint_axis(nav,2,desired[2])
        landed=frame(nav)
        if any(abs(landed["feet"][a]-desired[a])>.40 for a in (0,2)):
            attempts.append({"desired_feet":desired,"actual_feet":landed["feet"],
                             "retry":"overhead alignment not attained; no descent"})
            continue
        _align_viewpoint_axis(nav,1,desired[1],.25)
        r=settle(nav)
        assert tile(cell) in columns(r) and tile(cell) in columns(r,"mesh_ready"),r
        if any(abs(r["feet"][a]-desired[a])>.40 for a in (0,1,2)):
            attempts.append({"desired_feet":desired,"actual_feet":r["feet"],
                             "retry":"physical viewpoint not attained"})
            continue
        if proof:=inspect(desired):return proof
    raise AssertionError(("no independent real return ray through removed interior",cell,attempts))


def ground_contact_for_return(text):
    # Only the last actual flying-state transition may authorize a new
    # double-tap. A manual key toggle, unexplained state, or stale contact
    # before a later transition must not be accepted as physical landing.
    transitions=[r for r in json_rows(text,"Atomic stream flight: ")
                 if r["flying_before"]!=r["flying_after"]]
    if not transitions:return None
    r=transitions[-1]
    if (r["flying_before"] is True and r["flying_after"] is False
            and r["ground_contact"] is True and r["edge"] is False and r["toggled"] is False
            and r["window"]==0):
        return r
    return None


def overhead_return_views(cell):
    # Relative only to the ACTUAL edited cell. At 2.7+ blocks above its
    # base the player has clearance above the known wood top; the slight
    # horizontal offset avoids the nearly vertical mouse pitch clamp.
    x,y,z=cell
    return ((x+1.,y+2.7,z+.8),(x,y+2.8,z+.2),(x+.6,y+3.05,z+1.15))


def usable_overhead_view(row,cell):
    feet=row["feet"]
    if not row["flying"] or feet[1]<cell[1]+2.2:return False
    eye=(feet[0],feet[1]+1.62,feet[2])
    return (math.hypot(feet[0]-cell[0]-.5,feet[2]-cell[2]-.5)<1.5
            and math.dist(eye,tuple(c+.5 for c in cell))<5.)


def overhead_horizontal_region(row,cell):
    # Steering cue at proven high altitude, not final acceptance. At the
    # nominal descent height this 1.25 radial approach is comfortably inside
    # the unchanged 1.5 horizontal / 5 eye-to-center actual-ray bounds.
    x,_,z=row["feet"]
    return row["flying"] and math.hypot(x-cell[0]-.5,z-cell[2]-.5)<=1.25


def _return_neutral(nav,mark):
    # Two *new* stable post-present frames after physical release. Avoid
    # steering from the frame that still contains the prior held key.
    def stable():
        rows=list(json_rows(nav.log()[mark:],PREFIX))
        if rows and not rows[-1]["flying"]:raise ReturnFlightLost(("grounded while waiting for physical release",rows[-1]))
        if len(rows)>=2 and math.dist(rows[-2]["feet"],rows[-1]["feet"])<.002:
            return rows[-1]
    return nav.wait(stable,"no neutral native return frames after key release",5)


def _approach_overhead_region(nav,cell,transit):
    # Adapt the existing physical step_heading/observed_forward approach:
    # actual frame quanta, not guessed tiny key holds. Stop after the first
    # real displacement, then inspect two neutral frames before any next
    # correction. No position/state writes and no claimed target on a miss.
    feedback=[]
    observed_step=None
    steer=sibling("atomic-loop-food").step_heading
    for _ in range(6):
        initial=_return_neutral(nav,len(nav.log()))
        assert initial["feet"][1]>=transit-1.2,("lost overhead height before steering",initial)
        if overhead_horizontal_region(initial,cell):return initial,feedback
        x,_,z=initial["feet"]
        heading=steer(x,z,cell,observed_step)
        nav.aim(heading,-.4)
        mark=len(nav.log())
        nav.key("w",True)
        try:
            def moved():
                rr=latest(nav.log()[mark:])
                if rr and not rr["flying"]:raise ReturnFlightLost(("grounded while correcting overhead region",rr))
                return rr if rr and math.hypot(rr["feet"][0]-x,rr["feet"][2]-z)>.02 else None
            nav.wait(moved,"no actual forward movement in overhead correction",5)
        finally:
            nav.key("w",False)
        stop=_return_neutral(nav,len(nav.log()))
        observed_step=math.hypot(stop["feet"][0]-x,stop["feet"][2]-z)
        feedback.append({"before":initial,"after_release":stop,"heading":heading,"observed_step":observed_step})
        if overhead_horizontal_region(stop,cell):return stop,feedback
    return _return_neutral(nav,len(nav.log())),feedback


def _descend_return_view(nav,desired,cell):
    # Stop near the high edge of a genuine reachable view, not an exact
    # decimal y coordinate. The strict final body/ray check decides success.
    start=frame(nav)
    if not start["flying"]:raise ReturnFlightLost(("grounded before physical descent",start))
    if start["feet"][1]>desired[1]+.30:
        move_axis(nav,1,desired[1]+.25,.20,65,require_flight=True)
    r=_return_neutral(nav,len(nav.log()))
    # If the first coarse descent is a bit high, only correct by real
    # physical key feedback. Never descend farther merely for exact pose.
    if not usable_overhead_view(r,cell) and r["feet"][1]>cell[1]+3.1:
        move_axis(nav,1,desired[1],.24,35,require_flight=True)
        r=_return_neutral(nav,len(nav.log()))
    return r

def _return_axis(nav,axis,target,tolerance=.40):
    # The same 260 s cardinal travel ceiling as the former return_near.
    # The guard releases the OS key immediately if ordinary flight lands.
    for _ in range(5):
        r=frame(nav)
        if not r["flying"]:raise ReturnFlightLost(("grounded during return alignment",r))
        if abs(r["feet"][axis]-target)<=tolerance:return r
        distance=abs(r["feet"][axis]-target)
        # Keep the former long-traverse budget only for long signed
        # horizontal travel; short steering and ascent use existing bounds.
        budget=(65 if distance>8. else 35) if axis==1 else (260 if distance>8. else 35)
        move_axis(nav,axis,target,.24,budget,require_flight=True)
        mark=len(nav.log())
        time.sleep(.45) # also expires the ordinary 7-tick Jump tap window
        _return_neutral(nav,mark)
    r=frame(nav)
    if not r["flying"]:raise ReturnFlightLost(("grounded after return alignment",r))
    return r


def inspect_return_overhead(nav,cell,elevation,*,placed,label,flight_mark):
    # Never replay the old, low side-on placing pose; on 52153028040
    # returning to that pose auto-landed on wood, then walked into a wall.
    # Ascend first at the actual current X/Z, translate at the already
    # proven high travel elevation, then descend over the actual edit.
    attempts=[]
    recoveries=[]
    seen_contacts=set()
    for desired in overhead_return_views(cell):
        nav.aim(0.,-.4)
        contact=None
        start=frame(nav)
        if not start["flying"]:
            contact=ground_contact_for_return(nav.log()[flight_mark:])
            assert contact and contact["tick"] not in seen_contacts,("no new actual ground contact authorizes return flight",start,contact)
            seen_contacts.add(contact["tick"])
            nav.release()
            proof=sibling("atomic_flight_input264").toggle(nav,"space",False)
            assert frame(nav)["flying"]
            recoveries.append({"contact":contact,"real_two_edge_enable":proof})
        try:
            start=frame(nav)
            transit=max(elevation,cell[1]+9.5,start["feet"][1])
            if start["feet"][1]<transit-.7:
                up=_return_axis(nav,1,transit,.65)
            else:up=start
            assert up["feet"][1]>=transit-1.2 and up["flying"],("could not attain safe high transit",up,transit)
            _return_axis(nav,0,desired[0])
            aligned=_return_axis(nav,2,desired[2])
            if not aligned["flying"]:raise ReturnFlightLost(("grounded before descent",aligned))
            assert aligned["feet"][1]>=transit-1.2,("horizontal travel not at safe height",aligned,transit)
            aligned=_return_neutral(nav,len(nav.log()))
            heading_feedback=[]
            if not overhead_horizontal_region(aligned,cell):
                aligned,heading_feedback=_approach_overhead_region(nav,cell,transit)
            if not overhead_horizontal_region(aligned,cell):
                attempts.append({"desired_feet":desired,"actual_feet":aligned["feet"],
                                 "heading_feedback":heading_feedback,"retry":"actual high approach outside safe radial region; no descent"})
                continue
            _descend_return_view(nav,desired,cell)
            r=settle(nav)
            if not r["flying"]:raise ReturnFlightLost(("grounded after descent",r))
            assert tile(cell) in columns(r) and tile(cell) in columns(r,"mesh_ready"),r
            if not usable_overhead_view(r,cell):
                attempts.append({"desired_feet":desired,"actual_feet":r["feet"],"heading_feedback":heading_feedback,"retry":"not a reachable above-target body; no credited ray"})
                continue
            p=_fresh_sight(nav);eye=(p[0],p[1]+1.62,p[2])
            delta=tuple(c+.5-e for c,e in zip(cell,eye))
            if math.sqrt(sum(d*d for d in delta))>=5.:
                attempts.append({"desired_feet":desired,"actual_sight":p,"retry":"eye outside existing reach"})
                continue
            nav.aim(math.atan2(delta[0],-delta[2]),max(-1.53,min(1.53,math.atan2(delta[1],math.hypot(delta[0],delta[2])))))
            p=_fresh_sight(nav);r=frame(nav)
            if not r["flying"]:raise ReturnFlightLost(("grounded before ray receipt",r))
            assert math.dist(p[:3],r["feet"])<.10,("camera/body divergence on actual return",p,r)
            assert usable_overhead_view(r,cell),("actual eye/body moved outside safe return view",r,cell)
            if placed:
                eye=(p[0],p[1]+1.62,p[2]);yaw,pitch=p[3:5]
                direction=(math.sin(yaw)*math.cos(pitch),math.sin(pitch),-math.cos(yaw)*math.cos(pitch))
                inside=ray_box(eye,direction,cell,.07)
                hit=tuple(p[5:])
                if hit!=tuple(cell):
                    assert hit==(MISS,MISS,MISS) or min(hit)>MISS,("malformed live sight",p)
                    if hit!=(MISS,MISS,MISS):assert ray_box(eye,direction,hit) is not None,("live hit off ray",p)
                result=({"ray_hit":p[5:],"placed_interior_entry_exit":inside}
                        if inside is not None and hit==tuple(cell)
                        else {"retry":"native mouse ray did not hit actual wood interior"})
            else:
                result=observe_near_return_ray(p,cell)
            attempts.append({"desired_feet":desired,"transit_frame":up,"aligned_frame":aligned,"heading_feedback":heading_feedback,"actual_sight":p,**result})
            if "retry" in result:
                nav.frame(f"{label}-view-{len(attempts)}-rejected")
                continue
            nav.frame(label)
            return r,{"feet":p[:3],"yaw_pitch":p[3:5],"viewpoint_attempts":attempts,
                      "flight_recoveries":recoveries,**result,
                      **({} if placed else {"removed_cell":cell,"observed_hit":tuple(p[5:])})}
        except ReturnFlightLost as e:
            contact=ground_contact_for_return(nav.log()[flight_mark:])
            assert contact and contact["tick"] not in seen_contacts,("unexplained flight loss",e,contact)
            attempts.append({"desired_feet":desired,"retry":"native ground contact; no credited ray","contact":contact})
            nav.frame(f"{label}-view-{len(attempts)}-landed")
            # The next distinct candidate starts with a proven two-edge
            # native toggle. Never keep walking after a flight contact.
    raise AssertionError(("no reachable physical return ray",cell,attempts,recoveries))


def far_natural_target(p, placed, require_interior=True):
    """Only a real focused ray on a clearly independent nearby natural cell."""
    cell=tuple(p[5:])
    if min(cell)<=MISS or abs(cell[0])<=64:return None
    if abs(cell[0]-placed[0])+abs(cell[2]-placed[2])<2:return None
    eye=(p[0],p[1]+1.62,p[2])
    delta=tuple(c+.5-e for c,e in zip(cell,eye))
    # In ordinary creative flight mine below feet from outside the player
    # body; real ray within 5 blocks; keep target center closer than that.
    if not 1.0 < p[1]-cell[1] or math.sqrt(sum(d*d for d in delta))>=5.:return None
    yaw,pitch=p[3:5]
    direction=(math.sin(yaw)*math.cos(pitch),math.sin(pitch),-math.cos(yaw)*math.cos(pitch))
    interior=ray_box(eye,direction,cell,.07)
    return (cell,interior) if interior is not None or not require_interior else None


def mine_far_natural(nav, placed, placed_pose):
    """Continue the authentic +97 wood route with a separate physical mining edit.

    Focus run 52140978105 actual ground anchors were [97,20,3] (Linux)
    and [97,20,4] (Windows). Move a few blocks east of the verified wood,
    before the next +112 worker boundary, and discover the new target by
    actual live downward sight only. Never read/generate hidden terrain.
    """
    nav.aim(0.,-.4)
    move_axis(nav,1,placed_pose[1]+4.,.35,45)
    move_axis(nav,0,placed[0]+4.5,.35,45)
    nav.aim(0.,-1.40)
    nav.key("shift",True)
    try:
        nav.wait(lambda:(p:=nav.pose()) and far_natural_target(p,placed,require_interior=False),
                 "no separate actual far natural target in reachable downward ray",65)
    finally:nav.key("shift",False)
    time.sleep(.35)
    p=nav.pose(); candidate=far_natural_target(p,placed,require_interior=False)
    assert candidate,("far natural ray lost after physical descent",p,placed)
    cell,_=candidate
    # The near-vertical descending sight may legitimately graze a voxel edge.
    # Re-aim by native mouse toward the *observed* cell center before mining;
    # retain the strict 0.07-inset witness, do not broaden geometry tolerance.
    eye=(p[0],p[1]+1.62,p[2])
    dx,dy,dz=(c+.5-e for c,e in zip(cell,eye))
    p=nav.aim(math.atan2(dx,-dz),max(-1.53,math.atan2(dy,math.hypot(dx,dz))))
    candidate=far_natural_target(p,placed)
    assert candidate and candidate[0]==cell,("far natural center ray not precisely acquired",p,cell)
    cell,interior=candidate
    assert frame(nav)["flying"] and tile(cell) in columns(frame(nav),"mesh_ready")
    nav.frame("creative-far-natural-before-mining")
    mark=len(nav.log())
    nav.mouse("left",True)
    try:
        edit_row=nav.wait(lambda:next((r for r in json_rows(nav.log()[mark:],EDIT) if tuple(r["cell"])==cell),None),
                         "far physical left click did not remove actual natural cube",30)
    finally:nav.mouse("left",False)
    assert tile(cell) in columns(edit_row),("far edit was not in actual resident geometry",edit_row)
    nav.wait(lambda:nav.pose() and tuple(nav.pose()[5:])!=cell,"far removed natural target still hit",20)
    settle(nav)
    immediate=check_ray_misses_original(nav,cell,"creative-far-natural-after-mining")
    return cell,list(p[:3]),{"before_sight":p,"before_interior_entry_exit":interior,
                             "edit_receipt":edit_row,"immediate_removed_sight":immediate}


def creative(gui,win,log,out,win32,nav):
    out=Path(out); nav.capture_menus=True
    settle(nav)
    initial_mark=len(log())
    before_edit,cell=edit_creative(nav)
    initial_end=len(log())
    initial_save=save(nav,cell)
    flight_mark=len(log())
    origin=tile(cell)
    nav.aim(0.,-.4)
    assert not frame(nav)["flying"], "ordinary Creative unexpectedly begins in flight"
    flight=sibling("atomic_flight_input264").toggle(nav,"space",False)
    nav.wait(lambda:(r:=latest(log())) and r["flying"],"ordinary creative flight control did not activate",20)
    move_axis(nav,1,max(before_edit[1]+26.,55.),1.2,65)
    nav.aim(0.,-.4)
    # Reverse at the first actual request after starting a new positive leg, not
    # after an arbitrary timer. A stale/cancel receipt is required later.
    reversal_mark=len(log())
    def requested(_):
        return any(x["event"]=="request" for x in lifecycle(log()[reversal_mark:]))
    move_axis(nav,0,49.,.6,150,reverse=requested)
    assert requested(None),"physical flight never issued a worker request"
    reversal=frame(nav)
    move_axis(nav,0,reversal["feet"][0]-8.,.5,65)
    # Cold worker stripe completion is not bounded by an arbitrary 0.4s
    # sleep. Hold the actual reversed position, then observe the first
    # requested generation's explicit terminal decision before re-advancing.
    # A committed result remains a failure; waiting cannot relabel it stale.
    first_request=next(x for x in lifecycle(log()[reversal_mark:]) if x["event"]=="request")
    first_generation=re.search(r"generation=(\d+)",first_request["line"])[1]
    nav.wait(lambda:any(x["event"] in ("stale","commit") and
                        re.search(r"generation=(\d+)",x["line"])[1]==first_generation
                        for x in lifecycle(log()[reversal_mark:])),
             "first reversed request has no terminal native decision",45)
    reversal_end=len(log())
    move_axis(nav,0,98.,1.0)
    positive=settle(nav)
    assert positive["feet"][0]>64 and origin not in columns(positive) and origin not in columns(positive,"mesh_ready"),positive
    nav.frame("creative-positive-eviction")
    positive_end=len(log())
    placed, placed_pose=place_far_wood(nav)
    far_removed,far_removed_pose,far_mining=mine_far_natural(nav,placed,placed_pose)
    elevation=max(before_edit[1]+26.,55.)
    nav.aim(0.,-.4)
    move_axis(nav,1,elevation,1.2,65)
    # Continue east toward the first *cold* boundary after the far edit
    # (+112 center threshold). A westward reversal would mostly reuse cached
    # columns. Save via actual pause menu as soon as the worker request is
    # observed. Only a matching, live pending-generation save receipt counts,
    # never a wall-time inference.
    pending_mark=len(log())
    def pending_request(_):
        return any(x["event"]=="request" for x in lifecycle(log()[pending_mark:]))
    move_axis(nav,0,125.,.6,150,reverse=pending_request)
    assert pending_request(None),"physical move did not trigger save-time worker request"
    pending_end=len(log())
    far_positive=save(nav,cell,64.0,placed,pending=True,far_removed=far_removed)
    nav.aim(0.,-.4)
    negative_mark=len(log())
    move_axis(nav,0,-98.,1.0)
    negative=settle(nav)
    assert negative["feet"][0]<-64 and origin not in columns(negative) and origin not in columns(negative,"mesh_ready"),negative
    assert tile(placed) not in columns(negative) and tile(placed) not in columns(negative,"mesh_ready")
    assert tile(far_removed) not in columns(negative) and tile(far_removed) not in columns(negative,"mesh_ready")
    nav.frame("creative-negative-eviction")
    negative_end=len(log())
    negative_retirements={tuple(c) for r in json_rows(log()[negative_mark:negative_end],MESH) for c in r["removed"]}
    assert tile(placed) in negative_retirements and tile(far_removed) in negative_retirements,("far edit geometry was never actually retired",negative_retirements)
    far_negative=save(nav,cell,64.0,placed,far_removed=far_removed)
    far_return_mark=len(log())
    far_returned,placed_ray=inspect_return_overhead(nav,placed,elevation,placed=True,
        label="creative-far-wood-returned",flight_mark=far_return_mark)
    far_removed_return_frame,far_removed_ray=inspect_return_overhead(nav,far_removed,elevation,placed=False,
        label="creative-far-natural-evicted-returned",flight_mark=far_return_mark)
    nav.aim(0.,-.4)
    move_axis(nav,1,elevation,1.2,65,require_flight=True)
    far_return_end=len(log())
    far_additions={tuple(c) for r in json_rows(log()[far_return_mark:far_return_end],MESH) for c in r["added"]}
    assert tile(placed) in far_additions and tile(far_removed) in far_additions,("far edits geometry never actually returned",far_additions)
    return_mark=len(log())
    returned,ray=inspect_return_overhead(nav,cell,elevation,placed=False,
        label="creative-evicted-edit-returned",flight_mark=return_mark)
    assert origin in columns(returned) and origin in columns(returned,"mesh_ready"),returned
    return_end=len(log())
    final_save=save(nav,cell,placed=placed,far_removed=far_removed)
    assert nav.reopens==4,("all four ordinary save/reopen transactions are required",nav.reopens)
    # Reacquire the *same* removed origin after the fourth real reopen, at
    # the restored pose and ordinary saved view. A persisted JSON removal
    # alone is insufficient; the native ray must again pass the interior.
    fourth=settle(nav)
    p=_fresh_sight(nav)
    assert origin in columns(fourth,"mesh_ready") and usable_overhead_view(fourth,cell)
    assert math.dist(p[:3],fourth["feet"])<.10
    fourth_ray=observe_near_return_ray(p,cell)
    assert "retry" not in fourth_ray,("fourth reopen did not reproduce the actual removed ray",p,fourth_ray)
    nav.frame("creative-origin-fourth-reopen-returned")
    fourth_ray={**fourth_ray,"feet":p[:3],"yaw_pitch":p[3:5],"removed_cell":cell,"observed_hit":tuple(p[5:])}
    events=lifecycle(log())
    # Preserve granular independent proof even if the strict reversal check fails.
    report={"route":"ordinary Creative two physical Jump edges, physical movement, Save & Reopen",
            "flight_enable":flight,"edit":cell,"edit_column":origin,"initial_save":initial_save,
            "positive":positive,"negative":negative,"returned":returned,"return_ray":ray,
            "far_placed_wood":placed,"far_placed_column":tile(placed),"far_placed_pose":placed_pose,
            "far_placed_return_frame":far_returned,"far_placed_return_ray":placed_ray,
            "far_removed":far_removed,"far_removed_column":tile(far_removed),"far_removed_pose":far_removed_pose,
            "far_mining":far_mining,"far_removed_return_frame":far_removed_return_frame,
            "far_removed_return_ray":far_removed_ray,"ordinary_save_reopens":nav.reopens,
            "negative_native_mesh_retirements":sorted(negative_retirements),"far_native_mesh_additions":sorted(far_additions),
            "far_positive_save":far_positive,"far_negative_save":far_negative,"final_save":final_save,
            "fourth_reopen_frame":fourth,"fourth_reopen_ray":fourth_ray,
            "reversal_events":lifecycle(log()[reversal_mark:reversal_end]),"lifecycle":events,"java_runtime_pair":False}
    (out/"stream-route-partial.json").write_text(json.dumps(report,indent=2))
    # Timing only during active traversals, not launcher/menu or forced sleep.
    # Preserve all events plus commit frames for independent downstream review.
    phase_bounds=[("origin_natural_edit",initial_mark,initial_end),
                  ("ordinary_flight_ascent",flight_mark,reversal_mark),
                  ("reversal_and_positive_traverse",reversal_mark,positive_end),
                  ("far_placement_mining_and_pending_worker",positive_end,pending_end),
                  ("negative_traverse",negative_mark,negative_end),
                  ("far_return_both_edit_rays",far_return_mark,far_return_end),
                  ("origin_return_and_edit_ray",return_mark,return_end)]
    snapshot=log()
    phases=[snapshot[a:b] for _,a,b in phase_bounds]
    (out/"stream-active-travel-raw.txt").write_text("\n".join(phases))
    report["timing_phases"]=[{"phase":name,"presented_frames":len(list(json_rows(phase,PREFIX)))}
                             for (name,_,_),phase in zip(phase_bounds,phases)]
    assert all(p["presented_frames"]>0 for p in report["timing_phases"])
    report["metrics"]=summarize(phases)
    (out/"stream-route-partial.json").write_text(json.dumps(report,indent=2))
    # A pending request was observed and matched to the same generation at
    # the actual save, not merely an incidental worker log during a menu.
    def generation(line):
        m=re.search(r"generation=(\d+)",line)
        return int(m[1]) if m else None
    pending_reqs={generation(x["line"]) for x in lifecycle(log()[pending_mark:pending_end]) if x["event"]=="request"}
    saved_pending={generation(x) for x in far_positive["pending_save_receipts"]}
    assert far_positive["pending_save_verified"] and (pending_reqs & (saved_pending-{None})),("actual native save lacked pending request evidence",far_positive)
    reversal_events=lifecycle(log()[reversal_mark:reversal_end])
    requested_generations=[generation(x["line"]) for x in reversal_events if x["event"]=="request"]
    stale_generations={generation(x["line"]) for x in reversal_events if x["event"]=="stale"}
    committed_generations={generation(x["line"]) for x in reversal_events if x["event"]=="commit"}
    assert requested_generations and requested_generations[0] in stale_generations and requested_generations[0] not in committed_generations,("reversal did not demonstrably reject its first requested generation",reversal_events)
    return report


def _roof_entry_cue(feet):
    # Braking/wait cue only, never final acceptance. A high jump outside
    # the pocket (e.g. z=3.3) must not stop the forward key prematurely.
    x,y,z=feet
    return math.floor(x)==5 and math.floor(z)==2 and y>=1.9

def _roof_jump_feedback(text,jump):
    # Pre-present collision ticks and post-present feet are independent
    # receipts; require the latest actual view before deciding to release.
    shown=latest(text)
    if not shown:return None
    if _roof_entry_cue(shown["feet"]):return "entered"
    rows=jump.read_rows(text,jump.TICK)
    if rows and rows[-1]["landed"] and math.dist(rows[-1]["after"],shown["feet"])<.03:
        return "landed_outside"
    return None

def _test_survival_roof_feedback():
    # Real full Windows 52142248777 red (SHA e2f9faca…fbd8):
    # even at the crest it never entered z<3, then landed outside.
    # Real focused Win/Linux 52140978105 green: both entered this very
    # same generated pocket. These are observed feet, not injected state.
    assert not _roof_entry_cue((5.6923,1.0,3.3))
    assert not _roof_entry_cue((5.679593086242676,2.2522032260894775,3.299999952316284))
    assert _roof_entry_cue((5.300000190734863,2.0,2.8457882404327393))
    assert _roof_entry_cue((5.519136905670166,2.166109085083008,2.80814790725708))

def repeated_native_arcs(ticks,jump):
    starts=[i for i,t in enumerate(ticks) if t["started"]]
    ends=[i for i,t in enumerate(ticks) if t["landed"]]
    assert len(starts)>=2 and len(ends)>=2,("held Jump never produced two distinct complete grounded jumps",starts,ends)
    records=[]
    for i in starts:
        j=next((e for e in ends if e>i),None)
        assert j is not None,("accepted jump lacks actual landing",i,ends)
        assert ticks[i]["held"] and (i==starts[0] or not ticks[i]["edge"]),("repeated lift must not depend on new press",i,ticks[i])
        assert type(ticks[i]["tick"]) is int and ticks[i]["cooldown"]==10,ticks[i]
        seq=ticks[i:j+1]
        assert all(b["tick"]-a["tick"]==1 for a,b in zip(seq,seq[1:])),("lost logical tick within arc",i,j)
        records.append({"start":ticks[i]["tick"],"land":ticks[j]["tick"],"scalar":jump.validate_arc(seq,stationary=True)})
    assert all(b["start"]>a["land"] and b["start"]-a["start"]>=10 for a,b in zip(records,records[1:]))
    return records

def survival(gui,win,log,out,win32,nav):
    out=Path(out);nav.capture_menus=True
    jump=sibling("atomic_dry_jump_contract264")
    sight=sibling("atomic_sight264")
    settle(nav)
    nav.aim(0.,0.)
    mark=len(log())
    nav.key("space",True);nav.mouse("left",True)
    try:
        time.sleep(2.6)
    finally:
        nav.release()
    time.sleep(1.45)  # allow a final lift near keyup to finish; does not lengthen the hold
    ticks=jump.read_rows(log()[mark:],jump.TICK)
    starts=[i for i,t in enumerate(ticks) if t["started"]]
    ends=[i for i,t in enumerate(ticks) if t["landed"]]
    arcs=repeated_native_arcs(ticks,jump)
    first=arcs[0]["scalar"]
    assert not any(r["flying"] for r in json_rows(log()[mark:],PREFIX)), "Survival hold enabled flight"
    # Two separate real rising edges, not just one long repeat.
    double_at=len(log());nav.press("space",.06);nav.press("space",.06);time.sleep(1.1)
    dshown=list(json_rows(log()[double_at:],PREFIX));assert len(dshown)>=4 and all(not r["flying"] for r in dshown)
    assert not any(r["flying_after"] for r in json_rows(log()[double_at:],"Atomic stream flight:"))
    assert any(r["started"] for r in jump.read_rows(log()[double_at:],jump.TICK)), "double-tap never reached Survival player input"
    pointer=[line for line in log()[mark:].splitlines() if line.startswith("Atomic native pointer edge: ") and
             "left_pressed=true" in line and "bind_attack_down=true" in line and "active=true" in line]
    assert pointer, "actual held attack edge not observed"
    nav.frame("survival-held-space-hit-landed")
    # Proven native seed-2 natural tree route: move with physical A/D, ray acquire.
    # No test-only blocks or inventory. Target from independent past GUI evidence.
    nav.aim(0.,-.22)
    for _ in range(28):
        x=nav.pose()[0]
        if 5.08<=x<=5.95:break
        nav.press("d" if x<5.08 else "a",min(.30,max(.07,abs(5.4-x)/4.5)))
        time.sleep(.3)
    target=(5,2,2)
    p=nav.pose(); dx,dz=5.5-p[0],2.5-p[2]
    nav.aim(math.atan2(dx,-dz),math.atan2(2.5-p[1]-1.62,math.hypot(dx,dz)),target)
    nav.frame("survival-natural-log-target")
    edit_mark=len(log())
    nav.mouse("left",True)
    try:
        nav.wait(lambda:"Atomic GUI ordinary broken: atomic:wood at [5, 2, 2]" in log()[edit_mark:],
                 "physical seed2 natural tree removal failed",40)
    finally:nav.mouse("left",False)
    nav.wait(lambda:"Atomic GUI ordinary pickup:" in log()[edit_mark:],"natural log pickup not observed",25)
    saved=save(nav,target)
    report={"route":"ordinary Survival seed 2, held Space + Attack, natural log removal, Save & Reopen",
            "held_space_duration_s":2.6,"accepted_starts":starts,"actual_landings":ends,
            "first_jump_scalar":first,"held_complete_arcs":arcs,"survival_double_jump_frames":len(dshown),"native_pointer":pointer,"repeat_parity":"not compared to Java",
            "edited_cell":target,"save":saved,"java_runtime_pair":False}
    (out/"survival-stream-partial.json").write_text(json.dumps(report,indent=2))
    # Attempt the naturally suspended trunk clearance. Collision from positive
    # requested motion must be actually witnessed; absence is an explicit failure.
    # Ground and ceiling are sampled solely via native ray. If the route cannot
    # reach the natural obstruction, do not substitute a controlled fixture.
    # Natural seed-2 tree has three logs at Y=2,3,4 on support Y=1.
    # Earn a second removal at Y=3, keep Y=4 as the actual low roof.
    # This constructs no blocks; the tree and floor remain generated terrain.
    second=(5,3,2)
    p=nav.pose(); dx,dz=5.5-p[0],2.5-p[2]
    nav.aim(math.atan2(dx,-dz),math.atan2(3.5-p[1]-1.62,math.hypot(dx,dz)),second)
    mark=len(log());nav.mouse("left",True)
    try:
        nav.wait(lambda:"Atomic GUI ordinary broken: atomic:wood at [5, 3, 2]" in log()[mark:],
                 "second natural log removal not observed",40)
    finally:nav.mouse("left",False)
    nav.aim(0.,0.)
    # Native jump onto the actual one-block raised support and settle under
    # the remaining log. Slow software rendering may require short corrections.
    approach=[]
    for _ in range(18):
        p=nav.pose()
        if abs(p[2]-2.5)<=.19 and abs(p[0]-5.5)<=.19 and abs(p[1]-2.)<.08:break
        axis=0 if abs(p[0]-5.5)>.19 else 2
        delta=(5.5 if axis==0 else 2.5)-p[axis]
        key=("d" if delta>0 else "a") if axis==0 else ("s" if delta>0 else "w")
        if p[1]<1.9 and axis==2:
            # Windows full 52142248777: 0.13–0.38s W taps ended
            # while the body was still below the one-block support. Actual
            # ticks then had requested Z=0 at the useful crest. Keep W
            # physically held throughout that upward clearance window.
            # Release only when the presented feet enter the same pocket
            # or the actual arc has demonstrably landed outside; retries
            # are fresh ordinary inputs, never pose or state overrides.
            approach_mark=len(log())
            nav.key("space",True);nav.key(key,True)
            try:
                try:
                    outcome=nav.wait(lambda:_roof_jump_feedback(log()[approach_mark:],jump),
                                     "natural pocket approach produced no entered or landed frame",8)
                except RuntimeError:
                    # A completely unobserved physical jump may be retried;
                    # once its start is witnessed, require its actual result.
                    rows=jump.read_rows(log()[approach_mark:],jump.TICK)
                    if any(r["started"] for r in rows):
                        raise
                    outcome="no_start"
            finally:
                nav.release()
            time.sleep(.75)
            approach.append({"before":p[:3],"after":nav.pose()[:3],"actual_feedback":outcome})
        else:
            # A/D centering on the approach is ordinary level movement,
            # not another unnecessary jump. Once on the raised floor,
            # retain the previous exact centering correction/tolerances.
            nav.press(key,min(.18,max(.04,abs(delta)/4.5)));time.sleep(.28)
    report["pocket_approach"]=approach
    ceiling_pose=nav.aim(0.,1.50)
    ceiling=tuple(ceiling_pose[5:])
    report["ceiling_candidate"]={"feet":ceiling_pose[:3],"native_ray":ceiling}
    (out/"survival-stream-partial.json").write_text(json.dumps(report,indent=2))
    assert ceiling==(5,4,2) and math.floor(ceiling_pose[0])==5 and math.floor(ceiling_pose[2])==2 and \
           1.7<=ceiling[1]-ceiling_pose[1]<=3.05,("no natural nearby ceiling",ceiling_pose)
    nav.aim(0.,0.)
    mark=len(log())
    nav.press("space",.2)
    def landed():
        rows=jump.read_rows(log()[mark:],jump.TICK)
        return rows if rows and rows[-1]["landed"] else None
    rows=nav.wait(landed,"native ceiling jump did not land",20)
    assert any(r["requested"][1]>0 and r["moved"][1]<r["requested"][1] for r in rows),("no actual positive clipping",rows)
    assert abs(rows[-1]["after"][1]-rows[0]["before"][1])<.05,("native ceiling jump did not land at the same support",rows)
    report["ceiling_ticks"]=rows
    nav.frame("survival-ceiling-landed")
    report["final_save"]=save(nav,target)
    return report


def self_test():
    _test_survival_roof_feedback()
    # Actual 52153028040 Linux failure, Stream-Linux.zip SHA256
    # a7ffea18065cfad2634b435d1221435c0163a4589b3111efea92470a9c76535b:
    # Native descent reached the wood top, transitioned to grounded, then
    # conventional axis steering met a wall. Keep the old ray geometry bound.
    wood=(98,21,3);hole=(103,21,3)
    contact={"edge":False,"feet":[97.97431945800781,22.,3.9267172813415527],
             "flying_after":False,"flying_before":True,"ground_contact":True,
             "tick":798,"toggled":False,"window":0}
    flight_line="Atomic stream flight: "+json.dumps(contact)+"\n"
    assert ground_contact_for_return(flight_line)==contact
    assert ground_contact_for_return(flight_line.replace('"ground_contact": true','"ground_contact": false')) is None
    assert ground_contact_for_return(flight_line.replace('"edge": false','"edge": true')) is None
    final={"feet":[103.30000305175781,21.,3.700000047683716],"flying":False}
    assert not usable_overhead_view(final,hole)
    assert not usable_overhead_view({"feet":contact["feet"],"flying":False},wood)
    # Real first local 18c2aea failure: high pose is a legal approach
    # geometrically, despite missing the fabricated X waypoint by 0.505.
    actual_high={"feet":[98.505126953125,54.905303955078125,3.8973782062530518],"flying":True}
    assert overhead_horizontal_region(actual_high,(97,21,3))
    assert not overhead_horizontal_region({"feet":[99.02142333984375,54.905303955078125,3.944967746734619],"flying":True},(97,21,3))
    assert not overhead_horizontal_region(dict(actual_high,flying=False),(97,21,3))
    for cell in (wood,hole,(-4,14,6),(97,21,4),(101,22,4)):
        for p in overhead_return_views(cell):
            assert usable_overhead_view({"feet":p,"flying":True},cell)
    # Parser-only controlled fixtures. Explicitly NOT native game evidence.
    def row(x,low,dt):
        cs=[[a,b] for a in range(low,low+4) for b in range(-2,2)]
        return {"feet":[x,1.,0.], "dt_ms":dt, "columns":cs,
                "mesh_ready":cs[:-1],"mesh_queued":cs[-1:],"flying":True}
    a,b=row(0.,-2,1.),row(17.,-1,16.)
    def line(r,prefix=PREFIX):return prefix+json.dumps(r)+"\n"
    complete=line(a)+line(b)
    assert latest(complete)==b and latest(line(a)+line(b)[:-3])==a
    assert latest(line(a)[:-1]) is None and list(json_rows(line(a)[:-1],PREFIX))==[]
    assert tile([-0.01,0.,-32.01])==(-1,-2)
    # Exact real sight rows from the authenticated failed Linux CI trace:
    # the transient correct ray originally fell between the sparse samples.
    assert safe_edit_target((-2.5,14.,5.5,3.95399,-.602,-4,14,6))
    assert not safe_edit_target((-2.5,14.,5.5,3.29159,-.602,-3,15,6))
    assert not safe_edit_target((-2.5,14.,5.5,4.72199,-.61160,MISS,MISS,MISS))
    assert len(validate_frame(a))==16
    def rejects(fn):
        try:fn()
        except (AssertionError,ValueError,TypeError,KeyError):return
        raise AssertionError("deliberate parser fixture did not reject")
    # Real focused Linux sight from CI 52140978105, archive SHA-256
    # 04f0afd77b217d23acc5a830dde42f66fd695286418a28a3d628609eaa3ebbba.
    eye=(-2.6136,13.8238,5.2441,3.76199,-.554)
    target=(-4,14,6)
    inside,behind=verify_removed_sight(eye+(-4,14,7),target)
    assert 1.19<inside[0]<1.20 and 2.43<inside[1]<2.44 and 2.53<behind[0]<2.55
    # Independent native Windows failure in the same run (SHA-256
    # bc0068f9ac2f62fb743c00ceb7716a0690bda5bc5b9e07f41086f88372454536).
    win=(-2.8022,13.7,5.7606,3.91239,-.6788,-4,13,6)
    win_inside,win_behind=verify_removed_sight(win,target)
    assert .62<win_inside[0]<.63 and 1.99<win_inside[1]<2.0 and 2.10<win_behind[0]<2.11
    assert verify_removed_sight(eye+(MISS,MISS,MISS),target)[1] is None
    rejects(lambda:verify_removed_sight(eye+target,target))  # removed target still hit
    rejects(lambda:verify_removed_sight(eye+(-3,15,5),target))  # closer true occluder
    rejects(lambda:verify_removed_sight(eye+(-40,14,7),target))  # false hit off ray
    rejects(lambda:verify_removed_sight(eye+(MISS,14,7),target))  # corrupted sentinel
    # Authenticated native return rows, not simulated movement. The exact
    # Linux failure CI 52147216387 (ZIP SHA256 21c1cf946dfecdfface9403219c2d7940f9a7883f7f95d0f8377bc276c3b25ed)
    # remains rejected by the verifier, and qualifies only as a reason to try
    # a different physically attained viewpoint. Prior real Linux/Windows
    # successes remain accepted without changing the verifier.
    failed=(-2.1815,13.6645,5.2188,3.94439,-.4004,-3,14,6)
    rejects(lambda:verify_removed_sight(failed,target))
    obstructed=observe_near_return_ray(failed,target)
    assert "retry" in obstructed and obstructed["blocker"][1]<obstructed["removed_interior_entry_exit"][0]
    for old in [(-2.8448,13.7041,5.4384,3.70439,-.5828,-4,14,7),
                win,(-2.8272,13.6919,5.7806,3.89639,-.6884,-4,13,6)]:
        proof=observe_near_return_ray(old,target)
        assert "retry" not in proof and proof["visible_voxel_entry_exit"][0]>proof["removed_interior_entry_exit"][1]
    rejects(lambda:observe_near_return_ray(eye+target,target))
    rejects(lambda:observe_near_return_ray(eye+(-40,14,7),target))
    rejects(lambda:observe_near_return_ray(eye+(MISS,14,7),target))
    # Fixture checks for the independent far edits, not evidence that the
    # proposed mining route has executed. The original wood coordinate is
    # an actually recorded Windows location; far removed is a test fixture.
    old_windows_feet=(101.8985,26.3,4.9029); observed_hole=(101,22,4)
    center=lambda feet:math.dist((feet[0],feet[1]+1.62,feet[2]),tuple(float(c)+.5 for c in observed_hole))
    assert center(old_windows_feet)>5.4  # genuine triggering position, keep rejecting
    assert far_hole_inspection_y(old_windows_feet,observed_hole)==24.5
    assert center((old_windows_feet[0],24.5,old_windows_feet[2]))<4.0
    assert far_hole_inspection_y((101.9,24.,4.9),observed_hole)==24.
    far_wood=(97,21,4); far_hole=(101,20,4)
    good={"terrain":{"removed":[[-4,14,6],list(far_hole)]},
          "blocks":[list(far_wood)],"materials":[[list(far_wood),"wood"]]}
    verify_far_edits(good,far_wood,far_hole)
    rejects(lambda:verify_far_edits(good,far_wood,far_wood))
    rejects(lambda:verify_far_edits(good,far_wood,(-4,14,6)))
    rejects(lambda:verify_far_edits(dict(good,terrain={"removed":[[-4,14,6]]}),far_wood,far_hole))
    rejects(lambda:verify_far_edits(dict(good,blocks=[list(far_wood),list(far_hole)]),far_wood,far_hole))
    rejects(lambda:verify_far_edits(dict(good,materials=[[list(far_wood),"wood"],[list(far_hole),"grass"]]),far_wood,far_hole))
    rejects(lambda:verify_far_edits(dict(good,terrain={"removed":[list(far_hole),list(far_wood)]}),far_wood,far_hole))
    # Exact focused Windows wood ray must never qualify as an independent
    # natural mining target (same column/placement), even in native replay.
    assert far_natural_target((97.3984,24.8,4.9011,.20520,-1.4884,97,21,4),far_wood) is None

    rejects(lambda:validate_frame(dict(a,feet=[999.,1.,0.])))
    rejects(lambda:validate_frame(dict(a,mesh_queued=[])))
    rejects(lambda:validate_frame(dict(a,dt_ms=float("nan"))))
    rejects(lambda:validate_frame(dict(a,columns=a["columns"]+[a["columns"][0]])))
    rejects(lambda:list(json_rows(PREFIX+"{bad}\n",PREFIX)))
    log=line(a)*5+line({"ms":3.,"added":[[2,0]],"removed":[[-2,0]]},MESH)+line(b)*5
    audit=summarize([log])
    assert audit["commit_frame_interval"]=={"count":1,"median_ms":16.,"p95_ms":16.,"p99_ms":16.,"max_ms":16.,
        "over_16_7ms":0,"over_33_3ms":0,"over_50ms":0,"over_100ms":0}
    assert audit["presented_frame_interval"]["count"]==10
    assert lifecycle("Atomic stream request generation=2 low=-1,-2\nAtomic stream stale generation=2 low=-1,-2 wanted=-2,-2\n")[-1]["event"]=="stale"
    print("Native stream diagnostic parser fixtures passed; no game boot or native result.")


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("exe",type=Path,nargs="?");parser.add_argument("out",type=Path,nargs="?")
    parser.add_argument("--route",choices=["all","creative","survival"],default="all")
    parser.add_argument("--seed",type=int);parser.add_argument("--self-test",action="store_true")
    args=parser.parse_args()
    if args.self_test:
        self_test();sys.exit(0)
    parser.error("exe and output folder required") if not args.exe or not args.out else None
    assert args.seed is None or args.route!="all","select one explicit route to override seed"
    args.out=args.out.resolve();args.out.mkdir(parents=True,exist_ok=True)
    os.environ["ATOMIC_TEST_STREAM"]="1"
    os.environ["ATOMIC_TEST_SIGHT"]="1"
    driver=sibling("atomic-seeded-window")
    errors={}
    routes=["creative","survival"] if args.route=="all" else [args.route]
    # Execute the independent routes even if one fails, so the artifact
    # distinguishes signed traversal from dry movement evidence.
    for route in routes:
        try:
            seed=args.seed if args.seed is not None else (42 if route=="creative" else 2)
            assert route!="survival" or seed==2,"This survival natural-log route is preregistered for seed 2"
            if route=="survival":os.environ["ATOMIC_TEST_DRY_JUMP"]="1"
            else:os.environ.pop("ATOMIC_TEST_DRY_JUMP",None)
            target=args.out/route if args.route=="all" else args.out
            target.mkdir(parents=True,exist_ok=True)
            def preserve(gui,win,log,out,win32,nav):
                try:
                    return (creative if route=="creative" else survival)(gui,win,log,out,win32,nav)
                finally:
                    prefixes=("Atomic stream ","Atomic sight:", "Atomic dry jump ",
                              "Atomic GUI ordinary broken:", "Atomic native pointer edge:")
                    (Path(out)/"diagnostic-trace.txt").write_text("\n".join(
                        line for line in log().split("\n")[:-1] if line.startswith(prefixes))+"\n")
            driver.run(args.exe.resolve(),target,seed,route,extension=SimpleNamespace(run=preserve))
        except Exception:
            errors[route]=traceback.format_exc()
            print(errors[route],flush=True)
    (args.out/"route-status.json").write_text(json.dumps({"routes":routes,"errors":errors,"native_gate_passed":not errors},indent=2))
    if errors:sys.exit(1)
