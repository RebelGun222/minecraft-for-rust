import json
from pathlib import Path
import unittest
import atomic264_registry as r


class RegistryCompilerTests(unittest.TestCase):
    def test_bad_go_remainder_is_not_silently_removed(self):
        data = '// Code generated for Minecraft 26.4 (Protocol 778);\nvar craftingRemainders = map[int32]int32{\n weird,\n}\n'
        with self.assertRaisesRegex(ValueError,'unrecognized'):
            r.remainders(data,{})

    def test_tags_reject_cycle_unknown_and_resolve_dedup(self):
        to=lambda *vs:{'values':list(vs)}
        self.assertEqual(r.resolve_tags({'t':to('#s','a'),'s':to('b','a')},{'a':3,'b':1}),{'t':[1,3],'s':[1,3]})
        with self.assertRaisesRegex(ValueError,'cycle'):r.resolve_tags({'s':to('#t'),'t':to('#s')},{})
        with self.assertRaisesRegex(ValueError,'missing key'):r.resolve_tags({'s':to('missing')},{})
        with self.assertRaisesRegex(ValueError,'missing tag'):r.resolve_tags({'s':to('#missing')},{})

    def test_state_ids_verified_not_assumed_and_no_duplicate_world_ranges(self):
        row={'defaultStateId':2,'properties':{'x':['false','true']},'states':{'[x=false]':{'stateId':1},'[x=true]':{'stateId':2}}}
        seen=set(); self.assertEqual(r.block_record('minecraft:test',row,seen)[1:3],[1,2]);self.assertEqual(seen,{1,2})
        with self.assertRaisesRegex(ValueError,'state range'):r.block_record('minecraft:other',row,seen)
        row['states']['[x=true]']['stateId']=3
        with self.assertRaisesRegex(ValueError,'unrepresentable state'):r.block_record('minecraft:test',row,set())

    def test_all_shipped_rows_are_canonical_byte_encoding(self):
        f=Path(__file__).resolve().parents[1]/'atomic-client/assets/registry-26.4.json'
        data=json.loads(f.read_bytes(),object_pairs_hook=r.unique)
        self.assertEqual(r.encode(data),f.read_bytes());self.assertEqual(data['states'],37840)
        self.assertEqual(len(data['blocks']),1311);self.assertEqual(len(data['entities']),163)
        self.assertEqual(len(data['items']),1686)
