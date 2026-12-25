"""Offline audit regression: historic V1 stays unchanged; sidecar fails closed."""
import copy
import csv
import importlib.util
import io
from pathlib import Path
import unittest

HERE=Path(__file__).resolve().parent/'ore-admission264'
spec=importlib.util.spec_from_file_location('ore_audit_v16',HERE/'verify_v16.py')
audit=importlib.util.module_from_spec(spec);spec.loader.exec_module(audit)


class OreFamilyV16Tests(unittest.TestCase):
    def setUp(self):self.receipt=audit.data(HERE/'ore-family-v16-receipt.json')
    def test_exact_v16_sidecar_and_denominators(self):
        self.assertEqual(audit.tsv(self.receipt).encode(),(HERE/'ore-family-v16.tsv').read_bytes())
        rows=list(csv.DictReader(io.StringIO(audit.tsv(self.receipt)),delimiter='\t'))
        self.assertEqual(len(rows),19)
        self.assertEqual(sum(r['plain_table']=='V1' for r in rows),12)
        self.assertEqual(sum(r['plain_table']=='V2' for r in rows),7)
        self.assertEqual(sum(r['runtime_host']=='V1 ordinary dry' for r in rows),10)
        self.assertEqual(sum(r['runtime_host']=='V2 ordinary dry' for r in rows),4)
        self.assertEqual(sum(r['measured_total']=='NA' for r in rows),5)
        self.assertEqual(sum(r['measured_total']=='0' for r in rows),10)
        self.assertEqual(sum(int(r['measured_total']) for r in rows if r['measured_total']!='NA'),140)
        red=[r for r in rows if 'redstone' in r['java']]
        self.assertEqual([(r['state_ids'],r['default_state'],r['bounded_draws'],r['runtime_host']) for r in red],[('8551..8552','8552','2','NOT HOSTED'),('8553..8554','8554','2','NOT HOSTED')])
    def test_missing_actual_route_cannot_claim_earned(self):
        self.receipt['passed_tests'].remove(audit.EARNED['copper_ore'][0])
        with self.assertRaises(ValueError):audit.compile_rows(self.receipt)
    def test_pinned_source_gap_receipt(self):
        d=audit.data(HERE/'gap-sources-v16.json')
        self.assertEqual(len(d['sources']),17)
        self.assertEqual(len(d['xp_common_ranges']),11)
        self.assertEqual(d['xp_common_ranges']['NETHER_QUARTZ_ORE'],[2,5])
        self.assertEqual(d['xp_reference_without_explicit_voxel_range'],{'NETHER_GOLD_ORE':[0,1]})
        self.assertEqual(d['xp_observations']['java_26_4'],'no live paired observation; not established')

    def test_false_route_transcript_rejected(self):
        self.receipt['route_witnesses']['copper_ore']='copper granted by test fixture'
        with self.assertRaises(ValueError):audit.compile_rows(self.receipt)

    def test_count_relabel_or_world_version_and_hash_drift_rejected(self):
        changes=[lambda g:g['final_layers'][1]['counts_by_class'].__setitem__(15,70),lambda g:g['final_layers'][1].__setitem__('sha256','0'*64),lambda g:g['classes'].__setitem__(15,'minecraft:redstone_ore'),lambda g:g.__setitem__('world_schema',[15,12]),lambda g:g.__setitem__('no_initial_inventory',False)]
        for mutate in changes:
            r=copy.deepcopy(self.receipt);mutate(r['geology'])
            with self.assertRaises(ValueError):audit.compile_rows(r)
    def test_immutable_v1_and_candidate(self):
        self.assertEqual(audit.sha((HERE/'ore-family.tsv').read_bytes()),audit.OLD_SHA)
        self.receipt['candidate']='00000000'
        with self.assertRaises(ValueError):audit.compile_rows(self.receipt)

if __name__=='__main__':unittest.main()
