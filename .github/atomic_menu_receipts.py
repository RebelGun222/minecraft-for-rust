"""Read-only semantic observations of *presented* ordinary Atomic menu controls.

The application publishes actual visible labels/bounds after presenting a menu
frame under ATOMIC_GUI_PROBE=1. This driver never sends a semantic action to
the game. Every click goes through the ordinary focused OS mouse. A missing or
disabled control is a failed check, never a fallback guessed coordinate.
"""
from dataclasses import dataclass
import json
import math
import re
import time

PREFIX = "Atomic menu frame: "
FORBIDDEN = re.compile(
    r"\b(?:practice|training|fixture|debug|test mode|sandbox|demo arena|legacy starter)\b"
    r"|практ(?:ик|ическ)|трениров|полигон|отлад|тестов",
    re.IGNORECASE,
)

@dataclass(frozen=True)
class Control:
    id: str
    label: str
    enabled: bool
    rect: tuple
    detail: str = ""
    selected: bool = False
    presentation: str = "text"
    tooltip: object = None
    tooltip_detail: object = None
    tooltip_rect: object = None
    tooltip_trigger: object = None

    def record(self):
        value={"id":self.id,"label":self.label,"enabled":self.enabled,"rect":self.rect,
               "detail":self.detail,"selected":self.selected,"presentation":self.presentation}
        if self.tooltip is not None:
            value.update(tooltip=self.tooltip,tooltip_rect=self.tooltip_rect,tooltip_trigger=self.tooltip_trigger)
            if self.tooltip_detail is not None:value["tooltip_detail"]=self.tooltip_detail
        return value

@dataclass(frozen=True)
class Menu:
    screen: str
    language: str
    controls: tuple
    offset: int
    focus: object = None

    def control(self, name):
        return next((c for c in self.controls if c.id == name), None)

def valid_rect(rect):
    return (type(rect) is list and len(rect)==4
            and all(type(v) in (int,float) and math.isfinite(v) for v in rect)
            and all(v>=0 for v in rect[:2]) and all(v>0 for v in rect[2:]))

def read_menus(text, *, start_offset=0):
    # The newline commits a complete eprintln! receipt. Parsing a partial
    # trailing decimal or truncated Unicode text can target a stale rectangle.
    offset = start_offset
    for line in text.splitlines(keepends=True):
        offset += len(line)
        if not line.endswith("\n") or not line.startswith(PREFIX):
            continue
        try:
            row = json.loads(line[len(PREFIX):])
            screen, language = row["screen"], row["language"]
            if (not isinstance(screen, str) or not re.fullmatch("[a-z0-9_]+",screen)
                    or language not in ("ru","en") or type(row["controls"]) is not list):
                raise ValueError("invalid menu header")
            controls = []
            ids = set()
            for c in row["controls"]:
                name,label,enabled,bounds = (c[k] for k in ("id","label","enabled","rect"))
                detail,selected=c.get("detail"),c.get("selected",False)
                if detail is None:detail=""
                presentation=c.get("presentation","text")
                tooltip,tooltip_detail=c.get("tooltip"),c.get("tooltip_detail")
                tooltip_rect,tooltip_trigger=c.get("tooltip_rect"),c.get("tooltip_trigger")
                has_fields=any(k in c for k in ("tooltip","tooltip_detail","tooltip_rect","tooltip_trigger"))
                if (type(detail) is not str or type(selected) is not bool or type(name) is not str or not re.fullmatch(r"[a-z0-9_.-]+",name)
                        or name in ids or type(label) is not str or not label.strip()
                        or type(enabled) is not bool or not valid_rect(bounds) or presentation not in ("text","icon")):
                    raise ValueError("invalid or duplicate rendered control: "+str(name))
                if has_fields and (presentation!="icon" or type(tooltip) is not str or tooltip!=label
                        or not valid_rect(tooltip_rect) or tooltip_trigger not in ("hover","focus")
                        or (enabled and "tooltip_detail" in c)
                        or (not enabled and (type(tooltip_detail) is not str or not tooltip_detail.strip()))
                        or (tooltip_trigger=="focus" and not enabled)):
                    raise ValueError("invalid presented icon tooltip: "+str(name))
                ids.add(name)
                controls.append(Control(name,label,enabled,tuple(bounds),detail,selected,presentation,
                                        tooltip,tooltip_detail,tuple(tooltip_rect) if tooltip_rect else None,tooltip_trigger))
            focus=row.get("focus")
            if focus is not None and not any(c.id==focus and c.enabled for c in controls):
                raise ValueError("invalid actual keyboard focus")
            tips=[c for c in controls if c.tooltip is not None]
            if len(tips)>1 or any(c.tooltip_trigger=="focus" and c.id!=focus for c in tips):
                raise ValueError("ambiguous or stale presented tooltip")
            yield Menu(screen,language,tuple(controls),offset,focus)
        except (ValueError, KeyError, TypeError, OverflowError) as e:
            # A fully terminated malformed receipt is a genuine probe defect.
            # Fail rather than silently reusing a previous valid page.
            raise AssertionError("invalid native menu receipt: "+str(e)) from e

def latest(text):
    rows = list(read_menus(text))
    return rows[-1] if rows else None

def clean(menu):
    unexpected = [(c.id,c.label) for c in menu.controls
                  if FORBIDDEN.search(c.id.replace("."," ").replace("_"," ")) or FORBIDDEN.search(c.label+" "+c.detail)]
    assert not unexpected, ("test/debug/practice control exposed on ordinary menu",menu.screen,unexpected)

class MenuInput:
    def __init__(self, gui, win, log, out):
        self.gui,self.win,self.log,self.out=gui,win,log,out
        self.proofs=[]
        self._consumed=0
        self._latest=None
    def mark(self):
        return len(self.log())
    def current(self):
        text=self.log()
        if len(text)<self._consumed:
            self._consumed=0
            self._latest=None
        # Parse only newly complete lines. Never keep a partially decoded
        # UTF-8/CRLF suffix across reads: its final text can differ from the
        # prefix read while a native process is still writing eprintln!.
        end=text.rfind("\n")+1
        if end>self._consumed:
            for menu in read_menus(text[self._consumed:end],start_offset=self._consumed):
                self._latest=menu
            self._consumed=end
        return self._latest
    def wait(self, screen, *, after=0, language=None, predicate=lambda m:True, seconds=55):
        def ready():
            m=self.current()
            if m and m.offset>after and m.screen==screen and (language is None or m.language==language) and predicate(m):
                clean(m)
                return m
        return self.gui.wait_for(ready,"no new rendered ordinary menu: "+screen,seconds)
    def semantic(self, screen, identifier):
        m=self.current()
        assert m and m.screen==screen, ("wrong current menu",screen,m.screen if m else None)
        clean(m)
        c=m.control(identifier)
        assert c is not None, ("ordinary rendered control absent",screen,identifier,[v.id for v in m.controls])
        assert c.enabled, ("ordinary rendered control disabled",screen,identifier,c.label)
        return c
    def bounds(self):
        # Window geometry is read only. The CI Win32 harness and Linux XTEST
        # target the same focused game client; never click desktop coordinates.
        return self.gui.client_size(self.win)
    def click(self, screen, identifier):
        c=self.semantic(screen,identifier);x,y,w,h=c.rect
        vw,vh=self.bounds()
        assert 0<=x<x+w<=vw+.01 and 0<=y<y+h<=vh+.01,("clipped ordinary control",c.rect,(vw,vh),identifier)
        mark=self.mark()
        self.gui.click(self.win,round(x+w*.5),round(y+h*.5))
        time.sleep(.18)
        return mark
    def open(self, screen, identifier, target, *, language=None):
        return self.wait(target,after=self.click(screen,identifier),language=language)
    def picture(self, screen, label, *, required=()):
        from PIL import Image, ImageStat
        m=self.wait(screen)
        for ident in required:
            assert m.control(ident),("missing actually rendered control",screen,ident)
        self.gui.frame(self.out,self.win,label)
        path=self.out/(label+".png")
        with Image.open(path) as f:
            w,h=f.size
            assert (w,h)==tuple(self.bounds()),("wrong native client size",f.size,self.bounds())
            for c in m.controls:
                x,y,rw,rh=c.rect
                assert x+rw<=w+.01 and y+rh<=h+.01,("rendered control clipped",c)
                # A button with visible text/edges must produce variation
                # in its actual pixels. This only rejects a visibly blank
                # control, not a claim of OCR or visual Minecraft equivalence.
                if c.id in required:
                    crop=f.convert("RGB").crop((math.floor(x),math.floor(y),math.ceil(x+rw),math.ceil(y+rh)))
                    assert max(ImageStat.Stat(crop).stddev)>2.,("blank ordinary control pixels",label,c.id)
        self.proofs.append({"screen":m.screen,"language":m.language,"frame":path.name,
                            "controls":[c.record() for c in m.controls]})
        return m
    def choose_world(self, expected_name, *, require_single=True):
        # A single click on one actual visible named row only selects it.
        # Most gameplay routes require exactly one disposable world; the
        # independent menu-management route checks two legitimate worlds.
        m=self.wait("solo")
        rows=[c for c in m.controls if re.fullmatch(r"solo\.world\.\d+",c.id)]
        matches=[c for c in rows if c.label==expected_name]
        assert len(matches)==1 and (not require_single or len(rows)==1),("expected legitimate named world",[(c.id,c.label) for c in rows],expected_name)
        row=matches[0];play=m.control("solo.play")
        assert play is not None
        mark=self.click("solo",row.id)
        def selected(m):
            return bool(m.control(row.id) and m.control(row.id).selected
                        and m.control("solo.play") and m.control("solo.play").enabled)
        m=self.wait("solo",after=0 if row.selected and play.enabled else mark,predicate=selected)
        assert "Atomic client world:" not in self.log()[mark:], "a single world row click launched without Play"
        return m
    def select_created(self, expected_name):
        self.choose_world(expected_name)
        return self.click("solo","solo.play")

if __name__=="__main__":
    # Parser/contract-only fixtures deliberately contain no screenshots or
    # native play claims. Exercise all split points including UTF-8 and CRLF.
    def line(screen,lang,label):
        return PREFIX+json.dumps({"screen":screen,"language":lang,"controls":[{"id":screen+".done","enabled":True,"rect":[10,20,50,30],"label":label}]},ensure_ascii=False)
    ru=line("title","ru","Играть")+"\r\n"
    en=line("settings","en","Done")
    for cut in range(len(en)+1):
        assert latest(ru+en[:cut]).screen=="title"
    assert latest(ru+en+"\n").language=="en"
    assert latest(ru[:-1]) is None
    content=[ru]
    cache=MenuInput(None,None,lambda:content[0],None)
    assert cache.current().screen=="title"
    for cut in range(len(en)+1):
        content[0]=ru+en[:cut]
        assert cache.current().screen=="title"
    content[0]=ru+en+"\n"+"Atomic sight: partial"
    assert cache.current().language=="en"
    assert cache.current().offset==len(ru+en+"\n")
    content[0]=ru
    assert cache.current().screen=="title"
    clean(latest(ru))
    try:clean(latest(line("title","en","Debug mode")+"\n"))
    except AssertionError:pass
    else:raise AssertionError("failed to reject exposed debug control")
    try:latest(ru+PREFIX+"{broken}\n")
    except AssertionError:pass
    else:raise AssertionError("accepted malformed completed receipt")
    print("Menu receipt parsing, all partial-line boundaries, visible debug rejection, and actual enabled/bounds contract verified.")
