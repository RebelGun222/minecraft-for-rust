"""Independent physical native candidate witness. Never opens a real user profile.

Run only the opt-in feature build. Ordinary launcher, menu Create, OS keyboard,
Save & Quit and Reopen through the shared production-path driver. No state injection,
test-only inventory, direct camera mutation or fabricated frames.
"""
import hashlib
import importlib.util
import json
import math
import os
from pathlib import Path
import sys
import subprocess
from io import BytesIO
import threading
import time
from types import SimpleNamespace
from PIL import Image,ImageChops,ImageStat,ImageGrab
from atomic_dry_jump_contract264 import read_rows,validate_arc,bracket_pixels,TICK,PRESENT
from atomic_sight264 import observations

SEED=2

class Capture:
    """Read the actual focused game window during a physical jump.
    No generated clip/frames. Retain originals and monotonic sampling times.
    """
    def __init__(self,nav,gui,win,log,out,label,mark):
        self.nav,self.gui,self.win,self.log,self.out,self.label,self.mark=nav,gui,win,log,out,label,mark
        self.stop=threading.Event()
        self.ready=threading.Event()
        self.error=[]
        self.frames=[]
        self.thread=threading.Thread(target=self.run,daemon=True)
    def latest(self):
        rows=read_rows(self.log()[self.mark:],PRESENT)
        return rows[-1] if rows else None
    def actual_window(self):
        # Geometry and focus checks are outside the short acquisition
        # bracket, but exact target ownership must hold on both sides.
        self.nav.focus()
        w,h=self.gui.client_size(self.win)
        assert w>=500 and h>=300
        if self.nav.windows:
            import win32api as a,win32gui as g
            x,y=g.ClientToScreen(self.win,(0,0))
            mon=a.MonitorFromWindow(self.win,2)
            l,t,r,b=a.GetMonitorInfo(mon)["Work"]
            assert l<=x and t<=y and x+w<=r and y+h<=b
            for dx,dy in ((5,5),(w-6,5),(5,h-6),(w-6,h-6),(w//2,h//2)):
                hit=g.WindowFromPoint((x+dx,y+dy))
                assert hit==self.win or g.IsChild(self.win,hit),"unowned native client pixels"
            return (x,y,w,h)
        # ImageMagick reads the explicit X11 window ID, not the root.
        return (0,0,w,h)

    def grab(self,rect):
        x,y,w,h=rect
        if self.nav.windows:
            image=ImageGrab.grab((x,y,x+w,y+h))
            image.load()
            return image
        # The earlier gui.frame included PNG compression and a separate
        # identify subprocess inside the temporal bracket (0.33-0.39s).
        # Read the same real target's RGB pixels directly; no desktop grab.
        # IM6's import command does not accept -alpha; PPM is naturally
        # lossless RGB without an alpha channel, including on that runner.
        raw=subprocess.check_output(["import","-silent","-window",str(self.win),
                                     "-depth","8","PPM:-"],timeout=5)
        assert raw.startswith(b"P6"),"X11 capture is not binary lossless RGB PPM"
        with Image.open(BytesIO(raw)) as image:
            assert image.format=="PPM" and image.mode=="RGB" and image.size==(w,h),("X11 client geometry changed",image.size,(w,h))
            image.load()
            return image.copy()

    def run(self):
        try:
            while not self.stop.is_set() and len(self.frames)<20:
                rect=self.actual_window()
                image,timing=bracket_pixels(lambda:self.grab(rect),self.latest)
                assert self.actual_window()==rect,"native client moved during capture"
                assert image.size==rect[2:] and len(image.resize((160,100)).getcolors(16000) or [])>=18,"blank native window"
                label=self.label+f"-window-{len(self.frames):02d}"
                path=self.out/(label+".png")
                # PNG stores the acquired original pixels without altering
                # them. Timing after readback must not include disk encoding.
                image.save(path,compress_level=1)
                image.close()
                self.frames.append(dict(timing,file=path.name,
                                        sha256=hashlib.sha256(path.read_bytes()).hexdigest(),bytes=path.stat().st_size))
                assert sum(x["bytes"] for x in self.frames)<24*1024*1024,"capture budget exceeded"
                self.ready.set()
                self.stop.wait(max(0.,.10-(time.monotonic()-timing["begin_monotonic_s"])))
        except Exception as exc:
            self.error.append(repr(exc));self.ready.set()
    def finish(self):
        self.stop.set();self.thread.join(20)
        (self.out/(self.label+"-window-receipts.json")).write_text(
            json.dumps({"source":"actual focused native client window","music":False,"frames":self.frames,"errors":self.error},indent=2))
        assert not self.thread.is_alive() and not self.error,self.error
        assert len(self.frames)>=3,("insufficient actual window captures",self.frames)
    def choose_airborne(self,base):
        # A screenshot is only assigned to the airborne interval when
        # surrounded by actual post-present readings inside that interval.
        candidates=[r for r in self.frames if all(v and v["active"] and v["feet"][1]>base+.10
                                                 for v in (r["present_before"],r["present_after"]))]
        assert candidates,("no actual screenshot bracketed by airborne presented frames",self.label,self.frames)
        with Image.open(self.out/self.frames[0]["file"]) as img:
            a=img.convert("RGB")
        w,h=a.size;region=(w//10,h//10,w*9//10,h*7//10)
        def world_diff(record):
            with Image.open(self.out/record["file"]) as img:b=img.convert("RGB")
            assert b.size==a.size
            score=sum(ImageStat.Stat(ImageChops.difference(a.crop(region),b.crop(region))).mean)/3
            return score
        chosen=max(candidates,key=world_diff)
        score=world_diff(chosen)
        assert score>1.,("airborne actual world pixels did not change",score)
        return dict(chosen,world_mean_absolute_rgb_difference=score)

def run(gui,win,log,out,win32,nav):
    out=Path(out)
    nav.capture_menus=True
    nav.aim(0.,0.)
    nav.wait(nav.pose,"no actual ordinary seed pose",25)
    nav.release()
    def arc(label,moving=False):
        nav.release()
        time.sleep(.45)
        initial=nav.pose()
        assert initial is not None
        start=len(log())
        recorder=Capture(nav,gui,win,log,out,label,start)
        recorder.thread.start()
        rows=None
        input_time=None
        capture_error=None
        try:
            if not recorder.ready.wait(20) or recorder.error:
                # Rendering evidence is independent of physical behavior.
                # Never declare a jump failure just because a screenshot
                # backend is unavailable. The final suite still fails visual.
                capture_error=repr(recorder.error) if recorder.error else "capture readiness timeout"
                recorder.stop.set()
            # KeyDown/KeyUp are sent to focused native window. An unobserved
            # Space is a failed witness, never an engine command fallback.
            input_time=time.monotonic()
            if moving:nav.key("d",True)
            nav.key("space",True)
            try:
                time.sleep(.28)
            finally:
                nav.key("space",False)
                if moving:nav.key("d",False)
            def landed():
                observed=read_rows(log()[start:],TICK)
                return observed if observed and observed[-1]["landed"] else None
            rows=nav.wait(landed,"actual dry candidate jump/landing not observed",15)
            def presented_landing():
                events=read_rows(log()[start:],PRESENT)
                seen_air=any(p["active"] and p["feet"][1]>rows[0]["before"][1]+.10 for p in events)
                return seen_air and bool(events) and not events[-1]["active"] and math.dist(events[-1]["feet"],rows[-1]["after"])<.10
            nav.wait(presented_landing,"no actual post-present landing marker",10)
            time.sleep(.35)
        finally:
            nav.release()
            try:recorder.finish()
            except Exception as exc:capture_error=capture_error or str(exc)
            finally:
                # Preserve actual tick receipts even if capture or comparator fails.
                (out/(label+"-ticks.json")).write_text(json.dumps(read_rows(log()[start:],TICK),indent=2))
                (out/(label+"-presented.json")).write_text(json.dumps(read_rows(log()[start:],PRESENT),indent=2))
        assert rows is not None
        result=validate_arc(rows,stationary=not moving)
        if moving:
            distance=math.hypot(result["end"][0]-initial[0],result["end"][2]-initial[2])
            assert distance>.1,("physical D+Space failed to move",distance)
            result["actual_horizontal_distance"]=distance
        result["input_monotonic_s"]=input_time
        # Keep the independently measured physics result even if actual
        # pixel evidence later rejects the visual gate. Never convert a
        # physical success into visual/Java success or vice versa.
        (out/(label+"-scalar-audit.json")).write_text(json.dumps(result,indent=2))
        visual_path=out/(label+"-visual-audit.json")
        try:
            assert not capture_error,capture_error
            result["captured_airborne_frame"]=recorder.choose_airborne(rows[0]["before"][1])
            result["after_frame"]=nav.frame(label+"-after-landing").name
        except Exception as exc:
            result["visual_verified"]=False
            result["visual_error"]=str(exc)
            visual_path.write_text(json.dumps({"verified":False,"error":str(exc),"java_runtime_pair":False},indent=2))
        else:
            result["visual_verified"]=True
            visual_path.write_text(json.dumps({"verified":True,"frame":result["captured_airborne_frame"],
                                               "java_runtime_pair":False},indent=2))
        return result

    standing=arc("standing")
    moving=arc("moving",moving=True)
    nav.release()
    saved=nav.save_and_reopen()
    assert nav.reopens==1
    terrain=saved["world"]["terrain"]
    assert terrain["seed"]==SEED
    expected=terrain["pose"]["feet"]
    mark=len(log())
    def reopened_pose():
        rows=list(observations(log()[mark:]))
        if rows and math.dist(rows[-1][:3],expected)<.02:return rows[-1]
        return None
    actual=nav.wait(reopened_pose,"saved position not presented after ordinary reopen",35)
    result={"mode":"dry-jump candidate; no Java runtime observation","seed":SEED,
            "ordinary_route":"launcher Play -> ordinary create -> Space -> D+Space -> Save & Quit -> select named world -> Play",
            "standing":standing,"moving":moving,"saved_feet":expected,"reopened_feet":actual[:3],
            "reopens":nav.reopens,"native_ceiling":"not verified on this short route; no fixture or artificial world state",
            "held_space_repeat":"not compared; press edge only","music":False,
            "physical_route_verified":True,"java_runtime_pair":False}
    (out/"native-physical-route.json").write_text(json.dumps(result,indent=2))
    # Reopen image remains a separate required visual evidence step.
    nav.frame("reopened-actual-world")
    assert standing["visual_verified"] and moving["visual_verified"],"physical route verified but strict airborne PNG gate failed (see separate audits)"
    return result

if __name__=="__main__":
    assert len(sys.argv)==3,"usage: atomic-dry-jump-native264.py Atomic[.exe] evidence/dry-jump"
    os.environ["ATOMIC_TEST_DRY_JUMP"]="1"
    path=Path(__file__).with_name("atomic-seeded-window.py")
    spec=importlib.util.spec_from_file_location("atomic_native_candidate_driver",path)
    driver=importlib.util.module_from_spec(spec);spec.loader.exec_module(driver)
    out=Path(sys.argv[2]).resolve();out.mkdir(parents=True,exist_ok=True)
    driver.run(Path(sys.argv[1]).resolve(),out,SEED,"survival",extension=SimpleNamespace(run=run))
