"""Measure real world displacement of a physical remapped Jump pulse at native timestamps.
Read-only QA telemetry. No movement, flight state, damage, clocks or poses are injected.
Diagnostic mode records a product mismatch without passing it off as an accepted build.
"""
import argparse, importlib.util, json, math, os, time
from pathlib import Path
from types import SimpleNamespace
import atomic_flight_input264 as inp
import atomic_stream_gate264 as stream

def run(gui,win,log,out,win32,nav):
    result={"purpose":"measure already-flying vertical displacement, not the initial flight toggle","pulses":[],"java_runtime_pair":False}
    outfile=Path(out)/"native-flight-pulses.json"
    try:
        # Ordinary fresh world has flight off; enable via its actual two default Jump taps.
        assert not inp.fresh(nav,len(log()))["flying"]
        result["activation"]=inp.toggle(nav,"space",False)
        time.sleep(.65)
        start=inp.fresh(nav,len(log()))
        stream.move_axis(nav,1,start["feet"][1]+5,.40,20,require_flight=True)
        for milliseconds in (20,70,120):
            time.sleep(.70)
            before=stream._return_neutral(nav,len(log()))
            mark=len(log()); nav.focus()
            t0=time.monotonic();nav.key("space",True)
            try:time.sleep(milliseconds/1000)
            finally:nav.key("space",False)
            dispatch=time.monotonic()-t0
            time.sleep(.60)
            after=stream._return_neutral(nav,len(log()))
            raw=log()[mark:]
            sample=inp.rows(raw,inp.NATIVE)
            changes=[r for r in sample if not r["repeat"]]
            assert [r["down"] for r in changes]==[True,False] and all(not r["reset"] for r in changes),changes
            hold=(changes[1]["timestamp_ms"]-changes[0]["timestamp_ms"]) % (1<<32)
            assert 0<hold<500,(milliseconds,hold,changes)
            pressed=inp.rows(raw,inp.FLIGHT)
            assert len(pressed)==1 and pressed[0]["edge"] and not pressed[0]["toggled"] and before["flying"] and after["flying"],(before,pressed,after)
            dy=after["feet"][1]-before["feet"][1]
            assert abs(after["feet"][0]-before["feet"][0])<.001 and abs(after["feet"][2]-before["feet"][2])<.001
            frames=inp.rows(raw,inp.STREAM);assert frames
            expected=hold*.006;error=abs(dy-expected)
            result["pulses"].append({"requested_ms":milliseconds,"native_ms":hold,"dispatch_ms":dispatch*1000,"raw":changes,"max_presented_ms":max(f["dt_ms"] for f in frames),"before":before["feet"],"after":after["feet"],"actual_dy":dy,"expected_dy":expected,"error_blocks":error,"within_one_ms":error<=.0061})
        nav.frame("pulse-flight-final")
        prior=stream._return_neutral(nav,len(log()))
        doc=nav.save_and_reopen()
        saved=doc.get("world",doc)["terrain"]["pose"]; restored=inp.fresh(nav,len(log()))
        assert prior["flying"] and saved["flying"] and restored["flying"]
        assert math.dist(saved["feet"],prior["feet"])<.05 and math.dist(restored["feet"],saved["feet"])<.05
        result["normal_save_reopen"]={"before":prior["feet"],"saved":saved,"after":restored["feet"],"count":nav.reopens}
        result["acceptance_passed"]=all(r["within_one_ms"] for r in result["pulses"])
        if os.environ.get("ATOMIC_REQUIRE_PULSE")=="1":assert result["acceptance_passed"],result["pulses"]
    finally:
        nav.release();outfile.write_text(json.dumps(result,indent=2),encoding="utf-8")
    print("Atomic physical pulse diagnostic:",[(p["native_ms"],p["actual_dy"],p["expected_dy"]) for p in result["pulses"]],flush=True)
    return result

if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("exe",type=Path);p.add_argument("out",type=Path);args=p.parse_args()
    args.out.mkdir(parents=True,exist_ok=True)
    os.environ["ATOMIC_TEST_STREAM"]="1";os.environ["ATOMIC_TEST_SIGHT"]="1"
    spec=importlib.util.spec_from_file_location("seeded",Path(__file__).with_name("atomic-seeded-window.py"))
    driver=importlib.util.module_from_spec(spec);spec.loader.exec_module(driver)
    driver.run(args.exe.resolve(),args.out.resolve(),2,"creative",extension=SimpleNamespace(run=run))
