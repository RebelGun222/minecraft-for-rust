#!/usr/bin/env python3
"""Real Linux preview window on the throwaway Actions Xvfb display.

No save editing or game scripting. xdotool sends XTEST input to the focused
window. ImageMagick reads that window alone. Only PNGs leave the runner.
"""
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
EXE = ROOT / "rebel-launcher/target/release/Atomic"


def check(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def command(*args):
    return subprocess.check_output([str(arg) for arg in args], timeout=12)


def xdo(*args):
    return command("xdotool", *args).decode().strip()


def wait_for(probe, reason, seconds=30):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        result = probe()
        if result:
            return result
        time.sleep(0.035)
    raise RuntimeError(reason)


def find(title):
    def locate():
        try:
            return xdo("search", "--onlyvisible", "--name", title).splitlines()[-1]
        except (subprocess.CalledProcessError, IndexError):
            return None
    win = wait_for(locate, "no window " + title)
    xdo("windowfocus", "--sync", win)
    time.sleep(0.4)
    check(xdo("getwindowfocus") == win, "expected focus on " + title)
    return win


def client_size(win):
    values = dict(line.split("=",1) for line in xdo("getwindowgeometry","--shell",win).splitlines())
    return int(values["WIDTH"]), int(values["HEIGHT"])


def press(key, secs=0.09):
    xdo("keydown", key)
    try:
        time.sleep(secs)
    finally:
        xdo("keyup", key)
    time.sleep(0.18)


def click(win, x, y):
    check(xdo("getwindowfocus") == win, "lost window focus before click")
    xdo("mousemove", "--window", win, x, y)
    time.sleep(0.12)
    xdo("mousedown", 1)
    try:
        time.sleep(0.10)
    finally:
        xdo("mouseup", 1)


def frame(out, win, label):
    target = out / (label + ".png")
    # X11 mapping and GL presentation are distinct. A visible/focused window
    # can still be black at first readback on a loaded software renderer.
    # Retry the actual image, never accept a blank, retain it on failure.
    last = []
    def ready():
        command("import", "-silent", "-window", win, "-depth", 8, "PNG24:" + str(target))
        size = command("identify", "-format", "%w %h %k", target).decode()
        width, height, colors = map(int, size.split())
        last[:] = [size]
        return size if width >= 500 and height >= 300 and colors > 16 else None
    try:
        size = wait_for(ready, "blank captured window " + label, seconds=12)
    except RuntimeError as err:
        raise RuntimeError(f"{err}: last geometry/colors={last}") from err
    print(label, size, "SHA-256", hashlib.sha256(target.read_bytes()).hexdigest(), flush=True)
    return target


def glove_pixels(image):
    # The turquoise inlay of the original glove, within the gameplay viewport.
    data = command("convert", image, "-crop", "425x305+570+280", "+repage", "-depth", 8, "rgb:-")
    count = sum(1 for r, g, b in zip(data[::3], data[1::3], data[2::3])
                if 58 <= r <= 105 and g > 150 and b > 138 and g > r * 2 and 0 < g-b < 32)
    print("Visible glove accent pixels", count, flush=True)
    check(count >= 12, "glove accent absent in first person")


def run(root, out):
    save = root / "data/AtomicIntegration26.4/standalone/worlds/survival.json"
    log = root / "events.log"
    env = dict(os.environ, HOME=str(root), XDG_DATA_HOME=str(root / "data"),
               XDG_CONFIG_HOME=str(root / "config"), XDG_CACHE_HOME=str(root / "cache"),
               ATOMIC_GUI_PROBE="1", LIBGL_ALWAYS_SOFTWARE="1", LP_NUM_THREADS="3")

    def lines():
        return log.read_text(encoding="utf-8", errors="replace")

    def event(marker, occurrences=1):
        wait_for(lambda: lines().count(marker) >= occurrences, "missing " + marker)

    def save_world():
        before = save.stat().st_mtime_ns if save.exists() else None
        count = lines().count("Atomic GUI ordinary ray:")
        press("F5")
        event("Atomic GUI ordinary ray:", count + 1)
        wait_for(lambda: save.exists() and save.stat().st_mtime_ns != before, "F5 did not save a new file")
        raw = save.read_bytes()
        data = json.loads(raw)
        check(data["version"] == 16 and data["world"]["version"] == 13, "wrong version on disk")
        return data, hashlib.sha256(raw).hexdigest()

    with log.open("wb") as trace:
        launcher = subprocess.Popen([EXE], cwd=root, stdout=trace, stderr=trace,
                                    env=env, start_new_session=True)
    try:
        home = find("^Atomic Preview")
        frame(out, home, "01-launcher")
        click(home, 314, 337)
        event("Atomic client menu screen: Title")
        win = find("^Atomic Client")
        frame(out, win, "02-title")
        dims = dict(line.split("=") for line in xdo("getwindowgeometry", "--shell", win).splitlines())
        check((dims["WIDTH"], dims["HEIGHT"]) == ("1000", "680"), "unexpected initial size")
        # Set the real inventory key from the in-game editor, then use it below.
        # Pointer coordinates follow the same 480x340 layout as the existing menu.
        def grid_row(n):
            factor = min((1000-12)/480, (680-12)/340) * .865
            x, y = 36 + (n % 2)*208 + 100, 77 + (n//2)*35 + 15
            click(win, round((1000-480*factor)/2+x*factor), round((680-340*factor)/2+y*factor))
            time.sleep(.20)
        press("o"); event("Atomic client menu screen: Settings")
        grid_row(2); event("Atomic client menu screen: Controls")
        grid_row(0); event("Atomic client controls: opened")
        grid_row(7); press("i"); event("Atomic client controls: edit key.inventory (applied)")
        pref = root / "data/AtomicIntegration26.4/standalone/client-bindings.json"
        check(json.loads(pref.read_bytes())["bindings"] == {"key.inventory": "key.keyboard.i"},
              "interactive rebind not persisted in private game profile")
        frame(out, win, "02b-controls")
        for _ in range(3): press("Escape")
        click(win, 500, 328)
        event("Atomic client menu screen: Solo")
        xdo("mousemove", "--window", win, 500, 340)
        press("2")
        event("Atomic client world: Survival")
        event("Atomic GUI ordinary frame ready: geology v16")
        check(not save.exists(), "initial load wrote a world before F5")
        time.sleep(0.32)
        glove_pixels(frame(out, win, "03-field"))
        initial, digest = save_world()
        check(len(initial["world"]["blocks"]) == 74762 and not any(initial["slots"]), "unexpected starter world")
        event("Atomic GUI ordinary ray: atomic:wood target Some(([0, 2, 4],")
        xdo("mousedown", 1)
        try:
            event("Atomic motion action Mining started=true")
            time.sleep(0.34)
            frame(out, win, "04-mining")
        finally:
            xdo("mouseup", 1)
        time.sleep(0.16)
        check(save_world()[1] == digest, "short press changed the world")
        check("Atomic GUI ordinary broken:" not in lines(), "early break")
        xdo("mousedown", 1)
        try:
            event("Atomic GUI ordinary broken: atomic:wood at [0, 2, 4]")
        finally:
            xdo("mouseup", 1)
        event("Atomic GUI ordinary pickup: 1")
        time.sleep(0.5)
        frame(out, win, "05-equipped")
        actual, final = save_world()
        used = [slot for slot in actual["slots"] if slot]
        check(len(used) == 1 and used[0]["item"] == "atomic:wood" and used[0]["count"] == 1, "wrong pickup")
        check(len(actual["world"]["blocks"]) == 74761 and not actual["drops"], "collateral break")
        check(actual["stochastic_ore_rng"] == initial["stochastic_ore_rng"], "cosmetic motion consumed ore RNG")
        press("w", 0.44)
        event("Atomic motion grounded step")
        before = lines().count("Atomic survival inventory: Hands")
        press("e")
        check(lines().count("Atomic survival inventory: Hands") == before, "old mapping still opened inventory")
        press("i")
        event("Atomic survival inventory: Hands")
        frame(out, win, "06-inventory")
        press("i")
        event("Atomic survival inventory: closed")
        press("Escape")
        event("Atomic client pause screen: Pause")
        press("Return")
        event("Atomic client menu: returned")
        check(hashlib.sha256(save.read_bytes()).hexdigest() == final, "save/quit altered gameplay state")
        event("Atomic client menu screen: Title", 3)
        click(win, 500, 328)
        event("Atomic client menu screen: Solo", 2)
        xdo("mousemove", "--window", win, 500, 340)
        press("2")
        event("Atomic GUI ordinary frame ready: geology v16", 2)
        check(save_world()[1] == final, "reopen changed the earned log or world")
        frame(out, win, "07-reopened")
        print("Play → Solo → Survival → short hold → log → pickup → F5 → walk → inventory → quit → reopen", final)
    finally:
        for line in lines().splitlines():
            if line.startswith(("Atomic motion", "Atomic GUI ordinary", "Atomic client menu", "Atomic survival inventory")):
                print(line[:220])
        try:
            os.killpg(launcher.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        launcher.wait(timeout=8)


if __name__ == "__main__":
    check(os.environ.get("GITHUB_ACTIONS") == "true" and os.environ.get("RUNNER_OS") == "Linux"
          and os.environ.get("DISPLAY", "").startswith(":"), "isolated Linux Actions display required")
    directory = Path(os.environ["RUNNER_TEMP"]).resolve(strict=True)
    output = directory / "atomic-window"
    output.mkdir(mode=0o700)
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        run(Path(tmp), output)
