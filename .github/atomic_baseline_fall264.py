"""Native seed42 dry fall: brake on actual presented coordinates before water.
No fixture save, direct pose/velocity edits, damage injection, or clock override.
The original 0 < health <= 14 and visible B3/recovery/save gates remain.
"""
import math
import re
import time
import atomic_sight264
import atomic_stream_gate264 as stream

# The older 1.4 cue could leave the body inside a non-colliding but selectable
# sugar cane at (-3,1,0). Stop above the adjacent grass ledge instead. Do not
# skip the sight, ignore the plant or substitute Y for an actual ray hit.
BRAKE_Z=1.65
SPAWN=(-2.5,14.,5.5)
AIR=re.compile(r"Atomic survival air: supply=(-?\d+) submerged=(true|false) health=([0-9.]+)")
VITALS=re.compile(r"Atomic survival vitals: health=([0-9.]+) food=(\d+) saturation=([0-9.]+) exhaustion=([0-9.]+)")


def wet_events(text):
    return [dict(air=int(a),health=float(h)) for a,w,h in AIR.findall(text) if w=='true']


def vitals(text):
    return [(float(h),int(f),float(s),float(e)) for h,f,s,e in VITALS.findall(text)]


def dry_fall_hurt(text):
    if wet_events(text):return None
    return next((v for v in vitals(text) if 0<v[0]<=14),None)


def dry_region(feet):
    x,y,z=feet
    # Whole-body safe generated dry landing along x=-2.5. The production
    # V2 test qualifies 48 schedules: yaw ±.022, 16.67..320 ms, 0/1
    # additional movement frame after real braking; the old 1.4 test stays intact.
    return -2.75<=x<=-2.25 and .35<=z<=1.65 and .999<=y<=4.001 and abs(y-round(y))<.02


def actual_support_cells(feet):
    x,y,z=feet
    level=round(y)-1
    # Candidate cells are only the true 0.6-wide body footprint. A
    # lower block under the eye's central ray is NOT a support witness.
    return [(cx,level,cz) for cx in range(math.floor(x-.3),math.floor(x+.3)+1)
            for cz in range(math.floor(z-.3),math.floor(z+.3)+1)
            if min(x+.3,cx+1)-max(x-.3,cx)>.001 and min(z+.3,cz+1)-max(z-.3,cz)>.001]


def _support_sight(nav,log,feet):
    def fresh():
        mark=len(log())
        p=nav.wait(lambda:atomic_sight264.latest(log()[mark:]),"no new actual dry support sight",6)
        assert math.dist(p[:3],feet)<.06 and dry_region(p[:3]),("actual body moved before dry support ray",p,feet)
        return p
    candidates=actual_support_cells(feet)
    attempts=[]
    def inspect(p,desired):
        hit=tuple(p[5:])
        # "Atomic sight" prints XYZ at four decimals. The streamed stable
        # body uses full precision; Windows actually stood at z=1.000008225
        # although the sight record says 1.0000. Do not credit a boundary
        # graze: steer again for a demonstrated interior ray instead.
        eye=(feet[0],feet[1]+1.62,feet[2]);yaw,pitch=p[3:5]
        direction=(math.sin(yaw)*math.cos(pitch),math.sin(pitch),-math.cos(yaw)*math.cos(pitch))
        segment=None if min(hit)<=stream.MISS else stream.ray_box(eye,direction,hit,.001)
        attempts.append({"desired":desired,"actual_sight":p,"precise_eye":eye,"required_voxel_inset":.001,
                         "visible_voxel_entry_exit":segment,"credited":hit in actual_support_cells(feet) and segment is not None and segment[0]<4.5})
        return attempts[-1]["credited"]
    # Preserve the original real center-down sight even if a lower cell is
    # seen. Native body support can be an adjacent higher ledge.
    nav.aim(3*math.pi/2,-1.50)
    p=fresh()
    if inspect(p,None):return p,attempts
    for cell in candidates:
        x,y,z=feet;cx,cy,cz=cell
        # Aim inside the overlap of the ACTUAL body footprint with each
        # candidate; no hidden terrain query and no simulated result.
        tx=(max(x-.3,cx)+min(x+.3,cx+1))*.5
        tz=(max(z-.3,cz)+min(z+.3,cz+1))*.5
        delta=(tx-x,cy+.55-(y+1.62),tz-z)
        nav.aim(math.atan2(delta[0],-delta[2]),max(-1.53,math.atan2(delta[1],math.hypot(delta[0],delta[2]))))
        p=fresh()
        if inspect(p,cell):return p,attempts
    raise AssertionError(("no actual native ray to any overlapping dry support",feet,candidates,attempts))


def run(nav,log,capture_hurt):
    initial=stream.frame(nav)
    assert math.dist(initial["feet"],SPAWN)<.06 and not initial["flying"],("not ordinary fresh seed42 spawn",initial)
    # Original D from seed42 opening yaw is north. Explicitly physically
    # aim at that same heading rather than relying on pointer spawn jitter.
    nav.aim(3*math.pi/2,-.17)
    mark=len(log())
    deadline=time.monotonic()+30
    history=[]
    nav.key("d",True)
    try:
        while time.monotonic()<deadline:
            raw=log()[mark:]
            assert not wet_events(raw),("entered water rather than the real dry fall",wet_events(raw))
            r=stream.latest(raw)
            if r:
                assert not r["flying"]
                x,y,z=r["feet"]
                if not history or math.dist(history[-1],r["feet"])>.30:history.append(r["feet"])
                assert -2.75<=x<=-2.25 and z>=.35,("left qualified north cliff route",r)
                if z<=BRAKE_Z:break
            time.sleep(.010)
        else:raise AssertionError(("no physically observed dry cliff brake cue",history))
    finally:
        nav.key("d",False)
    # Release all horizontal input and wait for ordinary gravity+collision.
    # No further walking into the lake, no acceptance based on coordinates
    # alone: four fresh stationary frames, dry air, old HP threshold.
    release_mark=len(log())
    def settled():
        raw=log()[mark:]
        assert not wet_events(raw),("actual route wetted body",wet_events(raw))
        rr=list(stream.json_rows(log()[release_mark:],stream.PREFIX))
        if len(rr)<4:return None
        latest=rr[-4:]
        if any(r["flying"] for r in latest):raise AssertionError(("ordinary Survival flight during fall",latest))
        if max(math.dist(r["feet"],latest[-1]["feet"]) for r in latest)>.02:return None
        if not dry_region(latest[-1]["feet"]):return None
        hurt=dry_fall_hurt(raw)
        return (latest,hurt) if hurt else None
    stable,hurt=nav.wait(settled,"no natural grounded dry fall damage",max(.1,deadline-time.monotonic()))
    # Record the unchanged B3 damaged-heart proof immediately, before
    # spending actual game time on the independent support sight.
    damaged=capture_hurt()
    p,support_attempts=_support_sight(nav,log,stable[-1]["feet"])
    assert not wet_events(log()[mark:])
    nav.frame("witness-42-dry-support")
    return hurt,{"physical_key":"D","initial_feet":initial["feet"],"brake_z":BRAKE_Z,
                 "brake_frame":r,"movement_witnesses":history,"neutral_ground_frames":stable,
                 "support_candidates":actual_support_cells(stable[-1]["feet"]),"support_ray_attempts":support_attempts,
                 "support_ray":p,"dry_air_events":AIR.findall(log()[mark:]),"hurt":hurt},damaged
