"""Small constructed checks; the complete upstream test packet is local only."""
from copy import deepcopy
import unittest

from java263_thin_geometry import FIELDS, TARGET, audit, integer, state_key, volume


class ThinGeometryTest(unittest.TestCase):
    def cases(self):
        block="minecraft:atomic_sample_pane"
        p=dict.fromkeys(('east','north','south','waterlogged','west'),'false')
        key=state_key(block,p)
        geometry={f:[] for f in FIELDS}
        geometry['collision']=geometry['selection']=[[7/16,0,7/16,9/16,1,9/16]]
        cat={"target":TARGET,"differences":[],
             "blocks":[{'key':block,'properties':{q:['false','true'] for q in p}}],
             "block_states":[{'key':key,'properties':p,'block':block}],
             "state_geometry":{key:geometry}}
        count={'pane':1}
        return cat,key,count

    def audit_case(self,cat,c):
        return audit(cat,materials=c,states=c,distinct=c)

    def test_prefers_distinct_semantic_channels(self):
        cat,k,n=self.cases()
        out=self.audit_case(cat,n)
        actual=out['samples'][0]
        self.assertEqual({'north':'false','east':'false','south':'false','west':'false'},actual['properties'])
        self.assertEqual([((7,0,7,9,16,9),),((7,0,7,9,16,9),),(),(),()],actual['channels'])
        self.assertIsNone(actual['properties'].get('waterlogged'))

    def test_silent_fallback_or_wrong_palette_is_rejected(self):
        cat,k,n=self.cases()
        opaque=deepcopy(cat)
        opaque['state_geometry'][k]['visual']=opaque['state_geometry'][k]['selection']
        missing=deepcopy(cat)
        del missing['state_geometry'][k]
        conflict=deepcopy(cat)
        conflict['differences'].append("incompatible source")
        for bad in (opaque,missing,conflict):
            with self.assertRaises(ValueError):
                self.audit_case(bad,n)

    def test_duplicate_and_extra_states_cannot_be_dropped(self):
        cat,k,n=self.cases()
        repeated=deepcopy(cat)
        repeated['block_states'].append(repeated['block_states'][0])
        extra=deepcopy(cat)
        extra['state_geometry'][k.replace('east=false','east=true')]=cat['state_geometry'][k]
        for bad in (repeated,extra):
            with self.assertRaises(ValueError):
                self.audit_case(bad,n)

    def test_exact_plane_and_bounds_and_union_independent_of_merge(self):
        b=integer([0,0,0,1,1.5,1])
        self.assertEqual(0,volume(()))
        self.assertEqual(volume((b,)),volume(((0,0,0,5,24,16),(5,0,0,16,24,16))))
        for bad in ([0.,0.,0.,1.,1./3,1.],[0,0,0,1.5,1.5,1],[0,1,0,1,1,1]):
            with self.assertRaises(ValueError):
                integer(bad)
