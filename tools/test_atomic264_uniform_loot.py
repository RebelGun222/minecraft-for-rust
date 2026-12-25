"""Checked-in source compiler contract tests for the separate V2 sidecar."""
import importlib.util
import hashlib,json,unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location("loot_compile_v2",ROOT/"tools/loot-uniform264/compile.py")
v2=importlib.util.module_from_spec(spec);spec.loader.exec_module(v2)
class UniformV2(unittest.TestCase):
    def test_strict_number_provider(self):
        for bad in [True,1.0,-1,256,{"type":"minecraft:uniform","min":1,"max":0},
                    {"type":"minecraft:uniform","min":0,"max":1,"extra":2},
                    {"type":"minecraft:binomial","n":4,"p":0.5},
                    {"type":"minecraft:uniform","min":{"type":"minecraft:constant","value":2},"max":8}]:
            with self.subTest(bad=bad), self.assertRaises(v2.Denied): v2.provider(bad)
        self.assertEqual(v2.provider({"type":"minecraft:uniform","min":0,"max":255}),{"op":"uniform","min":0,"max":255})
    def test_reject_unknown_context_or_modifier_whole(self):
        id="minecraft:chests/test"
        base={"type":"minecraft:chest","random_sequence":id,"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:coal"}]}]}
        items={"minecraft:coal":64}
        self.assertEqual(len(v2.program(base,id,None,{},items)["pools"]),1)
        for extra in [{"condition":{"type":"minecraft:killed_by_player"}},
                      {"modifier":{"type":"minecraft:set_count","count":1,"add":True}},
                      {"modifier":{"type":"minecraft:enchant_randomly"}},
                      {"quality":1},{"weight":0},{"name":"minecraft:missing"}]:
            bad=json.loads(json.dumps(base));bad["pools"][0]["entries"][0].update(extra)
            with self.subTest(bad=extra), self.assertRaises(v2.Denied):v2.program(bad,id,None,{},items)
    def test_exact_fingerprint_and_nonoverlap(self):
        a=ROOT/"atomic-client/assets"
        v1=json.loads((a/"loot-programs-26.4.json").read_bytes());keys={r[0] for r in v1["rows"]}
        self.assertEqual(len(keys),1039)
        raw=(a/"loot-uniform-v2-26.4.json").read_bytes()
        self.assertEqual(hashlib.sha256(raw).hexdigest(),"c739c66a73270867fb5492b8e384741b5199ed7268f0084d09ae9b77cc93430e")
        rows=json.loads(raw)["rows"];blocks={r["owner"] for r in rows if r["context"]=="block"}
        self.assertEqual(len(rows),157);self.assertEqual(len(blocks),62)
        self.assertFalse(blocks & keys)
        self.assertEqual(len(blocks | keys),1101)
        self.assertEqual(len(json.loads((ROOT/"tools/loot-uniform264/denied.json").read_bytes())["denied"]),224)
if __name__=="__main__":unittest.main()
