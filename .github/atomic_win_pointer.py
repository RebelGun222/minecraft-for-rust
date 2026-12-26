"""Shared OS pointer receipt/guard for real normal input on native desktop CI.
No game event injection or direct camera writes. Linux delegates untouched to Nav.
Windows miniquad receives clicks via WM_[LR]BUTTON*, not raw WM_INPUT motion:
a real foreground window doesn't guarantee the actual cursor point is in its
client area. Near edges/non-client region, recenter the actual system cursor,
then reacquire the *previously observed* sight using actual Nav mouse motion.
"""
import json
import os
import time
from pathlib import Path


def inside_game_client(window, foreground, window_at_point, is_child, rect, xy):
    l,t,r,b=rect
    x,y=xy
    return (foreground==window and (window_at_point==window or is_child)
            and l+24<=x<r-24 and t+24<=y<b-24)


class PhysicalPointer:
    def __init__(self, nav, win, out, windows, label, *, verify_only=False):
        self.nav=nav; self.win=win; self.out=Path(out)
        self.windows=bool(windows); self.label=label
        self.verify_only=bool(verify_only) or os.environ.get("ATOMIC_POINTER_VERIFY_ONLY")=="1"
    def sample(self):
        if not self.windows:return None
        import win32api as api, win32gui as g
        win=self.win
        x,y=api.GetCursorPos()
        cx,cy=g.ScreenToClient(win,(x,y))
        rect=g.GetClientRect(win)
        at=g.WindowFromPoint((x,y)); fg=g.GetForegroundWindow()
        child=bool(g.IsChild(win,at))
        return {"screen":[x,y],"client":[cx,cy],"rect":rect,
                "window":int(win),"window_from_point":int(at),
                "foreground":int(fg),"is_child":child,
                "left_down":bool(api.GetAsyncKeyState(0x01)&0x8000),
                "right_down":bool(api.GetAsyncKeyState(0x02)&0x8000),
                "safe":inside_game_client(win,fg,at,child,rect,(cx,cy))}
    def receipt(self,stage,pose=None):
        if not self.windows:return None
        p=self.sample();p["stage"]=stage;p["monotonic"]=time.monotonic()
        if pose is not None:p["pose"]=list(pose)
        with (self.out/(self.label+"-windows-pointer.jsonl")).open("a",encoding="utf8") as f:
            f.write(json.dumps(p)+"\n")
        return p
    def guard_aim(self,label,cell=None):
        if not self.windows:return
        nav,win=self.nav,self.win
        # Do not claim an old ray after actually moving mouse. In grabbed mode
        # macroquad ignores ordinary WM_MOUSEMOVE but listens to raw deltas.
        # SetCursorPos may rotate the physical view; if so, Nav reacquires it.
        start=nav.pose()
        assert start is not None
        if cell is not None:assert tuple(start[5:])==tuple(cell),(label,start,cell)
        import win32api as api,win32gui as g
        for _ in range(4):
            p=self.receipt(label+":before",nav.pose())
            if p["safe"]:
                if cell is not None:assert tuple(nav.pose()[5:])==tuple(cell),(label,nav.pose(),cell)
                return
            assert not self.verify_only,("production captured pointer outside safe client; no driver recovery",p)
            l,t,r,b=g.GetClientRect(win)
            nav.focus()
            api.SetCursorPos(g.ClientToScreen(win,((l+r)//2,(t+b)//2)))
            time.sleep(.40)
            self.receipt(label+":centered",nav.pose())
            nav.aim(start[3],start[4])
            if cell is not None and tuple(nav.pose()[5:])!=tuple(cell):
                nav.aim(start[3],start[4],cell)
        raise AssertionError(("cannot point physical mouse inside actual client",label,self.sample()))
    def down(self,button,label):
        nav=self.nav
        if self.windows:
            p=self.receipt(label+":down-before",nav.pose())
            assert p["safe"] and not p[button+"_down"],("button/input destination not ready",p)
        nav.mouse(button,True)
        if self.windows:
            time.sleep(.025)
            p=self.receipt(label+":down-held",nav.pose())
            assert p[button+"_down"],("OS did not register mouse-down",p)
    def up(self,button,label):
        nav=self.nav
        nav.mouse(button,False)
        if self.windows:
            time.sleep(.025)
            p=self.receipt(label+":up",nav.pose())
            assert not p[button+"_down"],("OS did not release mouse button",p)
    def tap(self,button,label,seconds=.16):
        try:self.down(button,label);time.sleep(seconds)
        finally:self.up(button,label)
        time.sleep(.09)


if __name__=="__main__":
    # Pure geometry regression. This is not mouse input, a native route,
    # nor a claim about any specific Win32 failure; real receipts are mandatory.
    rect=(0,0,1000,680)
    assert inside_game_client(7,7,7,False,rect,(500,340))
    assert inside_game_client(7,7,8,True,rect,(500,340))
    assert not inside_game_client(7,7,99,False,rect,(500,340))
    assert not inside_game_client(7,99,7,False,rect,(500,340))
    for xy in [(-1,340),(1000,340),(500,-1),(500,680),(0,340),(999,340),(500,0),(500,679)]:
        assert not inside_game_client(7,7,7,False,rect,xy),xy
    for xy in [(24,24),(975,655)]:
        assert inside_game_client(7,7,7,False,rect,xy),xy
    print("Pointer hit/edge predicate verified; no native input claimed")
