"""Shared physical input and read-only observation for throwaway native Survival worlds."""
from pathlib import Path
import math,time,json,re
import atomic_sight264
def physical_wheel(gui,win,windows,x,y,steps):
    """One deliberate physical wheel action over the actual rendered list."""
    assert isinstance(steps,int) and steps!=0
    if windows:
        import ctypes
        import win32api as a,win32gui as g,win32con as k
        assert g.GetForegroundWindow()==win
        _,_,w,h=g.GetClientRect(win);assert 0<=x<w and 0<=y<h
        point=g.ClientToScreen(win,(int(x),int(y)))
        a.SetCursorPos(point);time.sleep(.15)
        assert a.GetCursorPos()==point and g.GetForegroundWindow()==win
        hit=g.WindowFromPoint(point)
        assert hit==win or g.IsChild(win,hit)
        # DWORD wheel payload encodes negative signed WHEEL_DELTA too.
        ctypes.windll.user32.mouse_event(k.MOUSEEVENTF_WHEEL,0,0,ctypes.c_uint32(120*steps),0)
    else:
        assert gui.xdo("getwindowfocus")==str(win)
        gui.xdo("mousemove","--window",win,int(x),int(y));time.sleep(.12)
        assert gui.xdo("getwindowfocus")==str(win)
        gui.xdo("click","--repeat",abs(steps),4 if steps>0 else 5)

def menu_context(data,menu,origin):
    # Registered ordinary disposable saves, never test-created profile rows.
    active=list(data.rglob("created/world-*/meta.json"))
    context={"mode":"singleplayer","network":"offline","worlds":"nonempty" if active else "empty",
             "origin":origin}
    if menu.screen=="create":
        tabs=[c.id.removeprefix("create.tab.") for c in menu.controls
              if c.id.startswith("create.tab.") and c.selected]
        assert len(tabs)==1 and tabs[0] in ("game","world","more"),("ambiguous actual Create tab",tabs)
        context["tab"]=tabs[0]
    if menu.screen=="bindings":
        key_order=("forward","back","left","right","jump","attack","use","inventory",
                   "hotbar.1","hotbar.2","hotbar.3","hotbar.4","hotbar.5","hotbar.6",
                   "hotbar.7","hotbar.8","hotbar.9","toggleperspective")
        observed=[c.id.removeprefix("bindings.key.") for c in menu.controls if c.id.startswith("bindings.key.")]
        assert observed and all(k in key_order for k in observed),("unknown visible key subscription",observed)
        start=key_order.index(observed[0])
        assert tuple(observed)==key_order[start:start+len(observed)],("noncontiguous real key list",observed)
        context["scroll"]=start
        context["binding_start"]=start
        context["offset"]=start
    if menu.screen=="solo":
        rows=[c for c in menu.controls if re.fullmatch(r"solo\.world\.\d+",c.id)]
        context["list"]="visible" if rows else "empty"
        assert active,"empty profile must not show Select World"
    return context

def button_face_present(image,rect):
    # Shared actual Atomic theme: gradient face colors for normal/hovered/
    # disabled/pressed rows, not a comparison against a synthetic mockup.
    # Sample several off-text points in each recorded visible button rect.
    x,y,w,h=rect
    pairs=[((69,65,76),(57,53,64)),((81,72,94),(57,53,64)),
           ((45,42,53),(36,33,43)),((51,43,64),(51,43,64))]
    palette=[tuple(round(a[i]+(b[i]-a[i])*k/4) for i in range(3))
             for a,b in pairs for k in range(5)]
    matches=0
    for u in (.13,.87):
        for v in (.22,.42,.68,.81):
            pixel=image.getpixel((round(x+w*u),round(y+h*v)))[:3]
            if any(max(abs(a-b) for a,b in zip(pixel,c))<=7 for c in palette):
                matches+=1
    return matches>=5

def capture_menu(panel,data,screen,label,required,origin):
    """Commit only a matching real screenshot and actual presented receipt.
    Bad front-buffer attempts remain unmodified under their own filenames.
    """
    from PIL import Image
    required=tuple(required)
    attempt=0
    def visible():
        nonlocal attempt
        m=panel.wait(screen)
        context=menu_context(data,m,origin)
        assert all(m.control(i) for i in required),("missing required controls",screen,required)
        candidate=f"{label}-present-{attempt:02d}";attempt+=1
        try:
            captured=panel.picture(screen,candidate,required=required)
        except AssertionError as exc:
            if "blank ordinary control pixels" not in str(exc):raise
            return None
        except RuntimeError as exc:
            if "blank/undersized "+candidate not in str(exc):raise
            return None
        proof=panel.proofs.pop()
        path=panel.out/(candidate+".png")
        # Real required generic button faces must be present at the receipt
        # coordinates. Search/name fields and world cards have own geometry;
        # they remain checked by MenuInput.picture and semantic route.
        excluded={"solo.search","create.name","create.seed","edit.name","settings.fov"}
        with Image.open(path) as raw:
            image=raw.convert("RGB")
            ordinary=[captured.control(i) for i in required if i not in excluded and not i.startswith("solo.world.")]
            if ordinary and not all(button_face_present(image,c.rect) for c in ordinary):
                return None
        # Reject a screen transition that raced the screenshot.
        latest=panel.current()
        if latest.screen!=captured.screen or latest.language!=captured.language or latest.controls!=captured.controls:
            return None
        final=panel.out/(label+".png");path.rename(final)
        proof["frame"]=final.name;proof["context"]=context;proof["size"]=list(panel.bounds())
        panel.proofs.append(proof)
        return captured
    return panel.gui.wait_for(visible,"no matching presented native menu pixels: "+label,15)

class Nav:
    def __init__(self,gui,win,log,out,win32,data,menu,seed,name,mode,capture_menus=False):
        self.gui=gui;self.win=win;self.log=log;self.out=out;self.windows=win32;self.data=data;self.menu=menu;self.seed=seed;self.name=name;self.mode=mode;self.capture_menus=capture_menus;self.gains=[.012,.012];self.pressed=set();self.buttons=set();self.reopens=0
    def wait(self,fn,why,seconds=35):return self.gui.wait_for(fn,why,seconds)
    time=staticmethod(time.monotonic)
    def focus(self):
        if self.windows:
            import win32gui as g
            if g.GetForegroundWindow()!=self.win:raise RuntimeError('game lost focus')
        elif self.gui.xdo('getwindowfocus')!=str(self.win):raise RuntimeError('game lost focus')
    def key(self,name,down):
        self.focus();name=str(name).lower()
        if self.windows:
            import win32api as a,win32con as k
            vk={'return':13,'enter':13,'escape':27,'space':32,'shift':16,'shift_l':16,'control':17,'ctrl':17,'control_l':17,'f5':116}.get(name)
            if vk is None:
                if len(name)!=1:raise KeyError(name)
                vk=ord(name.upper())
            a.keybd_event(vk,a.MapVirtualKey(vk,0),0 if down else k.KEYEVENTF_KEYUP,0)
        else:
            key={'return':'Return','enter':'Return','escape':'Escape','shift':'Shift_L','ctrl':'Control_L','control':'Control_L','f5':'F5'}.get(name,name)
            self.gui.xdo('keydown' if down else 'keyup',key)
        if down:self.pressed.add(name)
        else:self.pressed.discard(name)
    def press(self,name,seconds=.12):
        self.key(name,True)
        try:time.sleep(seconds)
        finally:self.key(name,False)
        time.sleep(.10)
    def cursor(self,x,y):
        self.focus();x,y=int(x),int(y)
        if self.windows:
            import win32gui as g,win32api as a
            _,_,w,h=g.GetClientRect(self.win);assert 0<=x<w and 0<=y<h,(x,y,w,h)
            a.SetCursorPos(g.ClientToScreen(self.win,(x,y)))
        else:self.gui.xdo('mousemove','--window',self.win,x,y)
        time.sleep(.16)
    def click(self,x,y,button='left'):
        self.cursor(x,y);self.mouse(button,True)
        try:time.sleep(.15)
        finally:self.mouse(button,False)
        time.sleep(.15)
    def mouse(self,name,down):
        self.focus();k={'left':1,'right':3,'middle':2};n=k[name]
        if self.windows:
            import win32api as a,win32con as w
            d,u={'left':(w.MOUSEEVENTF_LEFTDOWN,w.MOUSEEVENTF_LEFTUP),'right':(w.MOUSEEVENTF_RIGHTDOWN,w.MOUSEEVENTF_RIGHTUP),'middle':(w.MOUSEEVENTF_MIDDLEDOWN,w.MOUSEEVENTF_MIDDLEUP)}[name];a.mouse_event(d if down else u,0,0,0,0)
        else:self.gui.xdo('mousedown' if down else 'mouseup',n)
        if down:self.buttons.add(name)
        else:self.buttons.discard(name)
    def release(self):
        for k in list(self.pressed):self.key(k,False)
        for k in list(self.buttons):self.mouse(k,False)
    def pose(self):
        return atomic_sight264.latest(self.log())
    def move_relative(self,dx,dy):
        self.focus()
        if self.windows:
            import win32api as a,win32con as w
            a.mouse_event(w.MOUSEEVENTF_MOVE,dx,dy,0,0)
        else:self.gui.xdo('mousemove_relative','--',dx,dy)
    def aim(self,yaw,pitch,cell=None):
        wrap=lambda x:(x+math.pi)%(2*math.pi)-math.pi
        self.wait(self.pose,'no native camera/ray trace',20)
        for _ in range(48):
            p=self.pose();dx,dy=wrap(yaw-p[3]),pitch-p[4]
            if cell is not None and tuple(p[5:])==tuple(cell):return p
            if cell is None and abs(dx)<.022 and abs(dy)<.035:return p
            mx=int(max(-80,min(80,round(.82*dx/self.gains[0]))));my=int(max(-55,min(55,round(-.82*dy/self.gains[1]))))
            if mx==my==0:break
            self.move_relative(mx,my);time.sleep(.50);q=self.pose()
            for i,(px,d) in enumerate(zip([mx,my],[wrap(q[3]-p[3]),p[4]-q[4]])):
                if abs(px)>=2 and .0005<d/px<.08:self.gains[i]=.25*self.gains[i]+.75*d/px
        raise RuntimeError(('cannot physically acquire target',cell or [yaw,pitch],self.pose(),self.gains))
    def frame(self,label):
        if not re.fullmatch('[A-Za-z0-9_.-]{1,120}',label):raise ValueError(label)
        self.gui.frame(self.out,self.win,label);return self.out/(label+'.png')
    def read_save(self):
        p=list(self.data.rglob('created/world-0001/world.json'));assert len(p)==1,p
        d=json.loads(p[0].read_bytes());world=d.get('world',d)
        assert world['terrain']['seed']==self.seed and d['version']==(17 if self.mode=='survival' else 9)
        return d
    def after(self,at,needle,secs=45):
        return self.wait(lambda:needle in self.log()[at:],'new event absent: '+needle,secs)
    def menu_click(self, screen, identifier):
        self.release()
        return self.menu.click(screen,identifier)
    def open_pause(self):
        self.release();at=self.menu.mark();self.press('Escape')
        # In a named ordinary world the real Escape exposes the pause menu,
        # not an old practice-specific cursor toggle or key shortcut.
        return self.menu.wait('pause',after=at)
    def save_and_quit(self):
        self.open_pause()
        if self.capture_menus:capture_menu(self.menu,self.data,"pause",self.name+f"-save{self.reopens+1}-pause",("pause.resume","pause.save_quit"),"pause")
        at=self.menu_click('pause','pause.save_quit')
        self.menu.wait('title',after=at)
        return self.read_save()
    def reopen(self):
        self.release()
        assert list(self.data.rglob("created/world-*/meta.json")), "reopen must have a real registered save"
        self.menu.open('title','title.singleplayer','solo')
        if self.capture_menus:capture_menu(self.menu,self.data,"solo",self.name+f"-reopen{self.reopens+1}-solo",("solo.play","solo.create"),"title")
        at=self.menu.select_created(self.name)
        self.wait(lambda:'Atomic death screen: pending' in self.log()[at:] or f'Atomic seeded first frame: {self.seed} ' in self.log()[at:],'world did not reopen alive or dead',100)
        self.reopens+=1;return self.read_save()
    def save_and_reopen(self):
        saved=self.save_and_quit()
        assert self.reopen()==saved,'reopen changed the persisted world';return saved
