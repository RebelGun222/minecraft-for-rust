"""QA-only physical XTEST schedules on the current focused test window.

One private X connection, ordered relative server delays, one flush/sync.
No game state, logical edges, frame waits, or synthesized timestamps.
The caller must independently verify actual native timestamps/edge receipts.
"""
import ctypes as C
import time

def _fn(lib,name,restype,*argtypes):
    f=getattr(lib,name);f.restype=restype;f.argtypes=list(argtypes);return f

def physical_schedule(nav,key,schedule):
    """A complete down/up schedule in integer relative-to-first milliseconds."""
    assert not nav.windows, "X11-only physical schedule"
    schedule=list(schedule)
    assert len(schedule) in (2,4) and schedule[0][0]==0
    assert [down for _,down in schedule]==[True,False]*(len(schedule)//2)
    assert all(type(ms) is int and type(down) is bool for ms,down in schedule)
    assert all(0<b[0]-a[0]<=1000 for a,b in zip(schedule,schedule[1:]))
    assert key.lower() not in nav.pressed,("driver already holds scheduled key",key)
    x=C.CDLL("libX11.so.6");t=C.CDLL("libXtst.so.6")
    P=C.c_void_p;I=C.c_int;U=C.c_uint;L=C.c_ulong
    open_display=_fn(x,"XOpenDisplay",P,C.c_char_p)
    close_display=_fn(x,"XCloseDisplay",I,P)
    get_focus=_fn(x,"XGetInputFocus",I,P,C.POINTER(L),C.POINTER(I))
    keysym=_fn(x,"XStringToKeysym",L,C.c_char_p)
    keycode=_fn(x,"XKeysymToKeycode",C.c_ubyte,P,L)
    keymap=_fn(x,"XQueryKeymap",I,P,C.POINTER(C.c_char))
    flush=_fn(x,"XFlush",I,P);sync=_fn(x,"XSync",I,P,I)
    query=_fn(t,"XTestQueryExtension",I,P,*([C.POINTER(I)]*4))
    fake=_fn(t,"XTestFakeKeyEvent",I,P,U,I,L)
    d=open_display(None);assert d,"cannot open current private X11 display"
    queued=False;balanced=False
    try:
        args=[I() for _ in range(4)]
        assert query(d,*(C.byref(v) for v in args)),"XTEST unavailable"
        name={"return":"Return","enter":"Return","escape":"Escape","shift":"Shift_L","ctrl":"Control_L","control":"Control_L","f5":"F5"}.get(key.lower(),key.lower())
        code=keycode(d,keysym(name.encode("ascii")));assert code,"no actual X11 keycode"
        def focus():
            w=L();revert=I();get_focus(d,C.byref(w),C.byref(revert))
            assert w.value==int(nav.win),("physical schedule lost focused game window",w.value,nav.win)
            return w.value
        def is_down():
            bits=C.create_string_buffer(32);keymap(d,bits)
            return bool(bits.raw[code//8]&(1<<(code%8)))
        # Real focus and physical key-up before sending a single request.
        before_focus=focus();assert not is_down(),("scheduled key already physically down",key)
        t0=time.monotonic();calls=[];last=0
        for ms,down in schedule:
            delay=ms-last;last=ms
            a=time.monotonic()
            assert fake(d,code,int(down),delay),"XTestFakeKeyEvent failed"
            b=time.monotonic();queued=True;balanced=not down
            calls.append({"down":down,"requested_relative_delay_ms":delay,"requested_offset_ms":ms,
                          "enqueue_start_ms":(a-t0)*1000,"enqueue_return_ms":(b-t0)*1000})
        # Requests are queued, not timed by those local enqueue calls.
        flush(d);sync(d,0);completed=(time.monotonic()-t0)*1000
        after_focus=focus();assert not is_down(),("physical schedule left key down",key)
        return {"method":"XTestFakeKeyEvent server-relative queued delays", "key":key,
                "keycode":int(code),"focus_before":before_focus,"focus_after":after_focus,
                "requests":calls,"sync_completed_ms":completed}
    finally:
        if queued and not balanced:
            # Only our selected physical key is released, even on failure.
            fake(d,code,0,0);flush(d);sync(d,0)
        close_display(d)

def verify_schedule(dispatch,raw):
    """Compare actual native OS receipts with the actual XTEST request.
    No per-edge host timestamps are invented: enqueues are not dispatch.
    """
    requested=dispatch["requests"]
    actual=[r for r in raw if not r["repeat"]]
    assert len(actual)==len(requested),("physical schedule missing/extra edge",dispatch,raw)
    assert [r["down"] for r in actual]==[r["down"] for r in requested]
    assert all(not r["reset"] for r in raw)
    assert len({r["epoch_ms"] for r in actual})==1
    elapsed=lambda a,b:(b-a)%(1<<32)
    actual_deltas=[elapsed(a["timestamp_ms"],b["timestamp_ms"]) for a,b in zip(actual,actual[1:])]
    requested_delays=[r["requested_relative_delay_ms"] for r in requested[1:]]
    assert all(max(0,want-3)<=real<=want+100 for want,real in zip(requested_delays,actual_deltas)),("native relative schedule outside requested physical bounds",requested_delays,actual_deltas,dispatch)
    assert sum(actual_deltas)<=dispatch["sync_completed_ms"]+3,("native events outside whole flushed host interval",dispatch,actual_deltas)
    assert dispatch["sync_completed_ms"]>=sum(requested_delays)-3
    if len(actual)==4:
        gap=sum(actual_deltas[:2]);want=sum(requested_delays[:2])
        # Preserve independent narrow quick and expired controls. This
        # actual OS timestamp proof is separate from logical flight ticks.
        if want==150:assert 100<=gap<=220,("not an actual quick physical pair",gap,dispatch,actual)
        if want>=350:assert gap>=350,("not an actual expired physical pair",gap,dispatch,actual)
    return {"actual_relative_ms":actual_deltas,"requested_relative_ms":requested_delays,
            "actual_down_gap_ms":sum(actual_deltas[:2]) if len(actual)==4 else None}
