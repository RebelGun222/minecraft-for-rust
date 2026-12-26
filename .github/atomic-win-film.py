"""Monotonic-time capture of ONLY the foreground client from a disposable Windows run.
CI input is the ordinary seed-2 route. There is no audio, fabricated scene or player state.
The recorder does not manipulate the target window. Retain source JPEGs and sampling times."""
from pathlib import Path
import importlib.util, json, os, sys, threading, time
from PIL import ImageGrab
import win32gui as win32
assert os.name=='nt'
out=Path(sys.argv[2]).resolve();out.mkdir(parents=True,exist_ok=True)
spec=importlib.util.spec_from_file_location('atomic_seeded_ui',Path(__file__).with_name('atomic-seeded-window.py'))
driver=importlib.util.module_from_spec(spec);spec.loader.exec_module(driver)
stop=threading.Event();thread=None;failure=[];records=[]
def valid(hwnd):
    if not win32.IsWindow(hwnd) or not win32.IsWindowVisible(hwnd) or win32.GetForegroundWindow()!=hwnd:return None
    x,y=win32.ClientToScreen(hwnd,(0,0));left,top,w,h=win32.GetClientRect(hwnd)
    if (w,h)!=(1000,680):return None
    # Corners belong to the game, not a taskbar or unrelated overlay.
    if any(win32.WindowFromPoint((x+i,y+j))!=hwnd for i,j in [(5,5),(w-6,5),(5,h-6),(w-6,h-6),(w//2,h//2)]):return None
    return (x,y,x+w,y+h)
def capture(hwnd):
    try:
        frames=out/'frames';frames.mkdir()
        t0=time.perf_counter();due=t0;invalid_since=None
        while not stop.is_set():
            now=time.perf_counter()
            if now<due:stop.wait(due-now);continue
            due=now+1/12
            rect=valid(hwnd)
            if not rect:
                # A killed client is expected just before run() returns. Never capture a desktop.
                if invalid_since is None:invalid_since=now
                if now-invalid_since>5:raise RuntimeError('target not exclusively visible for >5 seconds')
                continue
            im=ImageGrab.grab(rect).convert('RGB')
            ts=time.perf_counter()-t0
            if valid(hwnd)!=rect:continue
            invalid_since=None
            fn=f'{len(records):05d}.jpg'
            im.save(frames/fn,quality=86,subsampling=1)
            records.append({'file':fn,'elapsed_s':round(ts,6)})
    except Exception as e:failure.append(repr(e))
orig=driver.gui.find
def find(pattern):
    global thread
    hwnd=orig(pattern)
    if pattern=='^Atomic Client' and thread is None:
        thread=threading.Thread(target=capture,args=(hwnd,),name='atomic-window-recorder',daemon=True);thread.start()
    return hwnd
driver.gui.find=staticmethod(find)
try:
    driver.run(Path(sys.argv[1]).resolve(),out,2,'survival')
finally:
    stop.set()
    if thread is not None:thread.join(timeout=10)
    (out/'timestamps.json').write_text(json.dumps({'source':'Windows native foreground client','music':False,'frames':records,'errors':failure},indent=2))
assert thread is not None and not thread.is_alive() and not failure,failure
assert len(records)>=65 and 8<records[-1]['elapsed_s']<200,len(records)
assert all(b['elapsed_s']>a['elapsed_s'] for a,b in zip(records,records[1:])), 'nonmonotonic capture'
# No multi-second holes in a run presented as continuous.
assert max(b['elapsed_s']-a['elapsed_s'] for a,b in zip(records,records[1:]))<2
print('Recorded native Windows Atomic:',len(records),'actual window frames,',records[-1]['elapsed_s'],'seconds')
