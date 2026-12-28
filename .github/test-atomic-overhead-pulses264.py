"""Only checks the physical driving rule; no ray trace is credited here."""
from atomic_stream_gate264 import overhead_physical_pulse_ms, overhead_height_action, usable_overhead_view
cell=(98,20,4)
def row(y):return {"feet":(98.75,y,5.25),"flying":True}
for y,ms,action in [(21.57,240,"space"),(21.77,206,"space"),(24.35,224,"shift"),(120,260,"shift")]:
    r=row(y);assert overhead_height_action(r,cell)==action and overhead_physical_pulse_ms(r,cell)==ms
    assert not usable_overhead_view(r,cell)
assert overhead_height_action(row(23.08),cell) is None
print("strict overhead steering contract passed")
