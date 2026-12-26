"""Read-only geometry and actual native receipt comparison; no game fixture.

Usage (optional evidence supplied by parent):
 python -B .github/test-atomic-food-waypoint.py good-Win.zip high-Win.zip good-Linux.zip
The two Win artifacts are failed routes; acceptance here means only evaluated
footprint geometry, not a newly completed native food session.
"""
import importlib.util
import math
from pathlib import Path
import sys
import zipfile

spec=importlib.util.spec_from_file_location("food",Path(__file__).with_name("atomic-loop-food.py"))
food=importlib.util.module_from_spec(spec);spec.loader.exec_module(food)
from atomic_sight264 import observations

CELL=(3,17,12)

def old(p):
    return abs(p[1]-17)<.14 and math.hypot(p[0]-3.5,p[2]-12.5)<.17

def at_height(p,cell=CELL):
    return food.footprint_in_column(p,cell) and abs(p[1]-cell[1])<.04

def self_test():
    trace="Atomic walk input: 1 2.0414 17.0 14.5332\r\nAtomic walk input: 0 1.5921 17.0 14.5078"
    assert list(food.applied_walk(trace))==[(1,(2.0414,17.,14.5332))]
    assert list(food.applied_walk(trace+"\n"))[-1]==(0,(1.5921,17.,14.5078))
    assert list(food.applied_walk("Atomic walk input: 1 nan 14 0\n"))==[]
    # Exact coordinates printed by the two native failures, and the
    # alternate final-height overshoot from the later Windows log.
    good=(3.4763,17.,12.6986)
    high=(3.4968,18.,12.7106)
    outside=(3.5244,17.,12.2512)
    assert not old(good) and at_height(good)
    assert not at_height(high) and not at_height(outside)
    assert not at_height((3.5,18.,12.5))
    assert not at_height((3.5,17.,12.69995)), "rounding uncertainty accepted at boundary"
    assert food.footprint_in_column((-3.5,10.,-12.5),(-4,10,-13))
    # Explicit synthetic predicate unit inputs are not native claims.
    supported=(*good,0.,-1.50,3,16,12)
    assert food.settled_footprint([supported]*4,CELL)
    assert not food.settled_footprint([supported]*3,CELL)
    wrong_ray=(*good,0.,-1.50,3,17,13)
    assert not food.settled_footprint([wrong_ray]*4,CELL)
    horizontal=(*good,0.,0.,3,16,12)
    assert not food.settled_footprint([horizontal]*4,CELL)
    moving=(3.41,17.,12.69,0.,-1.50,3,16,12)
    assert not food.settled_footprint([moving]+[supported]*3,CELL)
    apex=(3.5,17.20,12.5,0.,-1.50,3,16,12)
    assert not food.settled_footprint([apex]*4,CELL)
    # Measured .45-block Windows coarse impulse: straight motion from a
    # small off-center error can overshoot. Choose an angled input only.
    px,pz=3.5,12.715
    heading=food.step_heading(px,pz,CELL,.45)
    projected=(px+.45*math.sin(heading),17.,pz-.45*math.cos(heading))
    assert at_height(projected),projected
    print("Footprint, exact level, rounding, four stable downward support rays, and measured-quantum angle contracts passed.")

def from_zip(path):
    with zipfile.ZipFile(path) as archive:
        return list(observations(archive.read("events-tail.txt").decode("utf8",errors="replace")))

def check_evidence(good,high,linux):
    new=from_zip(good);prior=from_zip(high);successful=from_zip(linux)
    assert all(tuple(p[:3])==(3.4763,17.,12.6986) for p in new[-4:])
    assert food.settled_footprint(new[-4:],CELL,require_support_ray=False)
    assert not food.settled_footprint(new[-4:],CELL), "old horizontal observations cannot prove downward ray"
    assert all(tuple(p[:3])==(3.4968,18.,12.7106) for p in prior[-4:])
    assert not food.settled_footprint(prior[-4:],CELL,require_support_ray=False)
    outside=[p for p in new if tuple(p[:3])==(3.5244,17.,12.2512)]
    assert len(outside)>=4 and not food.settled_footprint(outside[-4:],CELL,require_support_ray=False)
    base_windows=[successful[i:i+4] for i in range(len(successful)-3)
                  if food.settled_footprint(successful[i:i+4],CELL)]
    assert base_windows, "a successful Linux artifact must include actual base support rays"
    for y in range(18,27):
        assert any(food.settled_footprint(successful[i:i+4],(3,y,12))
                   for i in range(len(successful)-3)),("successful Linux support level absent",y)
    print("Native archives: later Win stable y17 four-corner geometry PASS, actual down-ray not recorded; prior Win y18 and later Win wrong-column y17 REJECT; successful Linux real downward rays PASS at all ten base/pillar levels.")

if __name__=="__main__":
    self_test()
    if len(sys.argv)==4:check_evidence(*sys.argv[1:])
    elif len(sys.argv)!=1:raise SystemExit(__doc__)
