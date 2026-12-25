import unittest, copy
from ordinary_geology_reach264 import report,EXPECTED,CLASSES
def evidence():
    return {'fresh_ordinary_geology':{'seed':42,'classes':CLASSES,'no_initial_inventory':True,
        'fresh_total_cells':74762,'first_oak_logs_after_two_reopens':[1,1], 'final_layers':[
        dict(bottom=b,width=w,sha256=s,cells=w*w*32,counts_by_class=list(c)+[0]*(len(CLASSES)-len(c))) for b,w,s,c in EXPECTED]}}
class Reach(unittest.TestCase):
    def test_paired_frozen_control_no_executable_claims(self):
        r=report(evidence());self.assertEqual((len(r['sources']),r['closure'],r['shared_of_99']),(11,174,12))
        self.assertIn('not inferred',r['witness_for_shared']['minecraft:tuff']);self.assertNotIn('minecraft:diamond',r['sources']);self.assertIn('minecraft:tuff_bricks',r['additional_shared'])
    def test_wrong_seed_area_digest_or_counts_rejected(self):
        for what in ('seed','area','digest','fake ore','dropped save'):
            e=copy.deepcopy(evidence());w=e['fresh_ordinary_geology'];l=w['final_layers'][0]
            if what=='seed':w['seed']=43
            elif what=='area':l['width']=16
            elif what=='digest':l['sha256']='0'*64
            elif what=='fake ore':l['counts_by_class'][8]=1;l['counts_by_class'][0]-=1
            else:w['first_oak_logs_after_two_reopens']=[1,0]
            with self.assertRaises(ValueError):report(e)
