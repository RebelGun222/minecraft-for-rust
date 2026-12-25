"""Checked-in independent admission inventory boundary (no archive/network needed for CI)."""
import csv,hashlib,json,unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
class OrdinaryShared(unittest.TestCase):
    def test_exact_matrix_and_generated_runtime_membership(self):
        raw=(ROOT/'atomic-client/assets/ordinary-shared-26.4.json').read_bytes()
        self.assertEqual(hashlib.sha256(raw).hexdigest(),'ff7081aac97406e8b6bed7b5d7129623014b62f3e169735a3b8b8c83bb967cd1')
        asset=json.loads(raw);self.assertEqual(asset['version'],'26.4')
        with (ROOT/'docs/ordinary-shared-admission-26.4.tsv').open() as f:rows=list(csv.DictReader(f,delimiter='\t'))
        self.assertEqual(len(rows),99);self.assertEqual(len({x['java'] for x in rows}),99)
        chosen={x['java']:x for x in rows if x['admission']!='deny'}
        self.assertEqual(len(chosen),66)
        self.assertEqual(len(asset['rows']),66)
        self.assertEqual({x['java'] for x in asset['rows']},set(chosen))
        self.assertEqual({k for k,x in chosen.items() if x['admission']=='v12-legacy'},
            {'minecraft:stone_bricks','minecraft:chiseled_stone_bricks','minecraft:cracked_stone_bricks'})
        self.assertEqual(sum(x['admission']=='v13-admit' for x in rows),63)
        self.assertTrue(all(x['surface']=='generic-gray-placeholder' for x in rows if x['admission']=='deny'))
        self.assertTrue(all(x['surface']=='original-swatch' for x in chosen.values()))
        self.assertEqual(sum(x['flammable'] for x in asset['rows']),26)
        index=json.loads((ROOT/'atomic-client/assets/loot-index-26.4.json').read_bytes())
        for row in asset['rows']:
            k=row['java'];ref=chosen[k]
            self.assertIs(type(row['flammable']),bool);self.assertIs(type(row['requires_tool']),bool)
            self.assertEqual(row['instrument'],ref['note_instrument_data_only'])
            self.assertEqual((row['block'],row['state'],row['item']),tuple(int(ref[n]) for n in ('block_id','state_id','item_id')))
            self.assertEqual(ref['loot_sha256'],index['tables']['minecraft:blocks/'+k[10:]]['sha256'])
            self.assertEqual(index['tables']['minecraft:blocks/'+k[10:]]['mode'],'self_one')

    def test_acquisition_upper_bound_is_not_confused_with_prepared_placement(self):
        from audit_ordinary_shared_reachability264 import report
        bound=report(ROOT/'atomic-client/assets')
        self.assertEqual((bound['closure_count'],bound['closure_with_counterfactual_dirt']),(93,94))
        self.assertEqual(set(bound['source_keys']),{'minecraft:oak_log','minecraft:cobblestone','minecraft:raw_iron'})
        self.assertEqual(set(bound['reachable_existing_shared']),{'minecraft:stone_bricks','minecraft:chiseled_stone_bricks','minecraft:cracked_stone_bricks'})
        self.assertEqual((len(bound['unreachable_existing_shared']),bound['additional_existing_shared']),(96,[]))
        with (ROOT/'docs/ordinary-shared-admission-26.4.tsv').open() as f:
            rows=sorted(csv.DictReader(f,delimiter='\t'), key=lambda row:row['java'])
        digest=hashlib.sha256(''.join(f"{r['java']}\t{'deny' if r['admission']=='deny' else 'admit'}\n" for r in rows).encode()).hexdigest()
        self.assertEqual(digest,'e56bbb6660f207f6a7940aa7a66ae0b2a6ec4635e7a19d1d827a2326c043a4a5')
        self.assertTrue(set(bound['reachable_existing_shared'])<={r['java'] for r in rows if r['admission']!='deny'})
