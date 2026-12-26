"""Read-only exact native container slot, hit geometry and screenshot audit.

Controls are logical hit slots, not claims about visible text. Game emits
separate receipts after submitting these exact actually drawn rectangles.
Only a matching native capture is an accepted visual proof.
"""
from pathlib import Path
import json, math
from collections import Counter
from PIL import Image
PREFIX="Atomic container frame: "
CLOSED="Atomic container closed"
COUNTS={"inventory":{"hot":9,"bag":27,"ingredient":4,"output":1},
        "workbench":{"hot":9,"bag":27,"ingredient":9,"output":1},
        "furnace":{"hot":9,"bag":27,"input":1,"fuel":1,"output":1}}

def expected_ids(screen,armor):
    result=[]
    for family,count in COUNTS[screen].items():
        if family in ("output","input","fuel"):
            result.append(screen+"."+family)
        else:
            indices=(0,1,3,4) if screen=="inventory" and family=="ingredient" else range(count)
            result.extend(f"{screen}.{family}.{i}" for i in indices)
    if screen=="inventory" and armor:
        result.extend(f"inventory.armor.{i}" for i in range(4))
    return result

def validate(frame):
    screen=frame["screen"];ctx=frame["context"];size=frame["size"]
    assert screen in (*COUNTS,"creative") and frame["language"] in ("ru","en")
    assert ctx["origin"]=="world" and ctx["network"]=="offline"
    assert ctx["mode"]==("creative" if screen=="creative" else "survival")
    assert len(size)==2 and all(math.isfinite(v) and v>0 for v in size)
    controls=frame["controls"];ids=[c["id"] for c in controls]
    assert len(ids)==len(set(ids)) and controls
    if screen=="creative":
        assert 0<=ctx["page"]<ctx["page_count"] and len(ids)<=36
        assert ids==[f"creative.item.{i}" for i in range(len(ids))]
        keys=[c["detail"] for c in controls]
        assert all(keys) and len(keys)==len(set(keys))
    else:
        armor=any(i.startswith("inventory.armor.") for i in ids)
        assert ids==expected_ids(screen,armor),(screen,ids)
    assert not any("recipe_book" in i or "offhand" in i for i in ids)
    rectangles=[]
    for c in controls:
        assert c["enabled"] is True and c["kind"]=="logical_slot" and type(c["label"]) is str
        x,y,w,h=c["rect"]
        assert all(math.isfinite(v) for v in (x,y,w,h)) and x>=0 and y>=0 and w>0 and h>0
        assert x+w<=size[0]+.01 and y+h<=size[1]+.01,(c,size)
        assert all(not(x<r and x+w>l and y<b and y+h>t) for l,t,r,b in rectangles),c
        rectangles.append((x,y,x+w,y+h))
    return frame

def states(log,at=0):
    for line in log[at:].split("\n")[:-1]:
        if line.startswith(PREFIX):yield validate(json.loads(line[len(PREFIX):]))
        elif line.rstrip("\r")==CLOSED:yield None

def recess_present(image,rect,screen):
    x,y,w,h=rect
    # Existing slot fills: corners outside centered item/number artwork.
    colors=((33,30,42),(89,73,113)) if screen=="creative" else ((54,58,77),(83,87,107))
    score=0
    for u,v in ((.10,.10),(.90,.10),(.10,.90),(.90,.90)):
        pixel=image.getpixel((round(x+w*u),round(y+h*v)))[:3]
        if any(max(abs(a-b) for a,b in zip(pixel,c))<=3 for c in colors):score+=1
    return score>=2

def matches(frame,path):
    with Image.open(path) as raw:
        im=raw.convert("RGB")
        if tuple(im.size)!=tuple(frame["size"]):return False
        return all(recess_present(im,c["rect"],frame["screen"]) for c in frame["controls"])

class Evidence:
    def __init__(self,gui,win,log,out):
        self.gui,self.win,self.log,self.out=gui,win,log,Path(out)
        self.proofs=[]
    def current(self):
        # Fast last complete receipt; don't repeatedly parse long route
        # histories while a time-sensitive real food/armor frame is captured.
        text=self.log();complete=text[:text.rfind("\n")+1]
        # Prefixes in logs may be at byte zero as well.
        indexed="\n"+complete
        start=indexed.rfind("\n"+PREFIX)+1
        closed=indexed.rfind("\n"+CLOSED)+1
        if start<=closed or start==0:return None
        complete=indexed
        line=complete[start:complete.find("\n",start)]
        return validate(json.loads(line[len(PREFIX):]))
    def fresh(self,screen,at,predicate=lambda _:True):
        def ready():
            rows=list(states(self.log(),at))
            f=rows[-1] if rows else None
            return f if f and f["screen"]==screen and predicate(f) else None
        return self.gui.wait_for(ready,"no fresh actual container frame: "+screen,15)
    def add(self,frame,path):
        proof=dict(frame)
        proof["frame"]=Path(path).name
        proof["slot_count"]=len(frame["controls"])
        proof["family_counts"]=dict(Counter(c["id"].split(".")[1] for c in frame["controls"]))
        proof["absent_controls"]=(["inventory.recipe_book","inventory.offhand"] if frame["screen"]=="inventory"
            else ["workbench.recipe_book"] if frame["screen"]=="workbench"
            else ["furnace.recipe_book"] if frame["screen"]=="furnace" else ["creative.tabs.N"])
        self.proofs.append(proof)
        return proof
    def capture(self,screen,label,at,predicate=lambda _:True,require_armor=False):
        self.fresh(screen,at,predicate)
        attempt=0
        def try_image():
            nonlocal attempt
            f=self.current()
            if not f or f["screen"]!=screen or not predicate(f):return None
            if require_armor:
                assert [c["id"] for c in f["controls"]]==expected_ids("inventory",True),"new ordinary inventory must expose real four armor slots"
            candidate=f"{label}-present-{attempt:02d}";attempt+=1
            try:self.gui.frame(self.out,self.win,candidate)
            except RuntimeError as exc:
                if "blank/undersized "+candidate not in str(exc):raise
                return None
            path=self.out/(candidate+".png")
            if self.current()!=f or not matches(f,path):return None
            final=self.out/(label+".png");path.rename(final)
            return self.add(f,final)
        return self.gui.wait_for(try_image,"no actual slot recess image: "+label,15)
    def maybe_record(self,path,before):
        # Opportunistically accept existing native screenshots from earned
        # workbench/furnace routes only if actual current receipt still
        # matches every slot corner. No extra frame or input here.
        if not before or before["screen"] not in ("workbench","furnace"):return
        if any(p["screen"]==before["screen"] for p in self.proofs):return
        if self.current()==before and matches(before,path):
            self.add(before,path)
    def write(self):
        observed=[]
        for f in states(self.log()):
            if f and f not in observed:observed.append(f)
        (self.out/"container-receipts.json").write_text(json.dumps({
            "source":"actual submitted interactive slots and separate matching real native PNGs; logical labels are not visible text",
            "frames":self.proofs,"observed_render_receipts":observed,
            "scope":"creative item choices only, not Java category/tab equivalence; recipe book/offhand absent; workbench/furnace may have semantic receipts without matching actual image"
        },indent=2),encoding="utf8")


def self_test():
    # Pure schema negative tests. Never emitted as actual native proof.
    def fixture(screen,armor=False):
        ids=expected_ids(screen,armor)
        return {"screen":screen,"language":"en","context":{"origin":"world","mode":"survival","network":"offline"},
                "size":[1000,680],"controls":[{"id":i,"kind":"logical_slot","enabled":True,
                    "label":"logical slot","rect":[(n%9)*30,(n//9)*30,24,24]}
                    for n,i in enumerate(ids)]}
    for screen,armor,count in (("inventory",True,45),("inventory",False,41),("workbench",False,46),("furnace",False,39)):
        frame=fixture(screen,armor);assert len(validate(frame)["controls"])==count
        broken=fixture(screen,armor);broken["controls"].pop()
        # Old-format inventory may legitimately have no armor, but a partial
        # four-group removal must always fail.
        try:validate(broken)
        except AssertionError:pass
        else:raise AssertionError("missing real logical slot was accepted")
        duplicate=fixture(screen,armor);duplicate["controls"][0]["rect"]=duplicate["controls"][1]["rect"]
        try:validate(duplicate)
        except AssertionError:pass
        else:raise AssertionError("overlapping hit slots were accepted")
    frame=fixture("inventory",True)
    log=PREFIX+json.dumps(frame)+"\n"
    # Test complete/partial/closed parser; no real screenshot claimed.
    assert list(states(log))==[frame]
    assert list(states(log[:-1]))==[]
    assert list(states(log+CLOSED+"\n"))==[frame,None]
    print("Exact container counts, missing/overlapping slot rejection and complete-line parser passed (schema only).")

if __name__=="__main__":self_test()
