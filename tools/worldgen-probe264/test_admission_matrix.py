import collections
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from admission_matrix import ROOT, POLICY, build_matrix, read_samples, state_at, props_at, donor_names

class MatrixTests(unittest.TestCase):
    def setUp(self):
        self.expected=json.loads((ROOT/'expected.json').read_text())
        self.matrix=json.loads((ROOT/'admission-matrix.json').read_text())
    def test_pinned_matrix_fact_recheck(self):
        # Re-evaluate the independent Atomic facts and named policy against the
        # committed counts: this fast test does NOT regenerate donor chunks.
        names={r['donor_id']:r['donor_name'] for r in self.matrix['rows']}
        result=build_matrix(self.matrix['chunks'],names)
        for path, digest in self.matrix['asset_sha256'].items():
            self.assertEqual(result['asset_sha256'][path], digest, f'Checkout changed pinned bytes: {path}')
        self.assertEqual(result,self.matrix)
        self.assertFalse(self.matrix['game_admission'])
        self.assertEqual(self.matrix['unique_donor_id_states'],20)
        self.assertEqual(sum(r['cells'] for r in self.matrix['rows']),196608)
        self.assertEqual(self.matrix['status_cells'],{'host_empty':71830,'host_plain':102470,'conditional_host':299,'blocked_runtime':17549,'blocked_state':4460})
    def test_all_seed_and_chunk_rows_close(self):
        rows=self.matrix['rows']; chunks=self.matrix['chunks']
        for name,chunk in chunks.items():
            self.assertEqual(sum(r['chunk_cells'][name] for r in rows),32768)
            self.assertEqual(chunk['sha256'],self.expected['seeds'][chunk['seed']]['hashes'][name])
        for seed,expected in self.expected['seeds'].items():
            self.assertEqual({f"{r['donor_id']}:0":r['seed_cells'][seed] for r in rows if r['seed_cells'][seed]},expected['counts'])
        self.assertEqual({r['donor_name'] for r in rows}, {p[0] for p in POLICY.values()})
        self.assertNotIn('IRON_ORE',{r['donor_name'] for r in rows})
    def test_state_ambiguity_and_missing_runtime_never_admitted(self):
        rows={r['donor_name']:r for r in self.matrix['rows']}
        for key in ('LEAVES','WATER','TALL_GRASS','SUGAR_CANE','GLOW_LICHEN'):
            self.assertEqual(rows[key]['host_status'],'blocked_state')
            self.assertTrue(all(c['mapped_state'] is None for c in rows[key]['candidates']))
        self.assertEqual(rows['COAL_ORE']['host_status'],'blocked_runtime')
        self.assertEqual(rows['COPPER_ORE']['host_status'],'blocked_runtime')
        self.assertEqual(rows['GRASS']['candidates'][0]['mapped_properties'],{'snowy':'false'})
        self.assertIsNone(rows['DIRT']['candidates'][0]['atomic_legacy']['legacy_drop'])
        self.assertEqual(rows['WOOD']['candidates'][0]['mapped_properties'],{'axis':'y'})
        for name in ('GRANITE','DIORITE','ANDESITE'):
            self.assertEqual(rows[name]['candidates'][0]['visual']['kind'],'atomic_procedural_placeholder')
            self.assertTrue(rows[name]['candidates'][0]['atomic_shared_admission'])
    def test_raw_chunk_rejects_duplicate_wrong_bytes_and_unknown_state(self):
        with tempfile.TemporaryDirectory() as root:
            names=[name for d in self.expected['seeds'].values() for name in d['hashes']]
            paths=[Path(root)/n for n in names]
            bad=b'\x00\x00\x01'*32768
            for path in paths: path.write_bytes(bad)
            with self.assertRaisesRegex(ValueError,'exactly six'): read_samples(paths[:5],self.expected)
            with self.assertRaisesRegex(ValueError,'size/digest'): read_samples(paths,self.expected)
            # Even with a hypothetical correctly hashed unknown donor state,
            # it is refused rather than mapped to the default air class.
            mutated=json.loads(json.dumps(self.expected)); seed=next(s for s,r in mutated['seeds'].items() if names[0] in r['hashes']); mutated['seeds'][seed]['hashes'][names[0]]=hashlib.sha256(bad).hexdigest()
            with self.assertRaisesRegex(ValueError,'unknown donor block/state'): read_samples(paths,mutated)
            # A duplicate path must fail even when the first actual raw bytes
            # match the supplied digest, not only because its bytes are wrong.
            good=b'\x00\x00\x00'*32768
            paths[0].write_bytes(good); mutated['seeds'][seed]['hashes'][names[0]]=hashlib.sha256(good).hexdigest()
            with self.assertRaisesRegex(ValueError,'unexpected/duplicate'): read_samples([paths[0],paths[0],*paths[2:]],mutated)
            with self.assertRaisesRegex(ValueError,'wrong pinned donor'): donor_names(b'unknown')
    def test_partial_property_rejected(self):
        b=['minecraft:oak_log',139,140,[['axis',['x','y','z']]]]
        self.assertEqual(state_at(b,{'axis':'y'}),140)
        self.assertEqual(props_at(b,140),{'axis':'y'})
        with self.assertRaisesRegex(ValueError,'partial'): state_at(b,{})
        with self.assertRaisesRegex(ValueError,'unknown'): state_at(b,{'axis':'south'})

if __name__=='__main__': unittest.main()
