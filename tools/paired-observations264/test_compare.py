import copy,hashlib,json,tempfile,unittest
from pathlib import Path
from compare import manifest,run
from adapt_atomic_verify import adapt
ROOT=Path(__file__).parent/'fixtures'

class Compare(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.root=Path(self.tmp.name)
        self.cases=manifest(ROOT/'manifest.json');self.files={s:ROOT/(s+'.jsonl') for s in ('atomic-observed','java-observed','expected-from-data')}
    def tearDown(self): self.tmp.cleanup()
    def change(self,s,fn):
        row=json.loads(self.files[s].read_text());fn(row);p=self.root/(s+'.jsonl');p.write_text(json.dumps(row)+'\n');self.files[s]=p;return p
    def report(self,**kw): return run(self.cases,self.files,**kw)
    def test_synthetic_matches_not_actual(self):
        r=self.report();self.assertEqual(r['actual_pairs_manually_reviewed'],0);self.assertEqual(r['cases'][0]['java_comparison']['status'],'match')
    def test_reviewed_runtime_agreement_and_mismatch(self):
        def mark(x):x['capture']='runtime'
        self.change('atomic-observed',mark);self.change('java-observed',mark)
        def receipt():
            p=self.root/'receipt.json';p.write_text(json.dumps({'schema':1,'receipts':[{'source':s,'sha256':hashlib.sha256(self.files[s].read_bytes()).hexdigest(),'build':'synthetic-example','external_evidence':'TEST ONLY fake receipt','reviewer':'unit-test','review':'external-manual-runtime-capture-review'} for s in ('atomic-observed','java-observed')]}));return p
        p=receipt();self.assertEqual(self.report(receipt_path=p)['actual_pairs_manually_reviewed'],0)
        self.assertEqual(self.report(receipt_path=p,reviewed=True)['actual_pairs_manually_reviewed'],1)
        self.change('java-observed',lambda x:x['outputs'].update(state='example:other'))
        with self.assertRaises(ValueError):self.report(receipt_path=p,reviewed=True)
        r=self.report(receipt_path=receipt(),reviewed=True);self.assertEqual(r['actual_pair_mismatches'],1)
    def test_no_java_data_not_actual(self):
        self.files['java-observed']=None;r=self.report();self.assertEqual(r['actual_pairs_manually_reviewed'],0);self.assertEqual(r['cases'][0]['data_comparison']['status'],'match');self.assertEqual(r['cases'][0]['java_comparison']['status'],'missing-side')
    def test_strict_missing_extra_duplicate(self):
        self.change('java-observed',lambda x:x['outputs'].pop('inventory'))
        with self.assertRaises(ValueError):self.report()
        self.files['java-observed']=ROOT/'java-observed.jsonl';p=self.change('java-observed',lambda x:x.update(id='D20.extra'))
        with self.assertRaises(ValueError):self.report()
        self.files['java-observed']=ROOT/'java-observed.jsonl';p=self.change('java-observed',lambda x:None);p.write_text(p.read_text()*2)
        with self.assertRaises(ValueError):self.report()
    def test_incomparable_and_tolerance(self):
        self.change('java-observed',lambda x:x['context'].update(clock='wall-seconds'));self.assertEqual(self.report()['cases'][0]['java_comparison']['status'],'incomparable')
        self.files['java-observed']=ROOT/'java-observed.jsonl';self.change('java-observed',lambda x:x['outputs'].update(position_x=0.2500005));self.assertEqual(self.report()['cases'][0]['java_comparison']['status'],'match')
        self.change('java-observed',lambda x:x['outputs'].update(position_x=0.250002));self.assertEqual(self.report()['cases'][0]['java_comparison']['status'],'mismatch')
        self.change('java-observed',lambda x:x.update(status='unsupported',reason='TEST unavailable',outputs={}));self.assertEqual(self.report()['cases'][0]['java_comparison']['status'],'incomparable')
    def test_adapter_diagnostic_never_runtime(self):
        rows=adapt({'schema':1,'wall_z':4.3,'fresh_ordinary_geology':{'seed':42,'no_initial_inventory':True,'first_oak_log_ticks':60,'first_oak_logs_after_two_reopens':[1,1]}},'TEST only');self.assertEqual(len(rows),3);self.assertTrue(all(x['capture']=='diagnostic' for x in rows))
    def test_jump_adapter_keeps_measured_outputs_and_rejects_partial_traces(self):
        # Deliberately different from the expected runtime numbers.
        probe = {'grounded_ticks':22, 'airborne_ticks':4, 'wear':2,
                 'pickup_ticks_after_break':11, 'cobblestone':0}
        report = {'schema':1, 'wall_z':4.3, 'jump_mining':probe, 'fresh_ordinary_geology':
                  {'seed':42,'no_initial_inventory':True,'first_oak_log_ticks':60,
                   'first_oak_logs_after_two_reopens':[1,1]}}
        rows = adapt(report, 'TEST only')
        self.assertEqual(len(rows), 5)
        self.assertEqual([r['id'] for r in rows[-2:]], ['D20.jump-stone','D21.jump-pickup'])
        self.assertTrue(all(r['capture']=='diagnostic' for r in rows))
        self.assertEqual(rows[-2]['outputs'] | rows[-1]['outputs'], probe)
        probe['wear'] = True
        with self.assertRaises(ValueError):
            adapt(report, 'TEST only')
        del probe['wear']
        with self.assertRaises(KeyError):
            adapt(report, 'TEST only')

if __name__=='__main__':unittest.main()
