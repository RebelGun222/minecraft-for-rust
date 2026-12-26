"""Read-only, exact scalar comparator for the opt-in dry powered-jump lane.

Horizon source pins in docs/dry-jump-candidate264.md. This is a comparison
to the donor's bounded scalar projection, never evidence of Java execution.
"""
import json
import math
import struct
import time

TICK = "Atomic dry jump tick: "
PRESENT = "Atomic dry jump presented: "
F32=lambda x:struct.unpack("<f",struct.pack("<f",x))[0]
DRAG=F32(.98)
JUMP=F32(.42)
def read_rows(text,prefix):
    rows=[]
    for line in text.splitlines(keepends=True):
        if line.endswith("\n") and line.startswith(prefix):
            try: row=json.loads(line[len(prefix):])
            except ValueError as exc: raise AssertionError("malformed completed dry receipt") from exc
            assert type(row) is dict
            rows.append(row)
    return rows

def bracket_pixels(acquire,latest,clock=time.monotonic):
    """Bracket actual pixel acquisition, not subsequent encoding or hashing."""
    before=latest()
    begin=clock()
    pixels=acquire()
    end=clock()
    after=latest()
    return pixels,{"begin_monotonic_s":begin,"end_monotonic_s":end,
                   "present_before":before,"present_after":after,
                   "acquisition_s":end-begin}

def validate_arc(rows,*,stationary=False):
    assert 2<=len(rows)<=70,("invalid actual arc duration",len(rows))
    assert [i for i,r in enumerate(rows) if r["started"]]==[0],"one physical accepted jump required"
    assert [i for i,r in enumerate(rows) if r["landed"]]==[len(rows)-1],"exactly one actual landing required"
    assert rows[0]["grounded_before"],"ungrounded jump"
    base=rows[0]["before"][1]
    free_ticks=0
    free_prefix=True
    expected_y=base
    expected_v=JUMP
    max_error=0.
    clipped=[]
    peak=base
    for i,r in enumerate(rows):
        for field in ("before","after","requested","moved"):
            assert len(r[field])==3 and all(math.isfinite(x) for x in r[field]),(i,field,r)
        assert not r["liquid"],("dry comparison became invalid",i)
        for field in ("velocity_in","velocity_out"):
            assert math.isfinite(r[field])
        assert abs(r["velocity_in"]-expected_v)<1e-10,(i,"donor velocity before",r["velocity_in"],expected_v)
        assert abs(r["requested"][1]-F32(expected_v))<1e-7,(i,"requested y",r)
        assert abs(r["after"][1]-r["before"][1]-r["moved"][1])<4e-5,(i,"renderer position / collision mismatch")
        collision=r["requested"][1]!=r["moved"][1]
        if collision:
            clipped.append(i)
            free_prefix=False
        # On collision the engine resets vertical movement before the
        # donor's scalar recurrence. Do not claim matched contact timing.
        expected_v=(0. if collision else expected_v)-.08
        expected_v*=DRAG
        assert abs(r["velocity_out"]-expected_v)<1e-10,(i,"donor post-contact velocity",r)
        if free_prefix:
            expected_y+=r["velocity_in"]
            err=abs(r["after"][1]-expected_y)
            assert err<4e-5,(i,"free jump position",err)
            free_ticks+=1;max_error=max(max_error,err)
        peak=max(peak,r["after"][1])
    if stationary:
        x,y,z=rows[0]["before"]
        assert all(math.hypot(r[k][0]-x,r[k][2]-z)<1e-5 for r in rows for k in ("before","after")),"stationary jump moved horizontally"
        assert free_ticks>=10,("standing open-sky arc insufficient",free_ticks)
        assert abs(peak-base-1.2522033402537238)<4e-5
        assert abs(rows[-1]["after"][1]-base)<4e-5,("floor did not return",rows[-1])
    else:
        assert free_ticks>=1,("moving jump immediately clipped",free_ticks)
    return {"logical_ticks":len(rows),"donor_free_prefix_ticks":free_ticks,
            "max_free_position_error":max_error,"peak_relative":peak-base,
            "clipped_tick_indices":clipped,"start":rows[0]["before"],
            "end":rows[-1]["after"],"exact_scalar_domain":True,
            "contact_parity":False,"java_runtime_pair":False}
