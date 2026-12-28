"""Regression for actual failed Windows wet receipt; not a native run."""
from atomic_baseline_fall264 import dry_region, dry_fall_hurt, BRAKE_Z, actual_support_cells
# Original Windows #52153028040 job 161269092809 (artifact ce74686...):
# actual submerged supply 104->68, HP20, hence no dry-fall witness.
wet=("Atomic survival air: supply=104 submerged=true health=20.0000\n"
     "Atomic survival air: supply=68 submerged=true health=20.0000\n")
assert dry_fall_hurt(wet) is None
# No wet damage can satisfy the dry threshold by accident.
assert dry_fall_hurt(wet+"Atomic survival vitals: health=10.0000 food=20 saturation=5.0000 exhaustion=0.1000\n") is None
# Original Linux report's real hurt value and valid landed region.
assert dry_fall_hurt("Atomic survival vitals: health=10.0000 food=20 saturation=5.0000 exhaustion=0.1000\n")== (10.,20,5.,.1)
assert dry_fall_hurt("Atomic survival vitals: health=14.1000 food=20 saturation=5.0000 exhaustion=0.1000\n") is None
assert BRAKE_Z==1.65
assert dry_region((-2.5,3.,1.0)) and dry_region((-2.4,1.,.551))
assert not dry_region((-2.5,-2.,-.3046))
assert not dry_region((-2.5,3.,-.35))
assert not dry_region((-1.9,3.,1.))
# Actual local body on north ledge: center ray looks at lower z=0,
# but real collision is allowed at z=1 under the overhanging body.
p=(-2.5,3.,.9142)
assert (-3,2,1) in actual_support_cells(p)
assert (-3,1,0) not in actual_support_cells(p)
assert len(actual_support_cells(p))==2
print("Baseline dry-fall route: exact real wet negative, HP threshold, and qualified geometry passed.")
