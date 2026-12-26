"""Real Windows normal-play capture boundary; no captured SetCursorPos recovery.
Existing GUI driver is allowed to place a cursor in visible, ungrabbed menus.
The game itself must keep the hidden pointer in a safe client rectangle.
"""
import ctypes
from ctypes import wintypes
import math
import time
from pathlib import Path

from atomic_win_pointer import PhysicalPointer

SEED=42

def run(gui,win,log,out,win32,nav):
    assert win32,'Windows-specific native capture contract'
    import win32api as api, win32gui as g, win32con as k
    out=Path(out)
    pointer=PhysicalPointer(nav,win,out,True,'capture-edge',verify_only=True)
    assert pointer.verify_only
    user32=ctypes.windll.user32
    def clip():
        r=wintypes.RECT()
        assert user32.GetClipCursor(ctypes.byref(r))
        return [r.left,r.top,r.right,r.bottom]
    def client():
        l,t,r,b=g.GetClientRect(win)
        return [*g.ClientToScreen(win,(l,t)),*g.ClientToScreen(win,(r,b))]
    def current_inset():
        c=client();r=clip()
        return r if (c[0]+24<=r[0]<r[2]<=c[2]-24 and
                     c[1]+24<=r[1]<r[3]<=c[3]-24 and pointer.sample()['safe']) else None
    def world_clip():
        return nav.wait(current_inset,'actual game-owned inset clip missing',12)
    def edge_rows(at):
        return [r.rstrip('\r') for r in log()[at:].split('\n')[:-1]
                if r.startswith('Atomic native pointer edge:')]
    def button_at_edge(button,label):
        bind='attack' if button=='left' else 'use'
        pointer.guard_aim(label)
        at=len(log())
        try:
            pointer.down(button,label)
            pressed=nav.wait(lambda:next((r for r in edge_rows(at)
                if all(s in r for s in (f'{button}_pressed=true',f'{button}_down=true',
                    f'bind_{bind}_pressed=true',f'bind_{bind}_down=true','captured=true','active=true'))),None),
                'native default '+button+' press not delivered',4)
        finally:
            pointer.up(button,label)
        released=nav.wait(lambda:next((r for r in edge_rows(at)
            if f'{button}_released=true' in r and f'{button}_down=false' in r),None),
            'native default '+button+' release not delivered',4)
        return {'pressed':pressed,'released':released}
    initial=nav.wait(nav.pose,'no normal seed42 view')
    saved=nav.read_save()
    assert saved['world']['terrain']['seed']==42 and not any(saved['slots']) and not any(saved.get('storage',[]))
    vx,vy,vw,vh=(api.GetSystemMetrics(i) for i in (76,77,78,79))
    desktop=[vx,vy,vx+vw,vy+vh]
    expected=world_clip()
    assert expected!=desktop
    nav.frame('capture-edge-start')
    # Begin horizontal/top button delivery in empty sky, to avoid incidental
    # instant vegetation mining before the separate earned block transaction.
    nav.aim(0.,1.12)
    edges=[]
    for label,dx,dy,axis,boundary in [('left',-1400,0,0,0),('right',1400,0,0,2),
                                      ('top',0,-1100,1,1),('bottom',0,1100,1,3)]:
        def at_edge():
            p=pointer.sample()
            return p if p['safe'] and abs(p['screen'][axis]-(expected[boundary]-(boundary>=2)))<=2 else None
        # Actual relative OS movement; no teleport, game ray write, ClipCursor,
        # SetCursorPos, foreground request or driver's recovery in captured play.
        for _ in range(4):
            nav.move_relative(dx,dy);time.sleep(.48)
            if at_edge():break
        observed=nav.wait(at_edge,'physical cursor did not reach safe '+label+' boundary',3)
        pointer.guard_aim(label)
        # Input continues beyond the clip: horizontal raw look must rotate
        # even though OS cursor remains at the same clamped X.
        raw_yaw=None
        if axis==0:
            pose=nav.pose();nav.move_relative(120 if dx>0 else -120,0)
            after=nav.wait(lambda:(q if (q:=nav.pose()) and
                abs((q[3]-pose[3]+math.pi)%math.tau-math.pi)>.04 else None),
                'raw yaw stopped at clamped OS X',4)
            assert at_edge(),('raw edge changed unsafe cursor',label,pointer.sample())
            raw_yaw=[pose[3],after[3]]
        # Both default buttons must reach the actual gameplay handler at each
        # edge; merely seeing the OS async button bit is not enough.
        left=button_at_edge('left',label+'-left')
        right=button_at_edge('right',label+'-right')
        assert at_edge(),('lost capture after clicks',label,pointer.sample())
        before=nav.pose();time.sleep(.6);after=nav.pose()
        assert abs((after[3]-before[3]+math.pi)%math.tau-math.pi)<.002 and abs(after[4]-before[4])<.002,(
            'idle hidden cursor changed camera',label,before,after)
        edges.append({'edge':label,'clip':clip(),'os_pointer':observed,'raw_yaw':raw_yaw,
                      'default_left':left,'default_right':right,'idle_pose':[before,after]})
        nav.frame('capture-edge-'+label)
    # Actual task switch with a private disposable peer; never force game
    # focus or inspect another application.
    # A new foreground must not retain our old private inset, including after
    # several frames in which miniquad used to reclip on MOVE/SIZE.
    def alt_tab():
        api.keybd_event(k.VK_MENU,api.MapVirtualKey(k.VK_MENU,0),0,0)
        try:
            api.keybd_event(k.VK_TAB,api.MapVirtualKey(k.VK_TAB,0),0,0)
            api.keybd_event(k.VK_TAB,api.MapVirtualKey(k.VK_TAB,0),k.KEYEVENTF_KEYUP,0)
        finally:api.keybd_event(k.VK_MENU,api.MapVirtualKey(k.VK_MENU,0),k.KEYEVENTF_KEYUP,0)
    # Only our own temporary harmless STATIC-style top-level witness is a
    # permitted task-switch peer. Never examine or target other applications.
    import os
    cls='AtomicCaptureFocusWitness'+str(os.getpid())
    instance=api.GetModuleHandle(None)
    wc=g.WNDCLASS();wc.hInstance=instance;wc.lpszClassName=cls;wc.lpfnWndProc=g.DefWindowProc
    g.RegisterClass(wc)
    probe=g.CreateWindowEx(k.WS_EX_APPWINDOW,cls,'Atomic capture focus witness',
        k.WS_OVERLAPPEDWINDOW,20,20,280,140,0,0,instance,None)
    assert probe and probe!=win
    def foreground(hwnd):
        g.PumpWaitingMessages()
        return g.GetForegroundWindow()==hwnd
    try:
        # Initial activation of the driver's own disposable peer only, to
        # make this window the known previous Alt-Tab target.
        g.ShowWindow(probe,k.SW_SHOW);g.UpdateWindow(probe)
        if not foreground(probe):g.SetForegroundWindow(probe)
        nav.wait(lambda:foreground(probe),'could not activate own temporary focus witness',8)
        nav.wait(lambda:clip()==desktop,'old game clip not released on focus loss',8)
        time.sleep(.6);assert foreground(probe) and clip()==desktop,'background gameplay reclaimed clip'
        alt_tab()
        nav.wait(lambda:foreground(win),'Alt-Tab did not restore game from own witness',8)
        assert world_clip()==expected
        alt_tab()
        nav.wait(lambda:foreground(probe),'Alt-Tab did not switch to own temporary window',8)
        nav.wait(lambda:clip()==desktop,'old game clip retained after physical Alt-Tab',8)
        time.sleep(.6);assert foreground(probe) and clip()==desktop
        alt_tab()
        nav.wait(lambda:foreground(win),'second Alt-Tab did not restore game',8)
        assert world_clip()==expected
    finally:
        # Close only the test-owned window. If the physical switch failed,
        # preserve the failure rather than silently requesting focus on game.
        g.DestroyWindow(probe);g.UnregisterClass(cls,instance)
    assert not g.IsWindow(probe)
    # Explicit pause must release, let a real GUI pointer stay near the edge
    # outside our inset, and not recapture until the visible Resume action.
    nav.open_pause();nav.wait(lambda:clip()==desktop,'pause retained capture',6)
    nav.cursor(8,8)
    menu_point=g.ClientToScreen(win,(8,8))
    assert api.GetCursorPos()==menu_point
    time.sleep(.6)
    assert api.GetCursorPos()==menu_point and clip()==desktop,'paused UI pointer moved or reclipped'
    nav.frame('capture-edge-paused')
    nav.menu_click('pause','pause.resume');assert world_clip()==expected
    # Same naturally exposed block verified by ordinary seed42 death witness.
    # Keep real aim and exact accepted break, rather than only pointer events.
    target=(-3,15,6)
    feet=nav.pose()[:3];eye=(feet[0],feet[1]+1.62,feet[2])
    for offset in ((.16,.16,.16),(.25,.24,.16),(.30,.30,.22),(.50,.50,.50)):
        d=tuple(c+q-e for c,q,e in zip(target,offset,eye))
        try:nav.aim(math.atan2(d[0],-d[2])%math.tau,math.atan2(d[1],math.hypot(d[0],d[2])),target)
        except RuntimeError:continue
        if tuple(nav.pose()[5:])==target:break
    else:raise AssertionError(('natural grass source not acquired',nav.pose()))
    pointer.guard_aim('earned-dirt',target);at=len(log())
    try:
        pointer.down('left','earned-dirt')
        nav.wait(lambda:'Atomic GUI ordinary broken: atomic:grass at [-3, 15, 6]' in log()[at:],
                 'natural target not broken by default left',20)
    finally:pointer.up('left','earned-dirt')
    nav.wait(lambda:'Atomic GUI ordinary pickup: 1' in log()[at:],'natural dirt not picked up',15)
    earned=nav.save_and_reopen()
    assert list(target) in earned['world']['terrain']['removed']
    assert earned['slots'][0] and earned['slots'][0]['item']=='minecraft:dirt' and earned['slots'][0]['count']==1,earned['slots']
    assert not any(earned['slots'][1:]) and not any(earned.get('storage',[])), 'unexpected prior edit/drop'
    assert world_clip()==expected
    # With the real earned dirt, place it back against the natural supporting
    # voxel. The ray must prove the same exact neighbor; no fallback block.
    support=(-3,14,6)
    def ray_ok(after=0):
        rows=[r for r in log()[after:].split('\n')[:-1]]
        for i in range(len(rows)-1,-1,-1):
            if rows[i].startswith('Atomic sight:'):
                return any(r.startswith('Atomic placement ray: slot=0 ') and
                    'anchor=-3,14,6 neighbor=-3,15,6' in r for r in rows[i+1:])
        return False
    for dx,dz in ((0.,0.),(.13,0.),(-.13,0.),(0.,.13),(0.,-.13)):
        x,y,z=nav.pose()[:3]
        d=(-2.5+dx-x,14.99-y-1.62,6.5+dz-z)
        nav.aim(math.atan2(d[0],-d[2])%math.tau,math.atan2(d[1],math.hypot(d[0],d[2])))
        if ray_ok():break
    else:raise AssertionError(('natural support/neighbor not acquired',nav.pose()))
    pointer.guard_aim('restore-dirt',support)
    fresh=len(log());nav.wait(lambda:ray_ok(fresh),'current exact support neighbor disappeared',4)
    at=len(log());pointer.tap('right','restore-dirt',.18)
    def placed():
        rows=[r for r in log()[at:].splitlines() if r.startswith('Atomic ordinary placement:')]
        if rows:
            assert len(rows)==1 and rows[0].startswith('Atomic ordinary placement: slot=0 ') and rows[0].endswith(
                'anchor=[-3, 14, 6] cell=[-3, 15, 6] changed=true'),rows
            return rows[0]
    receipt=nav.wait(placed,'real earned dirt right-click placement absent',8)
    restored=nav.save_and_reopen()
    assert not any(restored['slots']) and not any(restored.get('storage',[]))
    assert list(target) in restored['world']['blocks'] and any(
        c==list(target) and item=='dirt' for c,item in restored['world'].get('materials',[])), 'restored dirt absent in actual saved world'
    nav.frame('capture-edge-restored-save')
    nav.save_and_quit()
    nav.wait(lambda:clip()==desktop,'Save and Quit retained capture',8)
    assert not g.IsWindow(probe)
    nav.frame('capture-edge-title-ungrabbed')
    # Exit the actual game window via its ordinary Quit Game control; final
    # observation reads only the OS clip rectangle, never another app's cursor.
    nav.menu_click('title','title.quit')
    gui.wait_for(lambda:not g.IsWindow(win),'game window did not close normally',15)
    final_clip=clip()
    assert final_clip==desktop,('destroyed game retained capture',final_clip)
    return {'production_verify_only':True,'seed':SEED,'driver_captured_recenter':False,
            'initial_pose':initial,'edges':edges,'focus_loss_clip_released':True,
            'pause_ungrabbed_idle_pointer':list(menu_point),'ordinary_break':list(target),
            'ordinary_place':receipt,'native_reopened':nav.reopens,'quit_clip':final_clip,'desktop_unconfined':desktop,'own_focus_window_closed':True}
