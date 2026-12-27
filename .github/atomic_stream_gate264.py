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


def placement_top_destination(p):
    # Given an actual native hit, derive only its visible upper face.
    # The native ray must enter through the top inside the existing 0.07
    # inset, at real Creative reach. No hidden neighbor or world query.
    cell=tuple(p[5:])
    if min(cell)<=MISS or abs(cell[0])<=64:return None
    eye=(p[0],p[1]+1.62,p[2]);yaw,pitch=p[3:5]
    direction=(math.sin(yaw)*math.cos(pitch),math.sin(pitch),-math.cos(yaw)*math.cos(pitch))
    if direction[1]>=-1e-8:return None
    t=(cell[1]+1.-eye[1])/direction[1]
    if not 0.<t<5.:return None
    if not all(cell[i]+.07<eye[i]+t*direction[i]<cell[i]+.93 for i in (0,2)):return None
    if ray_box(eye,direction,cell,.07) is None:return None
    return cell[0],cell[1]+1,cell[2]


def placement_body_overlaps(feet,cell):
    # Actual V2 can_place_in_world bounds (movement.rs LOW/HIGH/EPS and
    # movement_v2_actions.rs): applies even while flying.
    lo=(-.3,0.,-.3);hi=(.3,1.8,.3);eps=.00001
    return all(feet[i]+lo[i]<cell[i]+1-eps and feet[i]+hi[i]>cell[i]+eps for i in range(3))


def safe_far_placement(p,row):
    dest=placement_top_destination(p)
    if dest is None or not row["flying"] or math.dist(p[:3],row["feet"])>=.10:return None
    if placement_body_overlaps(row["feet"],dest) or placement_body_overlaps(p[:3],dest):return None
    return dest


def place_far_wood(nav):
    """Real natural surface, safe physical approach, slot4 and right mouse."""
    mark=len(nav.log());nav.aim(0.,-1.50)
    nav.key("shift",True)
    try:
        nav.wait(lambda:(p:=nav.pose()) and min(p[5:])>MISS,
                 "no actual terrain surface detected while descending",65)
    finally:
        nav.key("shift",False)
    time.sleep(.35)
    # Slow software presentation can jump from an out-of-reach view to
    # actual ground contact in one displayed frame. We must not right-click
    # the top neighbor intersecting our own body. Use only the witnessed
    # natural hit as a steering cue and physically re-enable flight after a
    # real contact. No successful edit inferred from collision rejection.
    contacts=set();attempts=[];anchor=None;dest=None
    for _ in range(4):
        p=_fresh_sight(nav);r=frame(nav)
        observed=tuple(p[5:])
        if min(observed)>MISS and abs(observed[0])>64:anchor=observed
        assert anchor is not None,("far placement has no actual natural anchor",p)
        if (dest:=safe_far_placement(p,r)) is not None:break
        attempt={"actual_sight":p,"actual_body":r,"anchor":anchor}
        if not r["flying"]:
            contact=ground_contact_for_return(nav.log()[mark:])
            assert contact and contact["tick"] not in contacts,("unexplained failure to fly during far placement",r,contact)
            contacts.add(contact["tick"]);nav.release()
            proof=sibling("atomic_flight_input264").toggle(nav,"space",False)
            assert frame(nav)["flying"]
            attempt.update(contact=contact,real_two_edge_enable=proof)
        try:
            r=_return_neutral(nav,len(nav.log()))
            assert overhead_horizontal_region(r,anchor),("observed placement target outside safe vertical corridor",r,anchor)
            desired=(r["feet"][0],anchor[1]+2.8,r["feet"][2])
            _descend_return_view(nav,desired,anchor)
            p=_fresh_sight(nav);r=frame(nav)
            if not r["flying"]:raise ReturnFlightLost(("grounded after placement approach",r))
            eye=(p[0],p[1]+1.62,p[2]);delta=tuple(c+.5-e for c,e in zip(anchor,eye))
            nav.aim(math.atan2(delta[0],-delta[2]),max(-1.53,math.atan2(delta[1],math.hypot(delta[0],delta[2]))))
            p=_fresh_sight(nav);r=frame(nav)
            dest=safe_far_placement(p,r)
            attempt.update(after_sight=p,after_body=r,clear_top_destination=dest)
            attempts.append(attempt)
            if dest is not None:anchor=tuple(p[5:]);break
        except ReturnFlightLost as e:
            contact=ground_contact_for_return(nav.log()[mark:])
            assert contact and contact["tick"] not in contacts,("unexplained far placement flight loss",e,contact)
            attempts.append({**attempt,"contact_after_approach":contact,"retry":"real contact, no placement credited"})
    assert dest is not None,("no physically clear reachable far placement",attempts,p,r)
    # Select the default native wood hotbar slot; no inventory seeding.
    nav.press("4")
    nav.frame("creative-far-before-placement")
    p=_fresh_sight(nav);r=frame(nav)
    assert safe_far_placement(p,r)==dest and tuple(p[5:])==anchor,("physical pre-click placement changed",p,r,dest)
    print("Atomic QA far placement approach: "+json.dumps({"attempts":attempts,"anchor":anchor,"destination":dest,
          "pre_click_sight":p,"pre_click_body":r}),flush=True)
    edit_mark=len(nav.log())
    nav.mouse("right",True)
    try:
        rows=nav.wait(lambda:list(json_rows(nav.log()[edit_mark:],EDIT)),
                      "far physical right click did not edit a cell",30)
    finally:
        nav.mouse("right",False)
    placed=tuple(rows[0]["cell"])
    assert placed==dest and abs(placed[0])>64 and sum(abs(a-b) for a,b in zip(anchor,placed))==1,(anchor,placed,dest)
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


def _return_neutral(nav,mark,seconds=5):
    # Two *new* stable post-present frames after physical release. Avoid
    # steering from the frame that still contains the prior held key.
    def stable():
        rows=list(json_rows(nav.log()[mark:],PREFIX))
        if rows and not rows[-1]["flying"]:raise ReturnFlightLost(("grounded while waiting for physical release",rows[-1]))
        if len(rows)>=2 and math.dist(rows[-2]["feet"],rows[-1]["feet"])<.002:
            return rows[-1]
    return nav.wait(stable,"no neutral native return frames after key release",seconds)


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


def overhead_vertical_band(row,cell):
    # The top of the ACTUAL feasible Y interval comes from the same existing
    # strict 5-block eye-to-center distance (eye offset 1.62, center .5).
    # The lower clearance bound remains y+2.2. This is a steering cue, not
    # an alternate acceptance criterion: usable_overhead_view still decides.
    x,_,z=row["feet"]
    radius=math.hypot(x-cell[0]-.5,z-cell[2]-.5)
    assert radius<1.5,("vertical correction outside existing horizontal bound",row,cell)
    return cell[1]+2.2,cell[1]+math.sqrt(25.-radius*radius)-1.12


def overhead_height_action(row,cell):
    if not row["flying"]:raise ReturnFlightLost(("grounded before vertical height correction",row))
    if usable_overhead_view(row,cell):return None
    lower,upper=overhead_vertical_band(row,cell)
    if row["feet"][1]<lower:return "space"
    assert row["feet"][1]>=upper-1e-9,("unexpected rejected overhead height",row,cell)
    return "shift"


def overhead_pulse_plan(cadence_ms,key,phase):
    # A bounded OS held-key pulse, chosen from actual recent presentation
    # cadence. Shift has no early held-input receipt; keep its pulse shorter
    # than one recent frame and sweep the phase if it samples no movement.
    # Jump has an earlier physics-start sample; cap the hold even if that
    # sample never arrives. These are steering cues, not proof of motion.
    assert key in ("space","shift") and phase in (0,1,2)
    values=sorted(dt/1000. for dt in cadence_ms if math.isfinite(dt) and dt>0.)
    assert values,"no actual recent frame cadence for vertical pulse"
    median=values[(len(values)-1)//2]
    phase_delay=(0.,.38,.74)[phase]*min(median,.30)
    hold=(max(.025,min(.32,median*1.15)) if key=="space"
          else max(.012,min(.14,values[0]*.45)))
    return phase_delay,hold


def overhead_pulse_release_reason(key,events,elapsed,hold):
    # Jump down here was already consumed at physics start (not just OS
    # timestamp/button edge). Releasing now cannot undo that frame, but
    # avoids waiting for its expensive render and holding the next frame.
    if key=="space" and any(prefix=="Atomic stream jump sample: " and r["down"] is True
                            for prefix,r in events):return "consumed-jump-held"
    if elapsed>=hold:return "preplanned-deadline"
    return None


def _overhead_vertical_step(nav,row,key,cell):
    # Real input pulses with a preplanned release deadline: never wait for
    # post-present displacement before keyup. On a slow render, that old
    # policy sampled TWO vertical frames (all 12 Windows corrections in
    # 52167206051). Use three bounded phase choices only for true zero-motion
    # pulses, not additional motion attempts. Retain the existing 5 s budget.
    deadline=time.monotonic()+5.
    for phase in range(3):
        # Expire the ordinary native Jump double-tap window before another
        # Space edge, including a physically missed held sample.
        if key=="space":
            mark=len(nav.log());time.sleep(.45)
            row=_return_neutral(nav,mark,max(.01,deadline-time.monotonic()))
            if usable_overhead_view(row,cell):return row
            key=overhead_height_action(row,cell)
        if time.monotonic()>=deadline:return row
        recent=list(json_rows(nav.log(),PREFIX))[-8:]
        delay,hold=overhead_pulse_plan([r["dt_ms"] for r in recent],key,phase)
        time.sleep(delay)
        if time.monotonic()>=deadline:return row
        before=row;clock=sibling("atomic_flight_input264")
        with nav.log_path.open("rb",buffering=0) as fp:
            fp.seek(0,2);tail=clock.Tail(fp)
            started=time.monotonic();nav.key(key,True);down_return=time.monotonic()
            try:
                while True:
                    tail.poll();now=time.monotonic()
                    reason=overhead_pulse_release_reason(key,tail.events,now-started,hold)
                    if reason or now>=deadline:
                        reason=reason or "existing-step-deadline";break
                    time.sleep(min(.002,max(0.,hold-(now-started))))
            finally:
                nav.key(key,False)
            released=time.monotonic();tail.poll()
        stop=_return_neutral(nav,len(nav.log()),max(.01,deadline-time.monotonic()))
        signed=(stop["feet"][1]-before["feet"][1])*(1. if key=="space" else -1.)
        assert (signed>=-.002 and math.hypot(stop["feet"][0]-before["feet"][0],stop["feet"][2]-before["feet"][2])<.025), ("unexpected settled vertical pulse displacement",before,stop,key)
        print("Atomic QA overhead pulse: "+json.dumps({"cell":cell,"key":key,"phase":phase,
              "cadence_ms":[r["dt_ms"] for r in recent],"phase_delay_ms":delay*1000.,"planned_hold_ms":hold*1000.,
              "key_down_return_ms":(down_return-started)*1000.,"physical_release_return_ms":(released-started)*1000.,
              "release_reason":reason,"consumed_samples":[r for pref,r in tail.events if pref==clock.JUMP],
              "before":before,"after_release":stop,"observed_displacement":signed,
              "usable":usable_overhead_view(stop,cell)}),flush=True)
        if signed>.02 or usable_overhead_view(stop,cell):return stop
        row=stop
    return row  # missed physical sampling: never credit motion or a ray


def _descend_return_view(nav,desired,cell):
    # On loaded native Win32 (CI 52162115973) a full final Shift frame after
    # crossing a low nominal setpoint overshot y+2.2 on three attempts.
    # Enter near the upper edge of the existing viable corridor instead.
    # Correct vertical misses only by actual physical motion and release.
    # No ray is credited here; the same final body and strict ray check runs.
    start=frame(nav)
    if not start["flying"]:raise ReturnFlightLost(("grounded before physical descent",start))
    lower,upper=overhead_vertical_band(start,cell)
    if start["feet"][1]>=upper:
        first=move_axis(nav,1,upper-.12,.10,65,require_flight=True)
        r=_return_neutral(nav,len(nav.log()))
        print("Atomic QA overhead descent: "+json.dumps({"cell":cell,"desired":desired,"band":[lower,upper],
              "before":start,"first_crossing":first,"after_release":r,"usable":usable_overhead_view(r,cell)}),flush=True)
    else:r=_return_neutral(nav,len(nav.log()))
    for _ in range(4):
        key=overhead_height_action(r,cell)
        if key is None:return r
        after=_overhead_vertical_step(nav,r,key,cell)
        if math.dist(r["feet"],after["feet"])<=.02:return after
        r=after
    # On a persistent physical miss the caller still rejects and retries a
    # different actual viewpoint; no relaxation of the acceptance bounds.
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


def origin_ascent_witness(rows, cell):
    """Only actual same-column native ascent, with an actually reachable above-hole body."""
    rows=[r for r in rows if r["flying"]]
    assert rows, "no physically presented origin ascent"
    first=rows[0]["feet"]
    assert all(abs(r["feet"][i]-first[i])<.025 for r in rows for i in (0,2))
    gy=[r["feet"][1] for r in rows]
    assert max(gy)-min(gy)>20. and all(b+.002>=a for a,b in zip(gy,gy[1:])), "not a vertical escape corridor"
    views=[r for r in rows if usable_overhead_view(r,cell)]
    if not views:return None  # The original general native viewpoints are still available.
    cx,cz=math.floor(first[0]),math.floor(first[2])
    if not all(.30 < v < .70 for v in (first[0]-cx,first[2]-cz)):return None
    witness=min(views,key=lambda r:abs(r["feet"][1]-cell[1]-3.05))
    return {"ascent_observations":len(rows),"native_xz":[first[0],first[2]],"column":[cx,cz],
            "low_y":min(gy),"high_y":max(gy),"observed_view":witness["feet"]}


def shaft_body_safe(p, shaft, cell):
    # Body width .60: all occupied cells in X/Z identical to the actually
    # traversed shaft, not just the player's center. The actual ray still
    # has to pass exactly the SAME existing range/hit/interior validators.
    cx,cz=shaft["column"]; x,y,z=p
    return (cx+.301<=x<=cx+.699 and cz+.301<=z<=cz+.699 and
            math.hypot(x-cell[0]-.5,z-cell[2]-.5)<1.49)


def shaft_aimpoint(shaft,cell):
    cx,cz=shaft["column"];ox,oz=shaft["native_xz"]
    dx,dz=cell[0]+.5-ox,cell[2]+.5-oz
    length=math.hypot(dx,dz)
    return (max(cx+.35,min(cx+.65,ox+.14*dx/max(length,.001))),
            shaft["observed_view"][1],
            max(cz+.35,min(cz+.65,oz+.14*dz/max(length,.001))))


def shaft_step_heading(dx,dz,last):
    """Steer using observed native quantum. With equal quanta, a two-leg
    triangle can reach even substep offsets without oscillating past them."""
    d=math.hypot(dx,dz); direct=math.atan2(dx,-dz)
    if last and .001<d<.80*last:return direct+math.acos(d/(2.*last))
    return direct


def align_observed_shaft(nav,shaft,cell,target,transit):
    result=[];last=None
    for _ in range(9):
        r=_return_neutral(nav,len(nav.log()));p=r["feet"]
        assert p[1]>=transit-1.2
        if shaft_body_safe(p,shaft,cell):return r,result
        h=shaft_step_heading(target[0]-p[0],target[2]-p[2],last)
        nav.aim(h,-.4)
        mark=len(nav.log());nav.key("w",True)
        try:
            def moved():
                current=latest(nav.log()[mark:])
                if current and not current["flying"]:raise ReturnFlightLost("ground during measured shaft alignment")
                return current if current and math.dist((current["feet"][0],current["feet"][2]),(p[0],p[2]))>.02 else None
            nav.wait(moved,"no physical movement towards origin ascent footprint",5)
        finally:nav.key("w",False)
        after=_return_neutral(nav,len(nav.log()))
        last=math.hypot(after["feet"][0]-p[0],after["feet"][2]-p[2])
        result.append({"before":p,"after":after["feet"],"heading":h,"measured_step":last})
        if shaft_body_safe(after["feet"],shaft,cell):return after,result
    return _return_neutral(nav,len(nav.log())),result


def inspect_return_overhead(nav,cell,elevation,*,placed,label,flight_mark,shaft=None):
    # Never replay the old, low side-on placing pose; on 52153028040
    # returning to that pose auto-landed on wood, then walked into a wall.
    # Ascend first at the actual current X/Z, translate at the already
    # proven high travel elevation, then descend over the actual edit.
    attempts=[]
    recoveries=[]
    seen_contacts=set()
    candidates=[(None,p) for p in overhead_return_views(cell)]
    if shaft is not None:
        assert not placed
        candidates.insert(0,(shaft,shaft_aimpoint(shaft,cell)))
    for observed_shaft,desired in candidates:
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
            if observed_shaft:
                aligned,heading_feedback=align_observed_shaft(nav,observed_shaft,cell,desired,transit)
                ready=shaft_body_safe(aligned["feet"],observed_shaft,cell)
            else:
                if not overhead_horizontal_region(aligned,cell):
                    aligned,heading_feedback=_approach_overhead_region(nav,cell,transit)
                ready=overhead_horizontal_region(aligned,cell)
            if not ready:
                attempts.append({"desired_feet":desired,"actual_feet":aligned["feet"],
                                 "heading_feedback":heading_feedback,"retry":"actual high approach outside safe radial region; no descent"})
                continue
            _descend_return_view(nav,desired,cell)
            r=settle(nav)
            if observed_shaft:assert shaft_body_safe(r["feet"],observed_shaft,cell),("left witnessed footprint during purely vertical return",r)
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


def mining_anchor(p,placed):
    # Discovery only, from real native sight. A support block may be visible
    # while grounded; the actual mining contract below still requires flight,
    # independent signed location, strict body clearance, reach and interior.
    cell=tuple(p[5:])
    if min(cell)<=MISS or abs(cell[0])<=64:return None
    if abs(cell[0]-placed[0])+abs(cell[2]-placed[2])<2:return None
    return cell


def far_mining_discovery(p,row,placed):
    if not row["flying"]:return "ground-contact"
    if p and mining_anchor(p,placed) is not None:return "actual-ray"
    return None


def _descend_mining_discovery(nav,placed):
    nav.aim(0.,-1.40)
    at=len(nav.log());sight=sibling("atomic_sight264");nav.key("shift",True)
    try:
        def detected():
            text=nav.log()[at:];r=latest(text);p=sight.latest(text)
            if r and (kind:=far_mining_discovery(p,r,placed)):return p,r,kind
        return nav.wait(detected,"no independent native far ray or actual ground contact during descent",65)
    finally:
        nav.key("shift",False)


def _scan_mining_anchor(nav,placed):
    # A genuine ledge contact may leave the nearly vertical ray looking off
    # the supporting voxel. Physically scan four steep directions only.
    for yaw,pitch in ((0.,-1.53),(math.pi,-1.40),(math.pi/2.,-1.40),(3.*math.pi/2.,-1.40)):
        nav.aim(yaw,pitch);p=_fresh_sight(nav)
        if mining_anchor(p,placed) is not None:return p
    return None


def mine_far_natural(nav, placed, placed_pose):
    """One independent natural edit; recover only from observed contact."""
    nav.aim(0.,-.4)
    move_axis(nav,1,placed_pose[1]+4.,.35,45,require_flight=True)
    move_axis(nav,0,placed[0]+4.5,.35,45,require_flight=True)
    mark=len(nav.log());first_p,first_r,kind=_descend_mining_discovery(nav,placed)
    time.sleep(.35)
    anchor=mining_anchor(first_p,placed) if first_p else None
    attempts=[{"discovery":kind,"actual_sight":first_p,"actual_body":first_r}]
    contacts=set();fallback=False;candidate=None;p=None
    for _ in range(4):
        p=_fresh_sight(nav);r=frame(nav)
        if (seen:=mining_anchor(p,placed)) is not None:anchor=seen
        attempt={"actual_sight":p,"actual_body":r,"anchor":anchor}
        if not r["flying"]:
            contact=ground_contact_for_return(nav.log()[mark:])
            assert contact and contact["tick"] not in contacts,("unexplained flight loss during far mining",r,contact)
            contacts.add(contact["tick"])
            if anchor is None and (seen_p:=_scan_mining_anchor(nav,placed)) is not None:
                anchor=mining_anchor(seen_p,placed);attempt["physical_support_sight"]=seen_p
            nav.release();proof=sibling("atomic_flight_input264").toggle(nav,"space",False)
            assert frame(nav)["flying"]
            attempt.update(contact=contact,real_two_edge_enable=proof)
        try:
            r=_return_neutral(nav,len(nav.log()))
            if anchor is None:
                # No invented target. Once only, physically return via the
                # already witnessed placement pose to its separate eastward
                # approach and attempt genuine downward discovery again.
                if fallback:attempts.append(attempt);break
                fallback=True;nav.aim(0.,-.4)
                _return_axis(nav,1,placed_pose[1]+4.,.65)
                _return_axis(nav,0,placed_pose[0],.65)
                _return_axis(nav,2,placed_pose[2],.65)
                _return_axis(nav,0,placed[0]+4.5,.65)
                p,r,kind=_descend_mining_discovery(nav,placed)
                if p:anchor=mining_anchor(p,placed)
                attempts.append({**attempt,"retraced_known_placement":placed_pose,"discovery":kind,"actual_after":p})
                continue
            if not overhead_horizontal_region(r,anchor):
                # No arbitrary lateral drift around a new target: the exact
                # observed ray can be mined as-is only if it already meets
                # the original strict geometry. Otherwise use one fallback.
                p=_fresh_sight(nav)
                if not far_natural_target(p,placed,require_interior=False):
                    attempts.append({**attempt,"retry":"actual anchor outside safe corridor"});anchor=None;continue
            elif not far_natural_target(_fresh_sight(nav),placed,require_interior=False):
                _descend_return_view(nav,(r["feet"][0],anchor[1]+2.8,r["feet"][2]),anchor)
            p=_fresh_sight(nav);r=frame(nav)
            if not r["flying"]:raise ReturnFlightLost(("grounded after independent mining approach",r))
            # Always physically re-aim toward this actual candidate's center.
            # Retain the existing reach / body / inset predicate.
            if (seen:=mining_anchor(p,placed)) is not None:anchor=seen
            eye=(p[0],p[1]+1.62,p[2]);dx,dy,dz=(c+.5-e for c,e in zip(anchor,eye))
            nav.aim(math.atan2(dx,-dz),max(-1.53,math.atan2(dy,math.hypot(dx,dz))))
            p=_fresh_sight(nav);r=frame(nav)
            if not r["flying"]:raise ReturnFlightLost(("grounded while aiming separate mining target",r))
            candidate=far_natural_target(p,placed)
            attempts.append({**attempt,"actual_after_sight":p,"actual_after_body":r,"strict_candidate":candidate})
            if candidate and candidate[0]==anchor and math.dist(p[:3],r["feet"])<.10:break
            candidate=None
        except ReturnFlightLost as e:
            contact=ground_contact_for_return(nav.log()[mark:])
            assert contact and contact["tick"] not in contacts,("unexplained far mining flight loss",e,contact)
            attempts.append({**attempt,"contact_after_approach":contact,"retry":"real contact, no mining credited"})
    assert candidate,("no separate actual far natural target in strict reachable downward ray",attempts)
    cell,interior=candidate
    assert frame(nav)["flying"] and tile(cell) in columns(frame(nav),"mesh_ready")
    print("Atomic QA far mining approach: "+json.dumps({"attempts":attempts,"candidate":cell,
          "before_sight":p,"interior":interior}),flush=True)
    nav.frame("creative-far-natural-before-mining")
    p=_fresh_sight(nav);r=frame(nav);fresh=far_natural_target(p,placed)
    assert r["flying"] and math.dist(p[:3],r["feet"])<.10 and fresh and fresh[0]==cell,("actual pre-click mining target changed",p,r,cell)
    cell,interior=fresh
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
                             "edit_receipt":edit_row,"immediate_removed_sight":immediate,"discovery_attempts":attempts}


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
    origin_shaft=origin_ascent_witness(json_rows(log()[flight_mark:],PREFIX),cell)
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
        label="creative-evicted-edit-returned",flight_mark=return_mark,shaft=origin_shaft)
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
            "flight_enable":flight,"origin_ascent":origin_shaft,"edit":cell,"edit_column":origin,"initial_save":initial_save,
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
    # Actual Windows CI 52162115973 failing return, ZIP SHA256
    # dd6f62b730ec11460b8ab2058fd42e6b85909790eb564bb7475d476b609a1f2c.
    # Raw trace: each final pose lost the unchanged lower clearance bound
    # by one more physical Shift frame after crossing the old threshold.
    # Counterfactual steering replay only; this is NOT a native new run.
    wood_win=(98,20,4)
    windows_descents=[((98.76812744140625,4.565310478210449),22.7,
        [25.319995880126953,24.730789184570312,23.93343734741211,23.574865341186523,22.963747024536133,22.038543701171875]),
        ((98.38565063476562,4.5688276290893555),22.8,
        [25.691545486450195,25.144100189208984,24.468416213989258,23.440832138061523,22.659048080444336,21.82137107849121]),
        ((98.46133422851562,4.806459426879883),23.05,
        [25.626102447509766,24.897911071777344,23.808507919311523,23.23237419128418,22.035707473754883])]
    for (x,z),desired,ys in windows_descents:
        samples=[{"feet":[x,y,z],"flying":True} for y in ys]
        def release_one_more(threshold):
            i=next(i for i,y in enumerate(ys) if y<=threshold)
            return samples[i+1]
        old=release_one_more(desired+.45)
        assert old==samples[-1] and not usable_overhead_view(old,wood_win)
        assert overhead_height_action(old,wood_win)=="space"
        _,upper=overhead_vertical_band(samples[0],wood_win)
        planned=release_one_more(upper-.02)
        assert usable_overhead_view(planned,wood_win)
        assert overhead_height_action(planned,wood_win) is None
        assert overhead_height_action(samples[0],wood_win)=="shift"
    # Same ordinary Linux CI, origin candidate 2 was genuinely flying but
    # undershot the existing 16.2 lower limit by 0.001176. Two extra native
    # Shift frames past the former threshold were present. Keep strict
    # rejection and replay the high-edge steering cue without inventing a ray.
    # Streaming-Linux.zip SHA256 aa4c6fd30e31f7bbb3de0f9a57679e12baae55fde47e4f2b692eb94a39fc4b40.
    origin=(-4,14,6);x,z=-4.403976917266846,5.993960857391357
    ys=[18.01923179626465,17.636564254760742,17.269763946533203,
        16.913257598876953,16.54851531982422,16.198823928833008]
    samples=[{"feet":[x,y,z],"flying":True} for y in ys]
    i=next(i for i,y in enumerate(ys) if y<=16.8+.45)
    assert samples[i+2]==samples[-1] and not usable_overhead_view(samples[-1],origin)
    assert overhead_height_action(samples[-1],origin)=="space"
    _,upper=overhead_vertical_band(samples[0],origin)
    i=next(i for i,y in enumerate(ys) if y<=upper-.02)
    assert usable_overhead_view(samples[i+2],origin)
    assert overhead_height_action(samples[i+2],origin) is None
    assert not usable_overhead_view(dict(planned,flying=False),wood_win)
    assert not usable_overhead_view({"feet":[102.,23.,4.5],"flying":True},wood_win)
    # 3063b48 local real Linux failure (binary 0289c4fc…): after loaded
    # Shift descent the actual ray finally saw the natural top below a
    # grounded body. A right click was properly rejected by V2 body AABB.
    # Reproduce exact positive/negative geometry; never credit rejected click.
    landed_pose=(97.6970,20.,6.8231,.00360,-1.48520,97,19,6)
    landed_frame={"feet":[97.69701385498047,20.,6.823061943054199],"flying":False}
    assert placement_top_destination(landed_pose)==(97,20,6)
    assert placement_body_overlaps(landed_frame["feet"],(97,20,6))
    assert safe_far_placement(landed_pose,landed_frame) is None
    landed_contact={"edge":False,"feet":landed_frame["feet"],"flying_after":False,
        "flying_before":True,"ground_contact":True,"tick":822,"toggled":False,"window":0}
    assert ground_contact_for_return("Atomic stream flight: "+json.dumps(landed_contact)+"\n")==landed_contact
    # Actual previously successful Windows/Linux placement pre-click sights
    # from 52162115973. These must remain valid, not replaced with an imagined
    # anchor. Strict new pre-click guard still permits the exact recorded ray.
    for p,dest in [((98.4935,22.8561,4.8944,.00040,-1.49160,98,19,4),(98,20,4)),
                   ((97.5811,22.6920,3.9390,.00360,-1.48520,97,20,3),(97,21,3))]:
        r={"feet":p[:3],"flying":True}
        assert safe_far_placement(p,r)==dest
        assert safe_far_placement(p,dict(r,flying=False)) is None
        assert safe_far_placement(p,dict(r,feet=[p[0]+.2,p[1],p[2]])) is None
    # 83ed09c local native Linux: the independent real wood placement
    # succeeded at [98,21,3], then the far mining descent landed at tick1068
    # while the steep ray continuously missed over a ledge. Stop the physical
    # Shift on real grounding even if no sight qualifies, never infer a hit.
    wood_local=(98,21,3)
    mining_miss=(104.8033,22.,3.9505,.00360,-1.38920,MISS,MISS,MISS)
    mining_ground={"feet":[104.8033447265625,22.,3.950474500656128],"flying":False}
    assert mining_anchor(mining_miss,wood_local) is None
    assert far_mining_discovery(mining_miss,mining_ground,wood_local)=="ground-contact"
    assert far_mining_discovery(mining_miss,dict(mining_ground,flying=True),wood_local) is None
    # Genuine ground transition authorizes only a normal two-edge recovery.
    mining_contact={"edge":False,"feet":mining_ground["feet"],"flying_after":False,
        "flying_before":True,"ground_contact":True,"tick":1068,"toggled":False,"window":0}
    assert ground_contact_for_return("Atomic stream flight: "+json.dumps(mining_contact)+"\n")==mining_contact
    # Prior successful native Windows independent natural sight stays accepted.
    p=(103.2964,23.2135,4.8964,.46760,-1.43720,103,21,4)
    assert mining_anchor(p,(98,20,4))==(103,21,4)
    assert far_natural_target(p,(98,20,4))[0]==(103,21,4)
    # Actual Windows run 52167206051, exact ZIP SHA256
    # 664bb7f88edb17309a03eddb59e623cb2cc8ca69083585360c6f569ecc514fbb.
    # All 12 physical corrective presses were sampled for two motion
    # frames (before/first/second). The earlier post-present release policy
    # rejected every settled result. The first sample was already within
    # the unchanged strict band. This is a counterfactual timing model,
    # NOT new native result or a replay of unobserved input timestamps.
    pulse_trace=[
        (98.08007049560547, 4.362972259521484, 21.732341766357422, 22.995084762573242, 24.244840621948242, 205.8188, 185.4766),
        (98.08007049560547, 4.362972259521484, 24.244840621948242, 22.78507423400879, 21.451997756958008, 238.02190000000002, 209.07139999999998),
        (98.08007049560547, 4.362972259521484, 21.451997756958008, 22.74094581604004, 24.20221519470215, 235.05339999999998, 220.8473),
        (98.08007049560547, 4.362972259521484, 24.20221519470215, 22.989774703979492, 21.77178955078125, 211.4393, 221.8333),
        (98.08007049560547, 4.362972259521484, 21.32634925842285, 22.850238800048828, 24.563997268676758, 261.7836, 242.28810000000001),
        (98.08007049560547, 4.362972259521484, 24.563997268676758, 22.848735809326172, 21.13311767578125, 273.9043, 273.4569),
        (98.08007049560547, 4.362972259521484, 21.13311767578125, 22.741552352905273, 24.457965850830078, 285.1422, 262.9941),
        (98.08007049560547, 4.362972259521484, 24.457965850830078, 23.192331314086914, 21.566673278808594, 279.3783, 273.3473),
        (98.6610336303711, 4.769003391265869, 21.931625366210938, 23.36001205444336, 24.5957088470459, 218.2364, 245.43400000000003),
        (98.6610336303711, 4.769003391265869, 24.5957088470459, 23.073875427246094, 21.54745101928711, 241.6478, 261.79269999999997),
        (98.6610336303711, 4.769003391265869, 21.54745101928711, 23.0661678314209, 24.49053192138672, 206.8229, 236.12349999999998),
        (98.6610336303711, 4.769003391265869, 24.49053192138672, 23.25942611694336, 21.735200881958008, 224.0249, 245.4259),
    ]
    sampled_jump_ticks=iter((1001,1045,1480,1534,2130,2178))
    for x,z,before,first,second,dt1,dt2 in pulse_trace:
        b={"feet":[x,before,z],"flying":True};one={"feet":[x,first,z],"flying":True};two={"feet":[x,second,z],"flying":True}
        assert not usable_overhead_view(b,wood_win) and usable_overhead_view(one,wood_win) and not usable_overhead_view(two,wood_win)
        key=overhead_height_action(b,wood_win)
        plans=[overhead_pulse_plan([dt1,dt2],key,phase) for phase in range(3)]
        assert len({p[0] for p in plans})==3
        # A sampled Jump held event precedes the movement/render; the new
        # release oracle uses it, never the first post-present displacement.
        sample=[("Atomic stream jump sample: ",{"down":True,"pressed":True,"tick":next(sampled_jump_ticks) if key=="space" else 1001})]
        if key=="space":assert overhead_pulse_release_reason(key,sample,.02,plans[0][1])=="consumed-jump-held"
        else:assert overhead_pulse_release_reason(key,sample,.02,plans[0][1]) is None and plans[0][1]<min(dt1,dt2)/1000.
        assert overhead_pulse_release_reason(key,[],plans[0][1]+.001,plans[0][1])=="preplanned-deadline"
        assert overhead_pulse_release_reason(key,[(PREFIX,one)],.02,plans[0][1]) is None  # rendered motion does not govern release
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
    # Distinct real red CI routes, cryptographically identified in fixture:
    # Linux 2 of 3 origin views struck solid at y26; Windows failed at FAR y20.
    # The former candidates have no preexisting proof of a vertical passage.
    fixture=json.loads((Path(__file__).resolve().parents[1]/"docs/compat/native-return-ascent-52162115973.json").read_text())
    for host,src in fixture["hosts"].items():
        x,z=src["first_escape_xz"]
        rows=[{"flying":True,"feet":[x,y,z]} for y in src["native_moving_ascent_feet_y"]]
        shaft=origin_ascent_witness(rows,target)
        assert shaft and shaft["ascent_observations"]==(129 if host=="Linux" else 91)
        assert usable_overhead_view({"feet":shaft["observed_view"],"flying":True},target)
        assert shaft_body_safe(shaft["observed_view"],shaft,target)
        planned=shaft_aimpoint(shaft,target)
        assert shaft_body_safe(planned,shaft,target)
        assert all(not shaft_body_safe(p,shaft,target) for p in overhead_return_views(target))
        assert all(not usable_overhead_view({"feet":r["feet"],"flying":not r["contact"]},src["cell"]) for r in src["failed_approaches"])
        rejects(lambda:origin_ascent_witness(rows[:3],target))
        rejects(lambda:origin_ascent_witness(rows+[dict(rows[-1],feet=[x+1,rows[-1]["feet"][1],z])],target))
        rejects(lambda:origin_ascent_witness(rows+rows[-3:],target))
    for step in (.35,.7,1.35):
        for fraction in (.2,.45,.75):
            d=step*fraction;h=shaft_step_heading(d,0.,step)
            assert abs(math.hypot(d-step*math.sin(h),step*math.cos(h))-step)<1e-9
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
