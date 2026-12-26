"""Real GUI only. Disposable seed 42: mine -> dive -> death -> quit dead -> reload -> explicitly respawn.
No file writes except captures by the shared driver. Reads real saves only after accepted in-game saves.
"""
import importlib.util
import math
import time
from collections import Counter
from pathlib import Path
from PIL import Image

SEED = 42


def sibling(name):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(name + ".py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def owned(doc):
    return Counter((s["item"], s.get("wear", 0))
                   for k in ("slots", "storage", "equipped") for s in doc.get(k, []) if s
                   for _ in range(s["count"]))


def contents(sites):
    return Counter((s["item"], s.get("wear", 0))
                   for loc in sites for s in loc["stacks"] for _ in range(s["count"]))


def button_rows(path):
    # Actual pixels inside both button plates, outside any text. A logged event alone is
    # not a screenshot of a presented frame (particularly on Windows software GL).
    with Image.open(path) as img:
        rgb = img.convert("RGB")
        w, h = rgb.size
        left = w / 2 - min(w * .46, 148)
        return all(
            min(max(abs(a - b) for a, b in zip(rgb.getpixel((round(left + dx), round(h / 2 + dy))), c))
                for c in ((67, 53, 81), (103, 86, 125))) <= 10
            for dx in (8, 13, 21) for dy in (8, 60)
        )


def run(gui, win, log, out, win32, nav):
    out = Path(out)
    air = sibling("atomic-loop-air")
    hud = sibling("atomic-hud-pixels")
    initial = nav.wait(nav.pose, "no native camera at seed 42 spawn")
    feet, init_yaw, init_pitch = initial[:3], initial[3], initial[4]
    return_tag = "Atomic client menu: returned"
    pending_tag = "Atomic death screen: pending"
    death_tag = "Atomic death recorded:"
    spawn_tag = "Atomic respawn: saved feet="

    def capture_panel(label):
        def presented():
            nav.frame(label)
            return button_rows(out / (label + ".png"))
        nav.wait(presented, "unpresented native death panel: " + label, 15)

    def capture_alive(label):
        def presented():
            nav.frame(label)
            path = out / (label + ".png")
            if button_rows(path):
                return False
            try:
                return hud.read_meters(path) == {"heart_normal": 20, "food": 20}
            except AssertionError:
                return False
        nav.wait(presented, "actual full healthy HUD not presented after explicit respawn", 18)

    def attack(down):
        if win32:
            import win32api as api, win32con as k
            api.mouse_event(k.MOUSEEVENTF_LEFTDOWN if down else k.MOUSEEVENTF_LEFTUP, 0, 0, 0, 0)
        else:
            gui.xdo("mousedown" if down else "mouseup", 1)

    # Source is adjacent to but not under the spawn, on the side opposite the water route.
    # Actual ray selection is required; the script never edits the hole or inserts the drop.
    # The previous diagonal target (-2,15,6) depended on the exact corner
    # tie-break, causing Win32's physical mouse step to hit (-3,15,6).
    # This exposed adjacent block has a genuine visible face: the headless
    # exact seeded ray sweep verified the first offset within ±.09 rad.
    target = (-3, 15, 6)
    eye = (feet[0], feet[1] + 1.62, feet[2])
    tried = []
    for offset in ((.16,.16,.16), (.25,.24,.16), (.30,.30,.22), (.50,.50,.50)):
        delta = tuple(c + q - e for c, q, e in zip(target, offset, eye))
        yaw, pitch = math.atan2(delta[0], -delta[2]), math.atan2(delta[1], math.hypot(delta[0], delta[2]))
        try:
            nav.aim(yaw % math.tau, pitch, target)
        except RuntimeError as exc:
            tried.append((offset, str(exc)))
            continue
        if tuple(nav.pose()[5:]) == target:
            break
        tried.append((offset, nav.pose()))
    else:
        raise AssertionError(("no physical ray acquired the verified exposed dirt face", target, tried))
    n = len(log())
    attack(True)
    try:
        nav.wait(lambda: f" at {list(target)}" in log()[n:] and "Atomic GUI ordinary broken:" in log()[n:],
                 "natural dirt source did not break", 45)
    finally:
        attack(False)
    nav.wait(lambda: "Atomic GUI ordinary pickup:" in log()[n:], "natural dirt not picked up", 25)
    nav.aim(init_yaw, init_pitch)
    nav.save_and_reopen()
    before = nav.read_save()
    assert before["world"]["terrain"]["seed"] == SEED and list(target) in before["world"]["terrain"]["removed"]
    assert owned(before) == Counter({("minecraft:dirt", 0): 1}), owned(before)
    assert before.get("experience_total", 0) == 0 and not before["life"]["dead"] and not before["life"].get("sites")
    n_death, n_pending, n_spawn = (log().count(tag) for tag in (death_tag, pending_tag, spawn_tag))
    air.enter_water(nav, log)
    nav.wait(lambda: log().count(death_tag) == n_death + 1 and log().count(pending_tag) == n_pending + 1,
             "immersed player did not naturally reach the death screen", 200)
    dead = nav.read_save()
    d = dead["life"]
    assert dead["vitals"]["health"] == 0 and d["dead"] is True
    assert not owned(dead) and contents(d["sites"]) == owned(before)
    assert dead.get("experience_total", 0) == 0 and sum(s["xp"] for s in d["sites"]) == 0
    assert dead["world"]["terrain"]["removed"] == before["world"]["terrain"]["removed"]
    death_feet = dead["world"]["terrain"]["pose"]["feet"]
    assert tuple(d["sites"][0]["cell"]) == tuple(map(math.floor, death_feet))
    assert math.dist(feet, death_feet) > 10, (feet, death_feet)
    capture_panel("death-submerged-presented")
    # Normal inventory and movement keys cannot collect drops, leave or respawn.
    for key in ("w", "e", "2"):
        nav.press(key)
    capture_panel("death-input-blocked")
    assert nav.read_save() == dead and log().count(spawn_tag) == n_spawn
    n_return = log().count(return_tag)
    time.sleep(1.1)
    nav.menu.wait("death", predicate=lambda m:bool(m.control("death.save_quit")))
    nav.menu.picture("death","death-ordinary-menu",required=("death.respawn","death.save_quit"))
    at=nav.menu_click("death","death.save_quit")
    nav.menu.wait("title",after=at)
    nav.wait(lambda: log().count(return_tag) > n_return, "dead Save and return did not reach title", 35)
    assert nav.read_save() == dead
    nav.reopen()
    nav.wait(lambda: log().count(pending_tag) == n_pending + 2, "dead slot silently reopened alive", 45)
    capture_panel("death-reopened-still-dead")
    assert nav.read_save() == dead and log().count(death_tag) == n_death + 1
    time.sleep(1.1)
    nav.menu.wait("death", predicate=lambda m:bool(m.control("death.respawn")))
    nav.menu_click("death","death.respawn")
    nav.wait(lambda: log().count(spawn_tag) == n_spawn + 1, "explicit respawn not durably accepted", 45)
    respawn = nav.read_save()
    assert dead["air"] == 0 and before["air"] == respawn["air"] == 300, "breath lost or not reset"
    pose = respawn["world"]["terrain"]["pose"]["feet"]
    assert math.dist(pose, feet) < .02 and respawn["world"]["terrain"]["seed"] == SEED, (pose, feet)
    assert respawn["vitals"]["health"] == 20 and respawn["vitals"]["food"] == 20 and respawn["vitals"]["saturation"] == 5
    assert respawn.get("experience_total", 0) == 0 and not owned(respawn) and not respawn["life"]["dead"]
    assert respawn["life"]["sites"] == d["sites"] and respawn["world"]["terrain"]["removed"] == dead["world"]["terrain"]["removed"]
    capture_alive("death-explicit-respawn")
    nav.save_and_reopen()
    alive = nav.read_save()
    assert not alive["life"]["dead"] and alive["vitals"]["health"] == 20 and not owned(alive)
    assert math.dist(alive["world"]["terrain"]["pose"]["feet"], pose) < .1
    assert [(s["cell"], s["stacks"], s["xp"]) for s in alive["life"]["sites"]] == [
        (s["cell"], s["stacks"], s["xp"]) for s in d["sites"]]
    assert contents(alive["life"]["sites"]) == owned(before) and alive.get("experience_total", 0) == 0
    assert (log().count(death_tag), log().count(pending_tag), log().count(spawn_tag)) == (n_death+1, n_pending+2, n_spawn+1)
    capture_alive("death-reopened-alive")
    return {"source": "native physical mining, underwater exposure, save/reopen twice, no state injection",
            "seed": SEED, "mined": target, "death_feet": death_feet, "respawn_feet": pose,
            "dropped_items": sum(owned(before).values()), "dropped_xp": 0,
            "nonzero_xp_and_worn_gear": "separate transaction tests, not proven by this GUI route"}
