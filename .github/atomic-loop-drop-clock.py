"""Optional real GUI witness of the ordinary ground-stack clock.
A fresh temporary game profile, native mouse/keyboard, ordinary pause/save/reopen.
No state writes, time acceleration, test-item fixture, or spare command channel.
"""
import math
import re
import time
from pathlib import Path

# The exact source cell/face is pinned to the procedural donor seed. Both are
# validated by live sight telemetry; no assumption about successful aim.
SEED = 2
# Seed 2 spawns at (2.5, 1.0, 3.5); this exposed oak is 4.0311 blocks
# from its feet. Read-only donor-world ray sweep proved all offsets below
# independently with ±.06 rad yaw/pitch disturbances (3×3 each).
TARGET = ((5, 3, 2), ((.2,.5,.8), (.2,.8,.5), (.2,.8,.8),
                         (.5,.8,.5), (.5,.8,.8), (.8,.8,.5)),
          "atomic:wood", "atomic:wood")


def contents(world):
    return {kind: world.get(kind, []) for kind in ("slots", "storage", "equipped")}


def run(gui, win, log, out, win32, nav):
    out = Path(out)
    cell, offsets, item, block = TARGET
    initial = nav.read_save()
    before = contents(initial)
    assert not initial.get("drops") and not any(any(v) for v in before.values())
    assert initial["world"]["terrain"]["removed"] == []

    current = nav.wait(nav.pose, "ordinary seeded eye/feet absent", 25)
    feet = current[:3]
    eye = (feet[0], feet[1] + 1.62, feet[2])
    center = tuple(c + 0.5 for c in cell)
    assert 3.25 < math.dist(feet, center) < 4.5, ("drop pickup exclusion", feet, cell)

    def check_distance():
        measured = nav.pose()
        assert measured is not None
        assert math.dist(measured[:3], feet) < 0.10, ("unwanted movement", measured, feet)
        assert 3.25 < math.dist(measured[:3], center) < 4.5
        return measured

    attempts = []
    for off in offsets:
        delta = [v + o - e for v, o, e in zip(cell, off, eye)]
        # Distances here are measured to the physical target point, not filled fixture blocks.
        assert math.sqrt(sum(v*v for v in delta)) < 4.5
        yaw = math.atan2(delta[0], -delta[2]) % math.tau
        pitch = math.atan2(delta[1], math.hypot(delta[0], delta[2]))
        try:
            nav.aim(yaw, pitch, cell)
        except RuntimeError as exc:
            attempts.append(str(exc))
            continue
        if tuple(check_distance()[5:]) == cell:
            break
    else:
        raise AssertionError(("generated target not visible through actual input", cell, attempts))

    nav.frame("drop-clock-target")
    mark = len(log())
    break_tag = f"Atomic GUI ordinary broken: {block} at {list(cell)}"
    started = time.monotonic()
    nav.mouse("left", True)
    try:
        nav.wait(lambda: break_tag in log()[mark:], "ordinary source did not break", 35)
    finally:
        nav.mouse("left", False)

    # Two seconds of real elapsed time, followed by a real pause and save.
    # The actual receipt must show age > 10, not merely the nominal pickup delay.
    time.sleep(2)
    check_distance()
    nav.frame("drop-clock-uncollected")
    before_reopen = time.monotonic()
    save = nav.save_and_reopen()
    assert save["world"]["terrain"]["seed"] == SEED
    assert save["world"]["terrain"]["removed"] == [list(cell)]
    assert contents(save) == before
    assert len(save["drops"]) == 1, save["drops"]
    drop = save["drops"][0]
    assert drop.get("count", 1) == 1 and drop["cell"] == list(cell) and drop["item"] == item, drop
    age = drop["age"]
    assert type(age) is int and 10 < age < 6000, ("age frozen at pickup delay (or expired)", age)
    assert nav.read_save() == save, "native reopened persistent snapshot altered the saved stack"
    nav.wait(lambda: check_distance(), "reopened settled distance missing", 15)
    nav.frame("drop-clock-reopened-existing")
    assert "Atomic ground drop expired:" not in log()[mark:]

    # Require a specific runtime expiration notification and an independent,
    # read-only disk contract. There is no clock manipulation; allow slow Mesa.
    # Poll gently to avoid affecting game frame time by rereading a growing trace.
    label = "Log" if item == "atomic:wood" else item.removeprefix("minecraft:")
    expiry_tag = f"Atomic ground drop expired: cell={list(cell)} item={label} age=6000"
    bound = time.monotonic() + 1200
    next_check = time.monotonic()
    while True:
        current_log = log()[mark:]
        assert "Atomic GUI ordinary pickup:" not in current_log, "drop was collected"
        assert "Atomic death screen: pending" not in current_log, "player died while waiting"
        assert current_log.count("Atomic GUI ordinary broken:") == 1, "another block was mined"
        if expiry_tag in current_log:
            break
        assert time.monotonic() < bound, ("no natural 6000-tick expiration", age)
        if time.monotonic() >= next_check:
            nav.focus()
            check_distance()
            next_check = time.monotonic() + 15
        time.sleep(.5)

    expired_at = time.monotonic()
    elapsed = expired_at - before_reopen
    assert elapsed >= (6000-age)/20 - 1.0, ("impossibly fast expiration", elapsed, age)
    assert log()[mark:].count(expiry_tag) == 1, "duplicate expiration event"
    check_distance()
    time.sleep(.4)
    nav.frame("drop-clock-natural-expiry")
    final = nav.save_and_reopen()
    assert contents(final) == before and not final.get("drops"), ("stack resurrected, duplicated or picked up", final.get("drops"))
    assert final["world"]["terrain"]["removed"] == [list(cell)]
    assert not final.get("life", {}).get("dead", False)
    assert "Atomic GUI ordinary pickup:" not in log()[mark:]
    assert log()[mark:].count(expiry_tag) == 1
    nav.frame("drop-clock-final-reopened")
    return {"seed": SEED, "source": "ordinary native input and read-only save",
            "target": list(cell), "saved_item": item, "saved_age": age,
            "elapsed_after_first_pause_seconds": elapsed,
            "elapsed_mining_to_expiry_seconds": expired_at-started,
            "center_distance": math.dist(feet, center),
            "expiry_receipt": expiry_tag, "final_inventory_unchanged": True,
            "final_drops": 0, "native_reopens": nav.reopens}
