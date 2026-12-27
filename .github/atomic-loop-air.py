"""Real input / source-pixel witness for seeded Survival air (Linux X11 and Win32).

This module does not write or inject game state. The common native navigation
driver owns all keyboard, aim, captures and normal Save/Quit/Reopen actions.
The known seed-42 natural lake route was first witnessed by the ordinary Rust
movement test, not a synthetic pool or teleport.
"""
from pathlib import Path
import importlib.util
import json
import math
import re
import time

from PIL import Image
import atomic_sight264

SEED = 42
LAKE_YAW = 5.105088
SPAWN = (-2.5, 14.0, 5.5)
LAKE = (-30.339, -2.0, -3.221)
SHORE = (-26.815, 0.1, -1.499)
# Production seed42 survey: x -28..-25, z 0..3 form dry supported
# cells above sea level. The first shore point can be a jump over a
# shallow (-1 y) water bed, so target the interior of this natural patch.
DRY_SHORE = (-26.5, 1.5)
AIR = re.compile(r"Atomic survival air: supply=(-?\d+) submerged=(true|false) health=([0-9.]+)")
VITALS = re.compile(r"Atomic survival vitals: health=([0-9.]+)")
ASSETS = Path(__file__).resolve().parent.parent / "atomic-client/assets/hud/hybrid"


def air_events(log):
    return [
        {"air": int(a), "wet": w == "true", "hp": float(h)}
        for a, w, h in AIR.findall(log())
    ]


def _latest(log):
    rows = air_events(log)
    return rows[-1] if rows else None


def _jump(nav, seconds=.10):
    nav.key("space", True)
    try:
        time.sleep(seconds)
    finally:
        nav.key("space", False)


def _release(nav):
    for name in ("w", "s", "a", "d", "space"):
        nav.key(name, False)


def _lake_settle_patch(feet):
    # Seed42 generated tiles: the complete x=-33..-31,z=-5..-3 patch has
    # a solid floor with feet at y=-2 and two WATER cells over it. Stay
    # at least one player half-width (0.3) inside its cell bounds.
    # In particular the native Windows route passed (-30.4753,0.1,-4.2467)
    # above this safe floor while jumping and overshot the intended lake
    # by continuing to hold W until its first actual wet event.
    x,_,z=feet[:3]
    return -32.65<=x<=-30.35 and -4.65<=z<=-2.35


def enter_water(nav, log):
    """Reusable fresh seed42 spawn → actual lake floor; never edits world/camera pose."""
    start = tuple(nav.pose())
    assert math.dist(start[:3], SPAWN) < .85, ("not a fresh seed42 spawn", start)
    before = len(air_events(log))
    nav.aim(LAKE_YAW, 0.0)
    deadline = time.monotonic() + 40
    history = []
    try:
        # Jump cadence mirrors the natural CPU witness; poll the actual wet
        # event, not a hard-coded duration. Software render speed can vary.
        nav.key("w", True)
        next_jump = 0.
        next_check = time.monotonic() + 2.4
        checkpoint = tuple(nav.pose())[:3]
        retries = 0
        while time.monotonic() < deadline:
            rows = air_events(log)[before:]
            if rows and rows[-1]["wet"] and rows[-1]["air"] < 300:
                break
            if rows and rows[-1]["hp"] <= 0:
                raise AssertionError(("died before natural lake entry", rows[-1], nav.pose()))
            # Real observed feet can be above the lake during a jump. Stop
            # in the verified deep patch and let ordinary gravity settle
            # rather than jumping repeatedly past it. Acceptance below
            # still requires actual head submersion, decaying breath and
            # the original 3D distance tolerance.
            pose = tuple(nav.pose())
            if _lake_settle_patch(pose):
                history.append(pose[:3])
                break
            now = time.monotonic()
            if now >= next_jump:
                _jump(nav)
                next_jump = now + .60
            if now >= next_check:
                pose = tuple(nav.pose())
                history.append(pose[:3])
                if math.dist(pose[:3], checkpoint) < .35:
                    # Bounded collision recovery through ordinary controls only:
                    # try one jump in place, then a short sideways bypass.
                    retries += 1
                    if retries > 3:
                        raise AssertionError(("natural shore route stalled", history))
                    nav.key("w", False)
                    _jump(nav, .16)
                    if retries >= 2:
                        side = "a" if retries == 2 else "d"
                        nav.key(side, True)
                        try:
                            time.sleep(.32)
                        finally:
                            nav.key(side, False)
                    # Aim using observed real feet, not a pose override.
                    x, _, z = nav.pose()[:3]
                    nav.aim(math.atan2(LAKE[0] - x, -(LAKE[2] - z)) % math.tau, 0.)
                    nav.key("w", True)
                    next_jump = 0.
                else:
                    retries = 0
                checkpoint = pose[:3]
                next_check = now + 2.4
            time.sleep(.045)
        else:
            raise AssertionError(("no native head submersion", history, nav.pose(), _latest(log)))
    finally:
        _release(nav)
    # The observed eye entered water, then the ordinary player settles
    # against the unedited bed. Do not count a momentary head dip as entry.
    entered = nav.wait(
        lambda: (e if (e := _latest(log)) and e["wet"] and e["air"] <= 275 and e["hp"] > 0 else None),
        "natural submerged air did not decay after stopping", seconds=8,
    )
    p = tuple(nav.pose())
    assert math.dist(p[:3], LAKE) < 5.0, ("submerged outside the known natural lake", p, entered)
    return {"spawn": start[:3], "feet": p[:3], "yaw": p[3], "air_event": entered,
            "movement_witnesses": history}


def _settled(nav, log):
    """Require four fresh native sight observations after all keys release.

    The production sight emits around 0.24 simulated seconds apart. Four
    unchanged positions across ~0.72 s cannot be the apex of an ordinary
    jump; the player has actual support rather than an airborne snapshot.
    """
    cut = len(log())
    def stable():
        rows = [p[:3] for p in atomic_sight264.observations(log()[cut:])]
        if len(rows)<4:
            return None
        four=rows[-4:]
        if max(math.dist(p,four[-1]) for p in four)>.035:
            return None
        return four
    return nav.wait(stable,"player never settled on stable actual support",seconds=7)


def _dry_patch(feet):
    x,y,z=feet[:3]
    # Whole-body-safe interior of real dry seed42 cells. Production CPU
    # regression verifies this region and the observed Windows shallow bed.
    return -28.65<=x<=-24.35 and .35<=z<=3.60 and y>=-.045 and abs(y-round(y))<.045


def _walk_dry_patch(nav,log):
    for attempt in range(4):
        settled=_settled(nav,log)
        pos=settled[-1]
        if _dry_patch(settled[-1]):
            return settled
        # Aim directly toward the verified natural dry patch. If the old
        # reverse route stopped in a shallow bed, this is a second normal
        # walk/jump leg, not a relaxation of the dry-land requirement.
        x,_,z=pos[:3]
        yaw=math.atan2(DRY_SHORE[0]-x,-(DRY_SHORE[1]-z))%math.tau
        nav.aim(yaw,0.)
        deadline=time.monotonic()+5
        next_jump=0.
        try:
            nav.key("w",True)
            while time.monotonic()<deadline:
                q=tuple(nav.pose())[:3]
                if -28.50<=q[0]<=-24.50 and .45<=q[2]<=3.30 and q[1]>=-.05:
                    break
                now=time.monotonic()
                if now>=next_jump:
                    _jump(nav);next_jump=now+.44
                time.sleep(.045)
        finally:
            _release(nav)
        # Observe the landing afresh, not the transient y of the jump.
        settled=_settled(nav,log)
        if _dry_patch(settled[-1]):
            return settled
    raise AssertionError(("ordinary movement could not land on real dry supported patch",nav.pose(),_latest(log)))


def leave_water(nav, log):
    """Reusable actual lake floor → natural dry shore, with bounded keyboard retries."""
    start = tuple(nav.pose())
    assert (_latest(log) or {}).get("hp", 0) > 0, ("cannot leave after death", _latest(log))
    # Reverse the verified approach. Re-aim when the observed feet have
    # drifted, so software/native frame timing differences do not send us
    # along a different contour into deeper water.
    nav.aim(LAKE_YAW, 0.0)
    deadline = time.monotonic() + 22
    history = []
    before = len(air_events(log))
    try:
        nav.key("s", True)
        next_jump = 0.
        next_check = time.monotonic() + 1.8
        checkpoint = tuple(nav.pose())[:3]
        retries = 0
        while time.monotonic() < deadline:
            e = _latest(log)
            if e and e["hp"] <= 0:
                raise AssertionError(("death on attempted retreat", e, nav.pose()))
            p = tuple(nav.pose())
            # This first leg only reaches the breathing shallows. Do not
            # mistake the crest of a jump for dry ground: verify a second
            # ordinary leg to the supported patch after releasing keys.
            if len(air_events(log)) > before and e and not e["wet"] and p[0] >= -27.4:
                break
            now = time.monotonic()
            if now >= next_jump:
                _jump(nav)
                next_jump = now + .40
            if now >= next_check:
                history.append(p[:3])
                if math.dist(p[:3], checkpoint) < .28:
                    retries += 1
                    if retries > 3:
                        raise AssertionError(("retreat stalled", p, history, e))
                    nav.key("s", False)
                    _jump(nav, .14)
                    # Face directly away from the natural shore target:
                    # S then walks toward it, still with native keyboard.
                    yaw = (math.atan2(SHORE[0] - p[0], -(SHORE[2] - p[2])) + math.pi) % math.tau
                    nav.aim(yaw, 0.)
                    nav.key("s", True)
                    next_jump = 0.
                else:
                    retries = 0
                checkpoint = p[:3]
                next_check = now + 1.8
            time.sleep(.05)
        else:
            raise AssertionError(("never reached breathing shallows", nav.pose(), _latest(log), history))
    finally:
        _release(nav)
    shallows=_settled(nav,log)[-1]
    supported=_walk_dry_patch(nav,log)
    replenished = nav.wait(
        lambda: (e if (e := _latest(log)) and not e["wet"] and e["air"] == 300 and e["hp"] > 0 else None),
        "breath did not fully recover in actual air", seconds=12,
    )
    final_support=_settled(nav,log)
    feet=final_support[-1]
    assert _dry_patch(feet) and math.dist(feet,supported[-1])<.06, ("left dry supported patch",feet,supported)
    return {"from": start[:3], "shallows": shallows,"feet": feet, "air_event": replenished,
            "dry_support_samples": final_support,"movement_witnesses": history}


def _air_template():
    index = json.loads((ASSETS / "index.json").read_text())["tiles"]
    with Image.open(ASSETS / "atlas.png") as source:
        atlas = source.convert("RGBA")
    sprites = []
    for name in ("empty", "half", "full"):
        x, y, w, h = index["air_" + name]["rect"]
        assert (w, h) == (24, 24)
        sprites.append(atlas.crop((x, y, x + w, y + h)))
    groups = [[], []]
    ring = []
    # Physical GUI scale 2: 24px source → 18px destination. As in the
    # original heart/food witness, avoid texel boundaries and neighbor overlap.
    # B3 air uses alpha=245 on the right-hand fill. Compare compositing bounds
    # against any possible real background rather than treating it as opaque.
    for j in range(1, 17):
        for i in range(2, 16):
            sx, rx = divmod((2 * i + 1) * 2, 3)
            sy, ry = divmod((2 * j + 1) * 2, 3)
            source = [
                {tile.getpixel((sx - dx, sy - dy))
                 for dx in range(1 + (rx == 0)) for dy in range(1 + (ry == 0))}
                for tile in sprites
            ]
            if any(len(v) != 1 for v in source):
                continue
            a, b, c = [next(iter(v)) for v in source]
            if a[3] >= 205:
                ring.append((i, j, a))
            if a[3] < 180 and c[3] >= 245:
                if b == c:
                    groups[0].append((i, j, c))
                elif b[3] < 180:
                    groups[1].append((i, j, c))
    assert min(map(len, groups)) >= 14 and len(ring) >= 14, "B3 air source changed"
    return groups, ring


_AIR_TEMPLATE = None


def _match_composite(actual, rgba, tolerance=3):
    # Straight source-alpha blend yields a closed interval, independent of
    # the unmodified terrain underneath: src*alpha .. src*alpha+(255-alpha).
    a = rgba[3]
    return all((c * a / 255 - tolerance) <= p <=
               (c * a / 255 + 255 - a + tolerance)
               for p, c in zip(actual, rgba[:3]))


def inspect_air(picpath, expected=None, absent=False):
    """Strict source-pixel witness for the original B3 air sprites.

    Counts half-bubble points in the presented 1000x680 client; the two fill
    groups use actual source pixels and a shared ±1 native raster offset.
    Empty rings have their own independent alpha-composite template.
    """
    global _AIR_TEMPLATE
    if _AIR_TEMPLATE is None:
        _AIR_TEMPLATE = _air_template()
    groups, ring = _AIR_TEMPLATE
    with Image.open(picpath) as source:
        shot = source.convert("RGB")
    assert shot.size == (1000, 680), ("unsupported client size", shot.size)
    values = []
    rings = []
    maxima = []
    offsets = [(dx, dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1)]
    # From real Hud.air_meter layout: right=682, y=584. Ten pips are right
    # aligned, 18px wide at a 16px stride. 2px overlap remains excluded.
    for n in range(10):
        x = 664 - 16 * n
        y = 584
        def score(samples, dx, dy):
            return sum(_match_composite(shot.getpixel((x+i+dx, y+j+dy)), color)
                       for i, j, color in samples) / len(samples)
        candidates = []
        for dx, dy in offsets:
            a, b = [score(g, dx, dy) for g in groups]
            q = score(ring, dx, dy)
            candidates.append((a, b, q))
        maxima.append(tuple(round(max(c[i] for c in candidates), 3) for i in (0, 1)))
        rings.append(round(max(c[2] for c in candidates), 3))
        if absent:
            continue
        # prefer the shared offset supporting the strongest genuine fill;
        # an empty pip must fail BOTH foreground signatures.
        a,b,_=max(candidates,key=lambda c:c[0]+c[1])
        if a >= .86 and b >= .86:
            values.append(2)
        elif a >= .86 and b <= .30:
            values.append(1)
        elif a <= .30 and b <= .30:
            values.append(0)
        else:
            raise AssertionError(("ambiguous B3 air sprite", str(picpath), n, a, b, rings[-1]))
    if absent:
        # No coherent bright source glyph AND no repeated empty-ring template
        # irrespective of the different real terrain behind the air row.
        assert not any(a >= .86 or b >= .86 for a,b in maxima), ("air fill visible on dry land", maxima)
        assert sum(q >= .88 for q in rings) <= 2, ("empty-air row still visible on dry land", rings)
        return {"absent": True, "source_fill_score": maxima, "empty_ring_score": rings}
    assert values == sorted(values, reverse=True), ("air bubbles out of order", values)
    total = sum(values)
    if expected is not None:
        assert total in expected, ("rendered B3 air differs from observed actual supply", total, expected)
    if total == 0:
        assert sum(q >= .88 for q in rings) >= 8, ("empty row not physically visible", rings)
    return {"half_bubble_points": total, "pips": values, "source_fill_score": maxima,
            "empty_ring_score": rings}


def _units(air):
    return (max(0, min(300, air)) + 14) // 15


def _picture(nav, log, label, want):
    """Capture only real presented pixels and compare to adjacent tick telemetry."""
    attempt = 0
    def ready():
        nonlocal attempt
        now = _latest(log)
        if not now or not want(now):
            return None
        before = air_events(log)
        attempt += 1
        pic = nav.frame(f"{label}-{attempt}")
        after = air_events(log)
        # Limit acceptable values to events just around the actual snapshot,
        # allowing a tiny renderer/present lag; not the entire session.
        around = before[-5:] + after[len(before):]
        expected = {_units(e["air"]) for e in around if e["wet"]}
        try:
            result = inspect_air(pic, expected=expected)
        except AssertionError:
            return None
        if not 0 < result["half_bubble_points"] < 20:
            return None
        return {"frame": str(pic.name), "meter": result, "adjacent_air_events": around[-8:]}
    return nav.wait(ready, "no physical B3 partially depleted bubbles matched current air", seconds=12)


def _drowning(log, after):
    """Identify reset at -20 and correlate HP against most recent actual vitals."""
    last_air = None
    last_health = None
    seen = 0
    for line in log().splitlines():
        a = AIR.search(line)
        if a:
            cur = {"air": int(a[1]), "wet": a[2] == "true", "hp": float(a[3])}
            if last_air and last_air["wet"] and last_air["air"] <= -18 and cur["wet"] and -1 <= cur["air"] <= 0:
                if after <= seen:
                    prior_hp = last_health if last_health is not None else last_air["hp"]
                    if abs(prior_hp - cur["hp"] - 2.0) < .001 and cur["hp"] > 0:
                        return {"before": last_air, "after": cur,
                                "health_immediately_before": prior_hp,
                                "air_event_index": seen}
            last_air = cur
            last_health = cur["hp"]
            seen += 1
        h = VITALS.search(line)
        if h:
            last_health = float(h[1])
    return None


def damaged_picture_receipt(path, before, after, hurt, hud):
    """Pair a PNG with the actual acquisition interval, not analysis time.

    Before/after are taken immediately around the native screenshot call.
    Decoding source sprites can take another drowning tick on CI. Only the
    preceding eight air observations and observation(s) during acquisition
    may explain its pixels, and none earlier than the confirmed damage reset.
    """
    assert len(after) >= len(before), "air receipt history went backwards"
    boundary = hurt["air_event_index"]
    assert boundary < len(before) and before[boundary] == hurt["after"], (
        "confirmed damage receipt absent before native acquisition", boundary)
    around = after[max(boundary, len(before)-8):]
    pre_hp = math.ceil(hurt["health_immediately_before"])
    hp = {math.ceil(e["hp"]) for e in around
          if e["wet"] and _units(e["air"]) == 0 and 0 < e["hp"]
          and math.ceil(e["hp"]) < pre_hp}
    bubbles = inspect_air(path, expected={0})
    meters = hud.read_meters(path)
    if not 0 < meters["heart_normal"] < 20 or meters["heart_normal"] not in hp:
        return None
    return {"frame": path.name, "air": bubbles, "meters": meters,
            "adjacent_post_damage_air_events": around,
            "confirmed_damage_event_index": boundary}


def run(gui, win, log, out, win32, nav):
    # No OS-specific gameplay path: common nav is the one implementation of
    # keyboard down/up and window captures on Windows and Linux.
    start = tuple(nav.pose())
    assert math.dist(start[:3], SPAWN) < .85
    dry_pic = nav.frame("witness-air-42-dry-spawn")
    initial = inspect_air(dry_pic, absent=True)
    entry = enter_water(nav, log)
    # Partial meter must be an actual rendered B3 shape at the current
    # countdown, not merely the presence of telemetry.
    wet = _picture(nav, log, "witness-air-42-partial",
                   lambda e: e["wet"] and 100 <= e["air"] <= 280 and e["hp"] > 0)

    # Exercise ordinary Save & Quit then reopen the named world while the
    # head is submerged; saved numeric state is read-only evidence.
    before = _latest(log)
    frames_before = log().count("Atomic seeded first frame: 42 ")
    uploads_before = log().count("Atomic native tiles uploaded:")
    saved = nav.save_and_reopen()
    assert saved["version"] == 17 and saved["world"]["terrain"]["seed"] == SEED
    saved_air = saved["air"]
    assert type(saved_air) is int and 20 <= saved_air < 300, ("air absent/invalid/too depleted in real save", saved_air)
    assert saved_air <= before["air"], ("underwater save replenished breath", before, saved_air)
    nav.wait(lambda: log().count("Atomic seeded first frame: 42 ") > frames_before,
             "missing fresh named world reopen", seconds=25)
    def resumed():
        text=log()
        if text.count("Atomic native tiles uploaded:")<=uploads_before:
            return None
        # Upload receipt is emitted before the first playable tick; the
        # first-frame-presented marker itself follows that tick.
        tail = text.rsplit("Atomic native tiles uploaded:", 1)[-1]
        got = AIR.search(tail)
        return {"air": int(got[1]), "wet": got[2] == "true", "hp": float(got[3])} if got else None
    after = nav.wait(resumed, "no fresh resumed breath telemetry", seconds=15)
    assert after["wet"] and (after["air"] in (saved_air-1, saved_air-2)), ("saved air did not resume", saved_air, after)
    assert math.dist(tuple(nav.pose())[:3], saved["world"]["terrain"]["pose"]["feet"]) < .65

    # Require an actual environmental damage reset. The air log is emitted
    # before the later food/healing tick, so correlate the prior latest HP.
    count_before = len(air_events(log))
    hurt = nav.wait(lambda: _drowning(log,count_before), "no real -20 air reset and 2 HP drowning pulse", seconds=28)
    # The B3 air meter should now be physically empty and original hearts
    # show health matching the real drowning event; allow the later food
    # tick to regenerate as in normal gameplay, not false frozen HP.
    src = Path(__file__).with_name("atomic-hud-pixels.py")
    spec = importlib.util.spec_from_file_location("air_hud_witness", src)
    hud = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(hud)
    attempt = 0
    def damaged_picture():
        nonlocal attempt
        attempt += 1
        before = air_events(log)
        p = nav.frame(f"witness-air-42-drowning-{attempt}")
        # Snapshot immediately after native capture, BEFORE CPU pixel analysis.
        after = air_events(log)
        try:
            return damaged_picture_receipt(p, before, after, hurt, hud)
        except AssertionError:
            return None
    # Do not wait for repeated damage until death: one presented empty
    # bubble/damaged-heart frame is sufficient, then retreat immediately.
    damage_frame = nav.wait(damaged_picture, "no physical empty B3 air and real damaged hearts", seconds=3.5)
    exit_receipt = leave_water(nav, log)
    recovered_pic = nav.frame("witness-air-42-recovered-shore")
    recovered = inspect_air(recovered_pic, absent=True)
    final = nav.save_and_reopen()
    assert final["version"] == 17 and final["world"]["terrain"]["seed"] == SEED
    assert final["air"] == 300 and 0 < final["vitals"]["health"] <= 20
    assert math.dist(final["world"]["terrain"]["pose"]["feet"], exit_receipt["feet"]) < .65
    return {"seed": SEED, "route": "fresh spawn → physical lake → save/reopen → drown → physical shore → recovery → save/reopen",
            "dry_spawn": {"frame": dry_pic.name, "meter": initial},
            "entry": entry, "underwater": wet, "saved_air": saved_air, "resumed_air": after,
            "drowning": hurt, "damaged_frame": damage_frame, "exit": exit_receipt,
            "recovered": {"frame": recovered_pic.name, "meter": recovered,
                          "saved_air": final["air"], "saved_health": final["vitals"]["health"]}}
