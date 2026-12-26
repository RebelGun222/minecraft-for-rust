"""Both OSes: local validated profile PNG → ordinary seed2 Play/F5/mine/hold/reopen.

No generated screenshots, online skins, JARs, pose injection, or user profile
access. The shared native driver supplies the throwaway profile and raw frames.
Use Windows CI Mesa fallback or Linux Xvfb as usual:
    python -B tools/motion-probe264/raised_skin_native.py EXE OUT
"""
from pathlib import Path
from PIL import Image
import importlib.util
import json
import sys
import tempfile
import hashlib

from raised_skin_fixture import PARTS, BASE, HEAD_BASE, image

ROOT=Path(__file__).resolve().parents[2]
DRIVER=ROOT/".github/atomic-seeded-window.py"
# This tool imports the regular game driver from outside its directory.
# Preserve that driver's explicit, repo-local module resolution for its real
# mouse/raycast helpers, exactly as if launched directly from .github/.
sys.path.insert(0, str(DRIVER.parent))
FIXTURE=Path(__file__).with_name("diagnostic-raised-skin.png")
CASES=("witness-2-view-Follow","witness-2-view-Front","witness-2-view-Eyes","witness-2-empty-again")


def match(pixel,colour):
    # Exact authored albedo times the existing Atomic illumination interval
    # [0.61,1] / [0.64,1] / [0.69,1]; ±5 accounts for integer texels on both GL drivers.
    return all(minimum*c-5<=p<=c+5 for p,c,minimum in zip(pixel,colour,(.61,.64,.69)))


def measure(p,case):
    with Image.open(p) as im:
        shot=im.convert("RGB")
    assert shot.size==(1000,680),("native window unexpected size",shot.size)
    # Camera centers the biped at screen center; first person hand is bottom-right.
    rect=(415,220,585,610) if "Follow" in case or "Front" in case else (730,465,990,670)
    roi=shot.crop(rect)
    counts={name:0 for name,*_ in PARTS}
    counts["base-windows"]=0
    counts["discarded-alpha127"]=0
    counts["head-base"]=0
    for pixel in roi.getdata():
        for name,_,_,colour in PARTS:
            if match(pixel,colour):counts[name]+=1
        if match(pixel,BASE[:3]):counts["base-windows"]+=1
        if match(pixel,HEAD_BASE[:3]):counts["head-base"]+=1
        if match(pixel,(13,243,23)):counts["discarded-alpha127"]+=1
    if "Follow" in case or "Front" in case:
        # Distinct base head and hat albedos isolate the longest real
        # horizontal head silhouette run from the torso and scenery.
        def span(colour):
            best=0
            for y in range(185,410):
                run=0
                for x in range(400,600):
                    run=run+1 if match(shot.getpixel((x,y)),colour) else 0
                    best=max(best,run)
            return best
        counts["hat-span"]=span(PARTS[0][3])
        counts["base-head-span"]=span(HEAD_BASE[:3])
    return counts


def verify(out):
    receipt={}
    for kind in ("base","raised"):
        ref=json.loads((out/kind/"profile-linked.json").read_text())
        route=json.loads((out/kind/"survival-2-route.json").read_text())
        assert ref["source"]=="original diagnostic skin PNG" and route["physical_oak_to_planks"]
        rows=route["avatar_observations"]
        for view in ("Follow","Front","Eyes"):
            assert any(f"Donor {view} " in row and row.endswith("skin=profile") for row in rows),(kind,view,rows)
        receipt[kind]={case:measure(out/kind/(case+".png"),case) for case in CASES}
    (out/"raised-skin-pixels.json").write_text(json.dumps(receipt,indent=2))
    print(receipt,flush=True)
    for name,_,_,_ in PARTS:
        raised=max(receipt["raised"][v][name] for v in CASES[:2])
        baseline=max(receipt["base"][v][name] for v in CASES[:2])
        assert raised>=40 and raised-baseline>=28,("actual raised part not visible",name,raised,baseline)
    bare_span=max(receipt["base"][case]["base-head-span"] for case in CASES[:2])
    hat_span=max(receipt["raised"][case]["hat-span"] for case in CASES[:2])
    assert bare_span>=25 and hat_span>=bare_span+2 and hat_span<=1.45*bare_span,(
        "native hat silhouette did not extend beyond base head",bare_span,hat_span)
    for case in CASES[2:]:
        raised=receipt["raised"][case]
        baseline=receipt["base"][case]
        assert raised["right-sleeve"]>=60 and raised["right-sleeve"]-baseline["right-sleeve"]>=45,("same right sleeve absent in ordinary first person",case,raised,baseline)
        assert raised["base-windows"]>=35,("sleeve erased its base hand or transparent windows",case)
    for case in CASES[:2]:
        raised=receipt["raised"][case]
        baseline=receipt["base"][case]
        assert raised["base-windows"]>=50,("transparent jacket/hat windows did not show base",case)
        assert raised["discarded-alpha127"]<=baseline["discarded-alpha127"]+18,("sub-threshold texels rendered",case)
    return receipt


def main():
    exe=Path(sys.argv[1]).resolve(strict=True)
    out=Path(sys.argv[2]).resolve()
    out.mkdir(parents=True,exist_ok=True)
    # Source fixture and generator independently agree on every RGBA byte.
    with Image.open(FIXTURE) as f:
        assert f.convert("RGBA").tobytes()==image(True).tobytes()
    spec=importlib.util.spec_from_file_location("raised_skin_seeded",DRIVER)
    driver=importlib.util.module_from_spec(spec);spec.loader.exec_module(driver)
    for name in ("base","raised"):(out/name).mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as temporary:
        bare=Path(temporary)/"base.png"
        image(False).save(bare,compress_level=9)
        driver.run(exe,out/"base",2,"survival",custom=bare)
        driver.run(exe,out/"raised",2,"survival",custom=FIXTURE)
    receipt=verify(out)
    (out/"raised-skin-outcome.json").write_text(json.dumps({
        "passed":True,"fixture_sha256":hashlib.sha256(FIXTURE.read_bytes()).hexdigest(),
        "source":"ordinary native GUI raw client-window captures",
        "parts":list(PARTS[i][0] for i in range(6)),"rendered_pixel_measurements":receipt
    },indent=2))


if __name__=="__main__":
    main()
