"""Fail-closed pure receipt regression for physical XTEST schedules."""
import copy
from atomic_x11_key_schedule264 import verify_schedule

def dispatch(offsets,completed=None):
    return {"requests":[{"down":i%2==0,"requested_offset_ms":v,
                         "requested_relative_delay_ms":v-(offsets[i-1] if i else 0)}
                        for i,v in enumerate(offsets)],
            "sync_completed_ms":offsets[-1]+40 if completed is None else completed}
def edges(stamps,epoch=14936136):
    return [{"timestamp_ms":s,"down":i%2==0,"repeat":False,"reset":False,"epoch_ms":epoch}
            for i,s in enumerate(stamps)]
def reject(d,r):
    try:verify_schedule(d,r)
    except AssertionError:return
    raise AssertionError(("unexpected accepted invalid physical receipt",d,r))
def main():
    quick=dispatch([0,45,150,195]);q=edges([14971445,14971490,14971596,14971641])
    assert verify_schedule(quick,q)["actual_down_gap_ms"]==151
    late=dispatch([0,300,700,1000]);r=edges([14971445,14971746,14972147,14972448])
    assert verify_schedule(late,r)["actual_down_gap_ms"]==702
    # Exact failed real Linux CI binary 0289c4fc on the local combined
    # route; native down gap487ms.
    recorded_failure=edges([14971445,14971709,14971932,14971977])
    reject(quick,recorded_failure)
    reject(quick,q[:-1])
    reject(quick,q+[copy.deepcopy(q[-1])])
    wrong=copy.deepcopy(q);wrong[1]["down"]=True;reject(quick,wrong)
    reset=copy.deepcopy(q);reset[1]["reset"]=True;reject(quick,reset)
    epoch=copy.deepcopy(q);epoch[-1]["epoch_ms"]+=1;reject(quick,epoch)
    reject(dispatch([0,45,150,195],completed=100),q)
    reject(quick,edges([14971445,14971490,14971675,14971720]))
    reject(late,edges([14971445,14971490,14971590,14971635]))
    # Native unsigned wrap across a complete pair.
    wrap=edges([(2**32-80+i)%(2**32) for i in [0,45,150,195]])
    assert verify_schedule(quick,wrap)["actual_down_gap_ms"]==150
    print("X11 physical schedule receipt: 3 positive + 9 negative checks passed")
if __name__=="__main__":main()
