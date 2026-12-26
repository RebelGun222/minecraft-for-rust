"""Physical acceptance driver for the actual, deterministic tree on MIT donor seed 2.
It is not a Minecraft parity comparator. The game only reports camera, crosshair, and outcomes;
normal keyboard, mouse, 2x2 inventory and the native pause menu are the sole control surfaces.
"""
import math,time
def run(gui,win,log,out,win32):
    if win32:
        import win32api as api,win32con as k
        def relative(dx,dy):api.mouse_event(k.MOUSEEVENTF_MOVE,dx,dy,0,0)
        def attack(down):api.mouse_event(k.MOUSEEVENTF_LEFTDOWN if down else k.MOUSEEVENTF_LEFTUP,0,0,0,0)
    else:
        def relative(dx,dy):gui.xdo('mousemove_relative','--',dx,dy)
        def attack(down):gui.xdo('mousedown' if down else 'mouseup',1)
    def pose():
        p=[l for l in log().splitlines() if l.startswith('Atomic sight:')]
        if not p:return None
        v=p[-1].split()[2:];return tuple(map(float,v[:5]))+tuple(map(int,v[5:]))
    def wrap(a):return (a+math.pi)%(2*math.pi)-math.pi
    gains=[.012,.012]
    def front(yaw,pitch,cell=None):
        for _ in range(32):
            v=pose();dx,dy=wrap(yaw-v[3]),pitch-v[4]
            if (cell is not None and tuple(v[5:])==cell) or (cell is None and abs(dx)<.037 and abs(dy)<.055):return
            # Closed-loop calibration in rad per OS pixel. Xvfb and Win32 do not report
            # identical deltas; never set camera angles, move the player or select a block.
            px=max(-80,min(80,round(.8*dx/gains[0])))
            py=max(-55,min(55,round(-.8*dy/gains[1])))
            if px==0 and py==0:break
            relative(px,py);time.sleep(.60)
            after=pose()
            deltas=(wrap(after[3]-v[3]),v[4]-after[4])
            for axis,(m,dr) in enumerate(zip((px,py),deltas)):
                if abs(m)>=2 and .0005<dr/m<.08:
                    gains[axis]=.25*gains[axis]+.75*dr/m
        raise RuntimeError(f'physical mouse did not acquire {cell or (yaw,pitch)}: {pose()}, measured {gains}')
    gui.wait_for(pose,'native sight absent',20)
    front(0.,-.22)  # establish ordinary cardinal heading before the short walk
    for i in range(25):
        x=pose()[0]
        if 5.08<=x<=5.95:break
        gui.press('d' if x<5.08 else 'a',min(.30,max(.07,abs(5.4-x)/4.5)))
        time.sleep(.38)
    target=(5,2,2);x,y,z=pose()[:3];dx,dz=5.5-x,2.5-z
    front(math.atan2(dx,-dz),math.atan2(2.5-y-1.62,math.hypot(dx,dz)),target)
    gui.frame(out,win,'witness-2-target')
    attack(True)
    try:gui.wait_for(lambda:'Atomic GUI ordinary broken: atomic:wood at [5, 2, 2]' in log(),'natural oak log was not mined',30)
    finally:attack(False)
    gui.wait_for(lambda:'Atomic GUI ordinary pickup:' in log(),'log was not collected',20)
    gui.press('e');gui.wait_for(lambda:'Atomic survival inventory: Hands' in log(),'hands inventory failed to open',15)
    # NormalLayout at native client 1000x680: hotbar 0 -> top-left real grid -> output -> hotbar 0.
    for x,y in [(262,540),(442,192),(624,242),(262,540)]:
        gui.click(win,x,y);time.sleep(.36)
    gui.wait_for(lambda:'Atomic survival craft: Planks x4' in log(),'physical grid did not craft four planks',12)
    gui.frame(out,win,'witness-2-inventory');gui.press('e')
    gui.wait_for(lambda:'Atomic survival inventory: closed' in log(),'inventory remained open',10)
