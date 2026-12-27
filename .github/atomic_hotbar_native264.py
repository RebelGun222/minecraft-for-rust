"""Physical Cold-Process Hotbar V2 witness. No GUI run is implied by --self-test.

Fresh V2 Creative and Survival worlds use ordinary launcher/Create and actual
UI actions. The Survival route reuses the existing from-empty earned-tools
native route to obtain non-zero wear rather than inject inventory. A separate
recorded pre-V2 Creative world is copied into a disposable profile (explicit
legacy fixture), never into a real user's profile. Actual selected/hand/slot
receipts and focused PNGs are retained before and after a true process exit.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time

ROOT=Path(__file__).resolve().parent
PREFIX="Atomic hotbar state: "
DEFAULT=["minecraft:grass_block","minecraft:dirt","minecraft:stone","minecraft:oak_log",None,None,None,None,None]
V1_SHA="03b624389e10d4078d6a225580d059854ad049e973cd95d433904ece6ce5e295"


def sibling(name):
    spec=importlib.util.spec_from_file_location(name,ROOT/(name+".py"))
    obj=importlib.util.module_from_spec(spec);spec.loader.exec_module(obj);return obj


def rows(text,prefix=PREFIX):
    return [json.loads(l[len(prefix):]) for l in text.splitlines(keepends=True)
            if l.endswith("\n") and l.startswith(prefix)]


def validate(r):
    assert r["mode"] in ("creative","survival") and type(r["selected"]) is int and 0<=r["selected"]<9
    assert len(r["slots"])==9 and r["held"]==r["slots"][r["selected"]]
    assert type(r["tooltip_visible"]) is bool and r["language"] in ("ru","en")
    assert (r["label"] is None)==(r["held"] is None)
    if r["mode"]=="creative":
        assert all(s is None or isinstance(s,str) and ":" in s for s in r["slots"])
    else:
        assert all(s is None or isinstance(s,dict) and type(s["count"]) is int and s["count"]>0
                   and type(s["wear"]) is int and s["wear"]>=0 and ":" in s["item"] for s in r["slots"])
    return r


def latest(text):
    r=rows(text)
    return validate(r[-1]) if r else None


def wait_hotbar(nav,predicate,mark=0):
    def actual():
        r=latest(nav.log()[mark:])
        return r if r and predicate(r) else None
    return nav.wait(actual,"expected actual post-present hotbar state missing",25)


def same_hand(a,b):
    return all(a[k]==b[k] for k in ("mode","selected","slots","held","label","language"))


def select(nav,slot,label=None):
    mark=len(nav.log());nav.press(str(slot+1))
    return wait_hotbar(nav,lambda r:r["selected"]==slot and
                       (label is None or r["label"]==label and r["tooltip_visible"]),mark)


def change_creative(nav,slot,key):
    # Real palette receipt supplies actual hit rectangle. No guessed grid or
    # injected item. Slots 5..9 are the product's existing editable slots.
    select(nav,slot);mark=len(nav.log());nav.press("e")
    def item():
        frames=rows(nav.log()[mark:],"Atomic container frame: ")
        if not frames or frames[-1]["screen"]!="creative":return None
        frame=frames[-1]
        sibling("atomic_container_receipts264").validate(frame)
        return next((c for c in frame["controls"] if c["detail"]==key),None)
    c=nav.wait(item,"actual registered palette choice absent",25)
    x,y,w,h=c["rect"];nav.gui.click(nav.win,round(x+w/2),round(y+h/2))
    observed=wait_hotbar(nav,lambda r:r["selected"]==slot and r["held"]==key.replace("atomic:","minecraft:"),mark)
    close=len(nav.log());nav.press("e");nav.after(close,"Atomic container closed",20)
    return observed


def move_worn_to_empty_hotbar(nav,slots):
    """Use the real Survival inventory if earned wear is only in slot zero."""
    source=next(i for i,s in enumerate(slots) if s and s["wear"]>0)
    dest=next(i for i,s in enumerate(slots) if i!=0 and s is None)
    expected=list(slots);expected[dest],expected[source]=expected[source],None
    mark=len(nav.log());nav.press("e")
    def controls():
        frames=rows(nav.log()[mark:],"Atomic container frame: ")
        if not frames or frames[-1]["screen"]!="inventory":return None
        frame=frames[-1];sibling("atomic_container_receipts264").validate(frame)
        return {c["id"]:c for c in frame["controls"]}
    cs=nav.wait(controls,"ordinary inventory not actually presented",25)
    for index in (source,dest):
        c=cs[f"inventory.hot.{index}"];x,y,w,h=c["rect"]
        nav.gui.click(nav.win,round(x+w/2),round(y+h/2));time.sleep(.35)
    closed=len(nav.log());nav.press("e");nav.after(closed,"Atomic container closed",20)
    wait_hotbar(nav,lambda r:r["slots"]==expected,mark)
    return dest,expected


def save_contract(doc,state,v2=True):
    validate(state)
    if state["mode"]=="creative":
        if v2:assert doc["creative_hotbar"]=={"selected":state["selected"],"slots":state["slots"]}
        else:assert "creative_hotbar" not in doc and doc["terrain"]["version"]==1
    else:
        assert doc["selected_hotbar"]==state["selected"] and doc["slots"]==state["slots"]


def pid_of(nav):
    if nav.windows:
        import win32process
        return win32process.GetWindowThreadProcessId(nav.win)[1]
    # Some bare X11 clients do not publish _NET_WM_PID. In that case
    # identify only the exact ordinary game process in this disposable
    # profile (not a launcher, unrelated process or guessed PID).
    expected=b"XDG_DATA_HOME="+str(nav.data).encode()
    def belongs(pid):
        try:
            args=(Path("/proc")/str(pid)/"cmdline").read_bytes().split(b"\0")
            if not args or b"--atomic-menu" not in args or Path(os.fsdecode(args[0])).name!="Atomic":return False
            return expected in (Path("/proc")/str(pid)/"environ").read_bytes().split(b"\0")
        except (OSError,ValueError):return False
    try:
        pid=int(nav.gui.xdo("getwindowpid",nav.win))
        if belongs(pid):return pid
    except (subprocess.CalledProcessError,ValueError):pass
    matches=[int(p.name) for p in Path("/proc").iterdir() if p.name.isdigit() and belongs(int(p.name))]
    assert len(matches)==1,("exact disposable ordinary game process not uniquely identified",matches)
    return matches[0]


def exit_client(nav):
    """Actual ordinary Title Quit, proof of old client PID termination."""
    pid=pid_of(nav)
    if nav.windows:
        import win32api,win32event
        handle=win32api.OpenProcess(0x00100000,False,pid) # SYNCHRONIZE
    nav.menu.click("title","title.quit")
    if nav.windows:
        try:assert win32event.WaitForSingleObject(handle,30000)==0,"old native game process did not exit"
        finally:handle.Close()
    else:
        def gone():
            stat=Path(f"/proc/{pid}/stat")
            if not stat.exists():return True
            try:return stat.read_text().rsplit(")",1)[-1].split()[0]=="Z"
            except FileNotFoundError:return True
        nav.wait(gone,"old native game process did not exit",30)
    return pid


def choose_owned_window(windows,pid):
    # EnumWindows order is Z order, not process identity. Never send a click
    # to another game/launcher even on a disposable Windows CI desktop.
    matches=[hwnd for hwnd,owner,visible,title in windows
             if owner==pid and visible and title.startswith("Atomic Preview")]
    if len(matches)>1:raise RuntimeError("ambiguous windows for owned launcher process")
    return matches[0] if matches else None


def owned_launcher_window(driver,child):
    if not driver.WIN:return driver.gui.find("^Atomic Preview")
    import win32gui as g,win32con as c,win32process as proc
    def find():
        wins=[]
        def visit(h,_):
            wins.append((h,proc.GetWindowThreadProcessId(h)[1],g.IsWindowVisible(h),g.GetWindowText(h)))
            return True
        g.EnumWindows(visit,None)
        return choose_owned_window(wins,child.pid)
    h=driver.gui.wait_for(find,"owned Atomic launcher absent")
    g.ShowWindow(h,c.SW_RESTORE)
    try:g.SetForegroundWindow(h)
    except Exception:pass
    driver.gui.wait_for(lambda:g.GetForegroundWindow()==h,"owned launcher did not receive foreground",10)
    return h


def close_own_launcher(nav):
    child=nav.launcher_process;h=nav.launcher_window
    assert child.poll() is None and child.pid>0
    if nav.windows:
        import win32gui as g,win32con as c,win32process as proc
        assert proc.GetWindowThreadProcessId(h)[1]==child.pid and g.GetWindowText(h).startswith("Atomic Preview")
        g.PostMessage(h,c.WM_CLOSE,0,0)
        method="ordinary WM_CLOSE on exact original launcher window"
    else:
        # There may be no window manager in a bare Xvfb. The actual game
        # already quit via its own Title button. Stop only its identified
        # disposable launcher and require complete exit, not a second copy.
        child.terminate();method="terminate owned CI launcher after ordinary game exit"
    child.wait(timeout=15)
    assert child.poll() is not None
    return {"old_launcher_pid":child.pid,"old_launcher_exited":True,"method":method}


def spawn(exe,data,out,seed,mode,name):
    driver=sibling("atomic-seeded-window")
    from atomic_menu_receipts import MenuInput
    td=str(data.parent);log=out/"new-process.log";out.mkdir(parents=True,exist_ok=True)
    env=dict(os.environ,HOME=td,APPDATA=str(data),LOCALAPPDATA=str(data),USERPROFILE=td,
             XDG_DATA_HOME=str(data),XDG_CACHE_HOME=str(data.parent/"cache"),
             XDG_CONFIG_HOME=str(data.parent/"cfg"),ATOMIC_GUI_PROBE="1",ATOMIC_TEST_HOTBAR="1",
             ATOMIC_TEST_SIGHT="1",LIBGL_ALWAYS_SOFTWARE="1")
    def lines():return log.read_text(encoding="utf-8",errors="replace")
    with log.open("wb") as fp:
        child=subprocess.Popen([str(exe)],cwd=td,env=env,stdout=fp,stderr=fp,start_new_session=not driver.WIN)
    try:
        launch=owned_launcher_window(driver,child)
        driver.gui.click(launch,314,337)
        win=driver.gui.find("^Atomic Client")
        panel=MenuInput(driver.gui,win,lines,out)
        nav=driver.nm.Nav(driver.gui,win,lines,out,driver.WIN,data,panel,seed,name,mode,capture_menus=True)
        nav.launcher_process=child;nav.launcher_window=launch
        panel.wait("title")
        return child,nav
    except BaseException:
        stop(child,driver.WIN);raise


def stop(child,windows):
    if child.poll() is None:
        if windows:subprocess.run(["taskkill","/F","/T","/PID",str(child.pid)],stdout=subprocess.DEVNULL)
        else:
            try:os.killpg(child.pid,signal.SIGTERM)
            except ProcessLookupError:pass
    child.wait(timeout=15)


def cold_reopen(exe,nav,saved,expected,out,v2=True):
    old_pid=exit_client(nav)
    old_launcher=close_own_launcher(nav)
    child,new=spawn(exe,nav.data,out,nav.seed,nav.mode,nav.name)
    try:
        new_pid=pid_of(new)
        assert child.pid!=old_launcher["old_launcher_pid"]
        assert new_pid!=old_pid,("new client process not independent",old_pid,new_pid)
        disk=new.reopen();assert disk==saved
        label_receipt=None
        if v2:
            restored=wait_hotbar(new,lambda r:same_hand(expected,r))
            assert same_hand(expected,restored)
            # Capture untouched restored selection/held state BEFORE any
            # key input. Never conflate it with a later tooltip refresh.
            new.frame("cold-reopen-restored")
            if restored["held"] is not None and not restored["tooltip_visible"]:
                select(new,(restored["selected"]+1)%9)
                label_receipt=select(new,expected["selected"],expected["label"])
                assert same_hand(expected,label_receipt)
                new.frame("cold-reopen-tooltip-physical-refresh")
            else:label_receipt=restored
        else:
            restored=wait_hotbar(new,lambda r:r["selected"]==0 and r["slots"]==DEFAULT)
            new.frame("cold-reopen-legacy-defaults")
        proof={**old_launcher,"new_launcher_pid":child.pid,"old_client_pid":old_pid,"old_process_exited":True,"new_client_pid":new_pid,
               "new_process_selected_world":True,"actual_post_present_before_any_input":restored,
               "actual_label_receipt":label_receipt,"ordinary_menu_frames":new.menu.proofs}
        # Quit through the real UI; never modify the selected world externally.
        new.save_and_quit();exit_client(new)
        return proof
    finally:stop(child,new.windows)


def fresh_route(exe,out,mode):
    driver=sibling("atomic-seeded-window")
    from types import SimpleNamespace
    seed=42 if mode=="creative" else 2
    os.environ["ATOMIC_TEST_HOTBAR"]="1";os.environ["ATOMIC_TEST_SIGHT"]="1"
    def extension(gui,win,log,out,windows,nav):
        nav.capture_menus=True
        initial=wait_hotbar(nav,lambda r:r["mode"]==mode)
        if mode=="creative":
            assert initial["slots"]==DEFAULT and initial["selected"]==0
            oak=select(nav,3,"Дубовое бревно");assert oak["held"]=="minecraft:oak_log";nav.frame("ru-oak-log")
            grass=select(nav,0,"Дёрн");assert grass["held"]=="minecraft:grass_block";nav.frame("ru-grass-block")
            change_creative(nav,4,"atomic:black_concrete")
            change_creative(nav,6,"atomic:white_concrete")
            state=wait_hotbar(nav,lambda r:r["selected"]==6 and r["held"]=="minecraft:white_concrete")
            expected=DEFAULT.copy();expected[4]="minecraft:black_concrete";expected[6]="minecraft:white_concrete"
            assert state["slots"]==expected
            earned=None
        else:
            # Existing independent, from-empty route earns tools and actual
            # nonzero wear. It uses the real inventory and physical input;
            # no save writes outside ordinary gameplay.
            earned=sibling("atomic-loop-armor").run(gui,win,log,out,windows,nav)
            d=nav.read_save();occupied=[(i,s) for i,s in enumerate(d["slots"]) if s]
            assert len(occupied)>=2 and any(s["count"]>1 for _,s in occupied)
            expected=d["slots"]
            slot=next((i for i,s in occupied if i!=0 and s["wear"]>0),None)
            if slot is None:
                slot,expected=move_worn_to_empty_hotbar(nav,expected)
            current=latest(log())
            if current["selected"]==slot:select(nav,(slot+1)%9)
            state=select(nav,slot);assert state["slots"]==expected and state["held"]["wear"]>0
        assert state["selected"]!=0 and any(s is None for s in state["slots"])
        nav.frame("before-save-hotbar")
        saved=nav.save_and_quit();save_contract(saved,state)
        reopened_mark=len(log());assert nav.reopen()==saved
        actual=wait_hotbar(nav,lambda r:same_hand(state,r),reopened_mark)
        assert same_hand(state,actual)
        # Real second save/quit to title, then exit old process entirely.
        saved=nav.save_and_quit();save_contract(saved,state)
        (Path(out)/"before-cold-reopen-save.json").write_text(json.dumps(saved,indent=2))
        cold=cold_reopen(exe,nav,saved,state,Path(out)/"cold")
        proof={"initial":initial,"before_save":state,"same_process_restore":actual,
               "cold_process_restore":cold,"native_process_restart":True}
        # This wrapper replaces the original armor step, not a second long
        # route. Preserve its existing report keys and all native artifacts.
        return {**(earned or {}),"hotbar_cold_process":proof}
    driver.run(exe,out,seed,mode,extension=SimpleNamespace(run=extension))


def legacy_route(exe,out):
    raw=(ROOT.parent/"atomic-client/tests/fixtures/stream264/seed42-creative-v1.json").read_bytes()
    assert hashlib.sha256(raw).hexdigest()==V1_SHA
    out.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory() as td:
        data=Path(td)/"data";profile=data/"AtomicIntegration26.4"/"standalone/worlds/created/world-0001"
        profile.mkdir(parents=True);p=profile/"world.json";p.write_bytes(raw)
        name="Old Meadow"
        (profile/"meta.json").write_text(json.dumps({"version":1,"name":name,"mode":"creative"}))
        child,nav=spawn(exe,data,out,42,"creative",name)
        try:
            start=nav.reopen();assert p.read_bytes()==raw
            initial=wait_hotbar(nav,lambda r:r["slots"]==DEFAULT and r["selected"]==0)
            change_creative(nav,6,"atomic:black_concrete")
            state=wait_hotbar(nav,lambda r:r["selected"]==6)
            saved=nav.save_and_quit();save_contract(saved,state,v2=False)
            # Existing game legitimately writes its actual position on save.
            # The old terrain identity/edits, explicit blocks/materials and
            # lack of optional V2 field must survive; checked-in fixture is untouched.
            assert saved["terrain"]["version"]==start["terrain"]["version"] and saved["terrain"]["removed"]==start["terrain"]["removed"]
            assert saved["blocks"]==start["blocks"] and saved["materials"]==start["materials"]
            cold=cold_reopen(exe,nav,saved,state,out/"cold",v2=False)
            (out/"outcomes.json").write_text(json.dumps({"fixture_sha256":V1_SHA,
                "scope":"pre-existing exact pre-V2 fixture; not a new generated world","initial":initial,
                "before_save":state,"saved":saved,"cold":cold},indent=2))
        finally:stop(child,nav.windows)


def self_test():
    assert choose_owned_window([(70,7,True,"Atomic Preview"),(80,8,True,"Atomic Preview"),(60,7,False,"Atomic Preview")],8)==80
    assert choose_owned_window([(70,7,True,"Atomic Preview"),(80,8,True,"Atomic Client")],8) is None
    base={"mode":"creative","selected":3,"slots":DEFAULT,"held":"minecraft:oak_log","label":"Дубовое бревно","tooltip_visible":True,"language":"ru"}
    assert validate(base)==base and latest(PREFIX+json.dumps(base)+"\n")==base
    assert latest(PREFIX+json.dumps(base)) is None
    save_contract({"creative_hotbar":{"selected":3,"slots":DEFAULT}},base)
    try:validate(dict(base,held="minecraft:stone"))
    except AssertionError:pass
    else:raise AssertionError("fake held slot accepted")
    try:save_contract({"creative_hotbar":{"selected":0,"slots":DEFAULT}},base)
    except AssertionError:pass
    else:raise AssertionError("wrong selected save accepted")
    slots=[None]*9;slots[5]={"item":"atomic:wooden_pickaxe","count":1,"wear":7};slots[0]={"item":"atomic:planks","count":4,"wear":0}
    survival={"mode":"survival","selected":5,"slots":slots,"held":slots[5],"label":"Wooden pickaxe","tooltip_visible":True,"language":"ru"}
    validate(survival);save_contract({"selected_hotbar":5,"slots":slots},survival)
    bad=[dict(x) if x else None for x in slots];bad[5]["wear"]=0
    try:save_contract({"selected_hotbar":5,"slots":bad},survival)
    except AssertionError:pass
    else:raise AssertionError("wrong restored wear accepted")
    print("Hotbar native receipt/selection/stack-wear negative controls passed; no native game run.")


if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("exe",type=Path,nargs="?");p.add_argument("out",type=Path,nargs="?")
    p.add_argument("--route",choices=("creative","survival","legacy","all"),default="all");p.add_argument("--self-test",action="store_true")
    a=p.parse_args()
    if a.self_test:self_test();raise SystemExit(0)
    if not a.exe or not a.out:p.error("executable and output directory required")
    exe=a.exe.resolve();out=a.out.resolve()
    routes=("creative","survival","legacy") if a.route=="all" else (a.route,)
    for route in routes:
        dest=out/route if a.route=="all" else out;dest.mkdir(parents=True,exist_ok=True)
        if route=="legacy":legacy_route(exe,dest)
        else:fresh_route(exe,dest,route)
