"""Independent native timed two-tap diagnostic / opt-in Linux stall gate.
Normal launcher, real remap UI, disposable ordinary Creative seed 2.
Do not infer consumed OS transitions from driver calls alone; report the
actual input sample and logical edges and bound the OS dispatch interval.
"""
import importlib.util,json,os,time,signal,subprocess
from pathlib import Path
from types import SimpleNamespace
from atomic_flight_input264 import JUMP,FLIGHT,STREAM,NATIVE,ARM,rows,bind_from_pause,fresh,logical_gap

def prove_native_pair(result,*,expected_edges,expected_toggle):
    raw=result["actual_native_transitions"]
    assert raw,("missing genuine native timestamped button records",result)
    assert all(not r["reset"] for r in raw)
    complete=[r for r in raw if not r["repeat"]]
    assert [r["down"] for r in complete]==[True,False]*expected_edges
    assert len({r["epoch_ms"] for r in raw})==1
    epoch=raw[0]["epoch_ms"]
    edges=result["actual_edges"]
    assert len(edges)==expected_edges and result["toggled"] is expected_toggle
    for raw_down,edge in zip(complete[::2],edges):
        assert edge["native_timestamp_ms"]==raw_down["timestamp_ms"]
        elapsed=(raw_down["timestamp_ms"]-epoch)%(1<<32)
        assert elapsed<1<<31
        assert edge["event_tick"]==(elapsed+49)//50
        assert edge["input_tick"]==edge["event_tick"] # these physical taps are >100ms apart
        assert edge["tick"]==raw_down["execution_tick"]
    if expected_edges==2:
        first,second=edges
        assert second["ordinal"]==first["ordinal"]+1
        assert first["window"]==7 and first["toggled"] is False
        gap=second["input_tick"]-first["input_tick"]
        assert result["logical_gap_ticks"]==gap
        if expected_toggle:
            assert 1<=gap<7 and logical_gap(first,second)==gap and second["window"]==0 and second["toggled"] is True
        else:
            assert gap>=7 and second["window"]==7 and second["toggled"] is False
    return complete

def run(gui,win,log,out,win32,nav):
    assert nav.mode=="creative" and nav.seed==2
    acceptance=os.environ.get("ATOMIC_DIAGNOSTIC_REQUIRE_NATIVE")=="1"
    if acceptance:assert not win32,"Linux-only own-window controlled-stall gate; Windows deliberate stall unverified"
    report={"purpose":"native two complete physical J taps at human cadence, no retry","java_runtime_pair":False,
            "gate":"linux_native_stall" if acceptance else "diagnostic_only"}
    out=Path(out);at=0
    try:
        report["bindings"]=bind_from_pause(nav,{"jump":"j","sneak":"v"})
        assert not fresh(nav,len(log()))["flying"]
        report["controls"]={}
        raw_controls=[]
        def timed(name,schedule,stall=False):
            nonlocal at
            time.sleep(.75) # distinct independent attempts, expired donor window
            assert not fresh(nav,len(log()))["flying"]
            at=len(log())
            stall_start=None;stall_end=None;window_pid=None;stopped_state=None;pid_source=None
            if stall:
                assert not win32
                # Resolve the exact focused GAME window owner. The initial
                # launcher process is NOT the game process. Verify executable
                # identity and observe actual stopped status before input.
                nav.focus()
                expected=Path(os.environ["ATOMIC_DIAGNOSTIC_EXE"]).resolve()
                try:
                    window_pid=int(nav.gui.xdo("getwindowpid",nav.win));pid_source="focused X11 window PID"
                except subprocess.CalledProcessError:
                    # Miniquad X11 does not set _NET_WM_PID. Only inspect
                    # the direct children of OUR own tracked launcher, not
                    # global processes. The exact --atomic-menu child is
                    # the unique normal client created through Play.
                    direct=subprocess.check_output(["ps","--no-headers","--ppid",str(nav.launcher_pid),"-o","pid="],text=True).split()
                    candidates=[]
                    for pid in map(int,direct):
                        proc=Path(f"/proc/{pid}")
                        if proc.joinpath("exe").resolve()==expected and proc.joinpath("cmdline").read_bytes().split(b"\0")[1:-1]==[b"--atomic-menu"]:
                            candidates.append(pid)
                    assert len(candidates)==1,("own launcher game child ambiguous",candidates)
                    window_pid=candidates[0];pid_source="unique exact executable --atomic-menu child of own launcher; focused client"
                assert window_pid!=os.getpid() and window_pid!=nav.launcher_pid and Path(f"/proc/{window_pid}/exe").resolve()==expected
            try:
                if window_pid is not None:
                    stall_start=time.monotonic()
                    os.kill(window_pid,signal.SIGSTOP)
                    deadline=time.monotonic()+1.
                    while time.monotonic()<deadline:
                        stopped_state=next(l for l in Path(f"/proc/{window_pid}/status").read_text().splitlines() if l.startswith("State:"))
                        if "\tT" in stopped_state:break
                        time.sleep(.005)
                    else:raise AssertionError(("window process was not actually stopped",window_pid,stopped_state))
                t0=time.monotonic();calls=[]
                if win32:
                    for offset,down in schedule:
                        time.sleep(max(0.,t0+offset-time.monotonic()))
                        before=time.monotonic();nav.key("j",down);after=time.monotonic()
                        calls.append({"down":down,"call_start_ms":(before-t0)*1000,"call_return_ms":(after-t0)*1000})
                else:
                    from atomic_x11_key_schedule264 import physical_schedule
                    calls=physical_schedule(nav,"j",[(round(offset*1000),down) for offset,down in schedule])
            finally:
                if stall_start is not None:
                    os.kill(window_pid,signal.SIGCONT);stall_end=time.monotonic()
            result={"dispatch":calls,"process_stall_ms":None if stall_start is None else (stall_end-stall_start)*1000,
                    "verified_window_pid":window_pid,"pid_source":pid_source,"stopped_state":stopped_state}
            if win32 and len(calls)==4:
                result["inter_down_interval_bounds_ms"]=[
                    calls[2]["call_start_ms"]-calls[0]["call_return_ms"],
                    calls[2]["call_return_ms"]-calls[0]["call_start_ms"]]
            # No frame/receipt waits during the actual four real OS calls.
            time.sleep(.75);fresh(nav,len(log()))
            text=log()[at:]
            result["actual_samples"]=rows(text,JUMP)
            result["actual_native_transitions"]=rows(text,NATIVE)
            if not win32:
                from atomic_x11_key_schedule264 import verify_schedule
                result["x11_physical_timing"]=verify_schedule(calls,result["actual_native_transitions"])
            result["actual_edges"]=[r for r in rows(text,FLIGHT) if r["edge"]]
            result["actual_frames"]=rows(text,STREAM)
            if len(result["actual_edges"])==2:
                first,second=result["actual_edges"]
                kind="input_tick" if "input_tick" in first and "input_tick" in second else "tick"
                result["logical_gap_ticks"]=second[kind]-first[kind]
            else:result["logical_gap_ticks"]=None
            result["toggled"]=any(r["flying_before"]!=r["flying_after"] for r in result["actual_edges"])
            report["controls"][name]=result
            raw_controls.append("# "+name+"\n"+"".join(l for l in text.splitlines(keepends=True) if l.startswith((JUMP,NATIVE,ARM,FLIGHT,STREAM))))
            return result
        single=timed("single_held",[(0.,True),(.85,False)])
        assert len(single["actual_edges"])==1 and not single["toggled"],single
        if acceptance:
            assert rows(log(),ARM),"native input clock was not armed"
            prove_native_pair(single,expected_edges=1,expected_toggle=False)
        late=timed("expired_pair",[(0.,True),(.30,False),(.70,True),(1.00,False)])
        assert len(late["actual_edges"])==2 and late["logical_gap_ticks"]>=7 and not late["toggled"],late
        if acceptance:prove_native_pair(late,expected_edges=2,expected_toggle=False)
        quick=timed("fast_pair",[(0.,True),(.045,False),(.150,True),(.195,False)],stall=os.environ.get("ATOMIC_DIAGNOSTIC_STALL_FAST")=="1")
        if win32:
            report["cadence_bounded"]=100<=quick["inter_down_interval_bounds_ms"][0] and quick["inter_down_interval_bounds_ms"][1]<=220
        else:
            report["cadence_bounded"]=100<=quick["x11_physical_timing"]["actual_down_gap_ms"]<=220
        if quick["process_stall_ms"] is not None:
            assert quick["stopped_state"] and "\tT" in quick["stopped_state"]
            assert max(r["dt_ms"] for r in quick["actual_frames"])>=200,("no slow presented game frame",quick["actual_frames"])
        nav.frame("native-timed-two-complete-j-taps")
        assert report["cadence_bounded"],("driver could not guarantee requested human interval",quick["dispatch"])
        assert len(quick["actual_edges"])==2 and quick["toggled"],("physical human cadence not recognized",quick["actual_samples"],quick["actual_edges"])
        if quick["actual_native_transitions"]:
            rr=quick["actual_native_transitions"]
            assert [r["down"] for r in rr]==[True,False,True,False]
            assert all(not r["repeat"] and not r["reset"] for r in rr)
            first,second=quick["actual_edges"]
            assert first["native_timestamp_ms"]==rr[0]["timestamp_ms"] and second["native_timestamp_ms"]==rr[2]["timestamp_ms"]
            assert logical_gap(first,second)==quick["logical_gap_ticks"]
        if acceptance:
            rr=prove_native_pair(quick,expected_edges=2,expected_toggle=True)
            assert quick["verified_window_pid"] and quick["pid_source"] and quick["stopped_state"] and "\tT" in quick["stopped_state"]
            assert quick["process_stall_ms"]>=195. and max(r["dt_ms"] for r in quick["actual_frames"])>=200.
            assert len(quick["actual_samples"])==1 and quick["actual_samples"][0]["pressed"] is True and quick["actual_samples"][0]["down"] is False
            assert len({r["execution_tick"] for r in rr})==1
            native_gap=(rr[2]["timestamp_ms"]-rr[0]["timestamp_ms"])%(1<<32)
            assert 100<=native_gap<=220,("native event time outside independent physical probe",native_gap)
            report["native_down_gap_ms"]=native_gap
        before=fresh(nav,len(log()))
        assert before["flying"]
        doc=nav.save_and_reopen() # actual ordinary named world
        saved=doc.get("world",doc)["terrain"]["pose"]
        after=fresh(nav,len(log()))
        import math
        assert saved["flying"] is True and after["flying"] is True
        assert math.dist(saved["feet"],before["feet"])<.1 and math.dist(after["feet"],saved["feet"])<.1
        report["save_reopen"]={"before":before["feet"],"stored":saved,"after":after["feet"],"reopens":nav.reopens}
        report["gate_passed"]=True
        return report
    finally:
        nav.release()
        (out/"timed-j-diagnostic.json").write_text(json.dumps(report,indent=2))
        (out/"timed-j-diagnostic-raw.txt").write_text("".join(locals().get("raw_controls",[])))

if __name__=="__main__":
    import argparse
    parser=argparse.ArgumentParser();parser.add_argument("exe",type=Path);parser.add_argument("out",type=Path);parser.add_argument("--stall-fast",action="store_true");parser.add_argument("--accept-linux-stall",action="store_true")
    args=parser.parse_args()
    os.environ["ATOMIC_TEST_STREAM"]="1";os.environ["ATOMIC_TEST_SIGHT"]="1"
    if args.stall_fast or args.accept_linux_stall:os.environ["ATOMIC_DIAGNOSTIC_STALL_FAST"]="1"
    if args.accept_linux_stall:os.environ["ATOMIC_DIAGNOSTIC_REQUIRE_NATIVE"]="1"
    os.environ["ATOMIC_DIAGNOSTIC_EXE"]=str(args.exe.resolve())
    spec=importlib.util.spec_from_file_location("atomic_seeded_window",Path(__file__).with_name("atomic-seeded-window.py"))
    driver=importlib.util.module_from_spec(spec);spec.loader.exec_module(driver)
    args.out.mkdir(parents=True,exist_ok=True)
    driver.run(args.exe.resolve(),args.out.resolve(),2,"creative",extension=SimpleNamespace(run=run))
