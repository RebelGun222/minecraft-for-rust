"""Tests of ledger mechanics only; fabricated dictionaries do not become GUI evidence."""
import csv
from pathlib import Path
import tempfile
import unittest

import generate as gen


class LedgerMechanics(unittest.TestCase):
    def test_exact_context_and_numeric_families(self):
        self.assertTrue(gen.matches({"origin":"pause","offset":"2"}, {"offset":2,"origin":"pause","network":"offline"}))
        self.assertFalse(gen.matches({"origin":"pause","offset":"2"}, {"offset":0,"origin":"pause"}))
        self.assertFalse(gen.matches({"list":"visible"}, {"list":"empty"}))
        self.assertTrue(gen.member("creative.item.N", "creative.item.0"))
        self.assertTrue(gen.member("creative.item.N", "creative.item.33"))
        for value in ("creative.item.01","creative.item.1.extra","creative.item.foo","creative.item.-1"):
            self.assertFalse(gen.member("creative.item.N", value))

    def test_fact_requires_exact_type_and_missing_not_success(self):
        self.assertTrue(gen.fact_is(4, 4))
        self.assertFalse(gen.fact_is(True, 1))
        self.assertFalse(gen.fact_is(True, "positive"))
        self.assertFalse(gen.fact_is(gen.MISSING, "present"))
        self.assertFalse(gen.fact_is([], "present"))
        self.assertTrue(gen.fact_is([0,1,1,0], [0,1,1,0]))

    def test_proof_does_not_leak_between_contexts_or_invent_file(self):
        proof={"runs":["some"],"frames":["route.png"],"facts":{"menu.result":True},
               "context":{"origin":"title","offset":"0"}}
        archives={"some":{"names":{"route.png"},"reports":{"menu":{"result":True}}}}
        for ctx in ("origin=pause;offset=0","origin=title;offset=2","origin=title","*"):
            self.assertEqual(gen.proofs_for({"context":ctx},{"proofs":[proof]},archives),([],[]))
        self.assertEqual(len(gen.proofs_for({"context":"origin=title;offset=0"},{"proofs":[proof]},archives)[0]), 1)
        archives["some"]["names"].clear()
        good,bad=gen.proofs_for({"context":"origin=title;offset=0"},{"proofs":[proof]},archives)
        self.assertFalse(good)
        self.assertIn("some:route.png",bad)

    def test_logical_slot_and_icon_are_not_visible_localized_labels(self):
        row={"label_en":"Friends","label_ru":"Друзья"}
        frame={"lang":"ru"}
        hits=[(frame,{"label":"Друзья"})]
        self.assertIn("tooltip_unobserved",gen.label_observation(row,hits,{"field":"tooltip"}))
        self.assertIn("metadata_only",gen.label_observation(row,[(frame,{"kind":"logical_slot","label":"Equipment slots"})],None))
        self.assertEqual(gen.label_observation(row,hits,{"field":"label"}), "ru:match=1")

    def test_unsigned_or_modified_archive_rejected_before_parse(self):
        with tempfile.TemporaryDirectory() as temp:
            p=Path(temp)/"a.zip"
            p.write_bytes(b"not an archive")
            with self.assertRaisesRegex(ValueError,"hash mismatch"):
                gen.archive_data("test",{"file":"a.zip","sha256":"0"*64},Path(temp))

    def test_preserves_every_source_context_and_explicit_unknown(self):
        m,original=gen.read_manifest()
        generated=gen.read_tsv(gen.DOCS/"verification264.tsv")
        keys=lambda rows:{(x["screen"],x["context"],x["id"],x["decision"],x["order"]) for x in rows}
        self.assertEqual(keys(original),keys(generated))
        self.assertEqual(len(generated),571)
        self.assertEqual(len(gen.identity(generated)),310)
        self.assertEqual(len(m["screens"]),19)
        self.assertEqual(len(m["actions"]),87)
        self.assertEqual(len({r["id"] for r in generated if r["id"].startswith("bindings.key.") and r["decision"]=="keep"}),18)
        for r in generated:
            if r["decision"]!="keep" or r["expected_enabled"]=="false":
                self.assertNotIn(r["action_status"],("native_action","native_sampled"))
            if r["action_status"].startswith("native"):
                self.assertEqual(r["visibility"],"present")
                self.assertNotEqual(r["native_action_evidence"],"-")
                self.assertNotEqual(r["native_action_os"],"-")
            if r["locale_field"]=="tooltip":
                self.assertIn("tooltip_unobserved",r["label_comparison"])
        furnace=next(r for r in generated if r["id"]=="furnace.input")
        self.assertEqual(furnace["action_status"],"native_sampled")
        self.assertEqual(furnace["native_action_os"],"Linux")
        self.assertIn("armor117L:RAW:",furnace["actual_rects"])
        self.assertNotIn(":PNG:",furnace["actual_rects"])
        self.assertEqual(next(r for r in generated if r["id"]=="furnace.bag.N")["action_status"],"static_only")
        offsets=[r for r in generated if r["screen"]=="bindings" and "offset=8" in r["context"] and r["decision"]=="keep"]
        self.assertTrue(offsets)
        self.assertTrue(all(r["visibility"]=="unobserved_context" for r in offsets))

if __name__=="__main__":
    unittest.main()
