"""Synthetic unit fixtures test rejection and comparator semantics only."""
from copy import deepcopy
import json
from pathlib import Path
import struct
import tempfile
import unittest
import zipfile

import compare as c


def receipt(screen="workbench", language="ru"):
    return {"screen":screen,"language":language,"context":{"mode":"survival","origin":"world"},
            "size":[1000.0,680.0],"controls":[
                {"id":screen+".hot.0","label":"Hotbar slots","rect":[10,20,48,48],
                 "enabled":True,"selected":False,"detail":"","kind":"logical_slot"},
                {"id":screen+".output","label":"Result","rect":[150,30,48,48],
                 "enabled":True,"selected":False,"detail":"","kind":"logical_slot"}]}


class CompareTests(unittest.TestCase):
    def test_exact_fields_and_control_order(self):
        a=receipt()
        for field,value in (("label","Other"),("rect",[10.001,20,48,48]),("enabled",False),
                            ("selected",True),("presentation","icon"),("detail","changed"),
                            ("kind","different")):
            b=deepcopy(a)
            b["controls"][0][field]=value
            self.assertTrue(c.differences(a,b),field)
        b=deepcopy(a);b["controls"].reverse()
        self.assertTrue(c.differences(a,b))
        b=deepcopy(a);b["context"]["mode"]="creative"
        self.assertTrue(c.differences(a,b))
        self.assertTrue(c.differences(True,1))
        self.assertFalse(c.differences(a,deepcopy(a)))

    def test_missing_screen_and_changed_fields_not_green(self):
        left={"workbench#0":receipt(),"furnace#0":receipt("furnace")}
        right=deepcopy(left)
        self.assertTrue(c.compare_pair(left,right,("workbench","furnace"))["equal"])
        del right["furnace#0"]
        result=c.compare_pair(left,right,("workbench","furnace"))
        self.assertFalse(result["equal"])
        self.assertEqual(result["only_linux"],["furnace#0"])
        self.assertEqual(result["required_screens_missing"]["Windows"],["furnace"])
        self.assertFalse(c.compare_pair({}, {})["equal"])

    def test_raw_not_promoted_to_png_and_preserves_repeated_observations(self):
        with tempfile.TemporaryDirectory() as tmp:
            path=Path(tmp)/"raw.zip"
            r=receipt()
            r2=receipt(language="en")
            def write(rows):
                with zipfile.ZipFile(path,"w") as z:
                    z.writestr("container-receipts.json",json.dumps({"observed_render_receipts":rows,"frames":[]}))
            write([r,r2,receipt("furnace")])
            actual=c.raw_armor_receipts(path)
            self.assertEqual(list(actual),["workbench#0","workbench#1","furnace#0"])
            self.assertEqual(actual["workbench#1"]["language"],"en")
            self.assertEqual(c.stats(actual)["control_instances"],6)
            self.assertEqual(c.stats(actual)["literal_screen_id_pairs"],4)
            r["frame"]="invented.png";write([r])
            with self.assertRaisesRegex(ValueError,"RAW receipt"):
                c.raw_armor_receipts(path)

    def test_png_receipt_requires_actual_member_and_matching_dimensions(self):
        with tempfile.TemporaryDirectory() as tmp:
            path=Path(tmp)/"test.zip"
            # Minimal PNG signature and IHDR prefix to exercise structural
            # validation; it is not an actual rendered frame or evidence.
            with zipfile.ZipFile(path,"w") as z:
                z.writestr("test.png",c.PNG+b"\x00\x00\x00\rIHDR"+struct.pack(">II",1000,680))
            with zipfile.ZipFile(path) as z:
                c.validate_png(z,"test.png",[1000,680])
                with self.assertRaisesRegex(ValueError,"dimensions disagree"):
                    c.validate_png(z,"test.png",[999,680])
                with self.assertRaises(KeyError):
                    c.validate_png(z,"missing.png",[1000,680])

    def test_duplicate_literal_and_json_keys_reject(self):
        r=receipt()
        r["controls"].append(deepcopy(r["controls"][0]))
        with self.assertRaisesRegex(ValueError,"duplicate literal"):
            c.validate_receipt(r)
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp)/"dup.zip"
            with zipfile.ZipFile(p,"w") as z:
                z.writestr("bad.json",'{"a":1,"a":2}')
            with zipfile.ZipFile(p) as z:
                with self.assertRaisesRegex(ValueError,"duplicate JSON"):
                    c.read_json(z,"bad.json")

    def test_actual_geometry_group_count_does_not_inflate_identity(self):
        g=c.describe_slots(receipt())
        self.assertEqual(g["workbench.hot.N"]["count"],1)
        self.assertEqual(g["workbench.hot.N"]["labels"],["Hotbar slots"])
        self.assertEqual(g["workbench.hot.N"]["members"][0]["rect"],[10,20,48,48])

if __name__=="__main__":
    unittest.main()
