"""Offline tests with synthetic metadata and observations, not Mojang data."""
import hashlib
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import verify


def synthetic_pin(name, doc):
    raw = json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode()
    return verify.Pin(name, "https://example.invalid/" + name,
                      hashlib.sha1(raw).hexdigest(), len(raw)), raw


def fixture():
    ru, ru_raw = synthetic_pin("ru_ru.json", {"menu.example": "Пример...",
                                              "icon.example": "Подсказка"})
    index, index_raw = synthetic_pin("36.json", {"objects": {
        "minecraft/lang/ru_ru.json": {"hash": ru.sha1, "size": ru.size},
        "unrequested": {"hash": "x", "size": 42}}})
    version, version_raw = synthetic_pin("26.4.json", {
        "id": "26.4", "type": "release",
        "assetIndex": {"id": "36", "url": index.url, "sha1": index.sha1, "size": index.size}})
    pins = (version, index, ru)
    return pins, dict(zip(pins, (version_raw, index_raw, ru_raw)))


class Tests(unittest.TestCase):
    def test_exact_size_and_hash_of_every_object(self):
        pins, payloads = fixture()
        self.assertEqual(verify.verify_bundle(payloads.__getitem__, pins)["menu.example"], "Пример...")
        for pin in pins:
            for tamper in (payloads[pin] + b"x", b"x" + payloads[pin][1:]):
                corrupt = dict(payloads)
                corrupt[pin] = tamper
                with self.assertRaises(verify.ValidationError):
                    verify.verify_bundle(corrupt.__getitem__, pins)

    def test_read_cache_only_and_bound_unknown_source(self):
        pins, payloads = fixture()
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for pin, raw in payloads.items():
                (root / pin.filename).write_bytes(raw)
            with patch("verify.fetch_online", side_effect=AssertionError("network called")):
                result = verify.verify_bundle(
                    lambda pin: verify.read_bounded(root / pin.filename, pin.size), pins)
                self.assertEqual(result["icon.example"], "Подсказка")
        with self.assertRaises(verify.ValidationError):
            verify.fetch_online(pins[0])  # even a well-formed unallowlisted pin is refused
        with self.assertRaises(verify.ValidationError):
            verify.NoRedirect().redirect_request(None, None, 302, "", {}, "https://example.invalid")

    def test_valid_digest_cannot_hide_wrong_dependency_pointer(self):
        pins, payloads = fixture()
        version, index, ru = pins
        doc = json.loads(payloads[version])
        doc["assetIndex"]["url"] = "https://example.invalid/wrong.json"
        bad, raw = synthetic_pin("26.4.json", doc)
        payloads[bad] = raw
        seen = []
        def read(pin):
            seen.append(pin)
            return payloads[pin]
        with self.assertRaises(verify.ValidationError):
            verify.verify_bundle(read, (bad, index, ru))
        self.assertEqual(seen, [bad])
        # Index with a valid new digest but wrong RU pointer is also rejected
        # before the RU read.
        doc = json.loads(payloads[index])
        doc["objects"]["minecraft/lang/ru_ru.json"]["size"] += 1
        bad_index, raw_index = synthetic_pin("36.json", doc)
        payloads[bad_index] = raw_index
        vdoc = json.loads(payloads[version])
        vdoc["assetIndex"].update(url=bad_index.url, sha1=bad_index.sha1, size=bad_index.size)
        vpin, vraw = synthetic_pin("26.4.json", vdoc)
        payloads[vpin] = vraw
        seen.clear()
        with self.assertRaises(verify.ValidationError):
            verify.verify_bundle(read, (vpin, bad_index, ru))
        self.assertEqual(seen, [vpin, bad_index])

    def test_receipt_label_is_not_icon_tooltip_and_english_is_ignored(self):
        mapping = {("one", "label"): "menu.example", ("icon", "tooltip"): "icon.example"}
        pins, payloads = fixture()
        lang = verify.verify_bundle(payloads.__getitem__, pins)
        def frame(language, controls):
            return verify.PREFIX + json.dumps({"language": language, "controls": controls})
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "events.log"
            p.write_text("\n".join([
                frame("en", [{"id": "one", "label": "wrong"}]),
                frame("ru", [{"id": "one", "label": "Пример..."},
                             {"id": "icon", "label": "Подсказка"}]),
                verify.PREFIX + '{"language": "ru",'
            ]), encoding="utf8")
            report = verify.compare(mapping, lang, verify.observed_receipts(p, mapping))
            self.assertEqual((report["matched"], report["unobserved"], report["mismatch"]), (1, 1, 0))
            with p.open("a", encoding="utf8") as f:
                f.write("\n" + frame("ru", [{"id": "one", "label": "Пример…"},
                                            {"id": "icon", "tooltip": "Подсказка"}]))
            report = verify.compare(mapping, lang, verify.observed_receipts(p, mapping))
            self.assertEqual((report["matched"], report["unobserved"], report["mismatch"]), (1, 0, 1))
            self.assertNotIn("Пример", json.dumps(report, ensure_ascii=False))

    def test_saved_native_json_receipt_requires_actual_tooltip_field(self):
        mapping = {("one", "label"): "menu.example", ("one", "tooltip"): "icon.example"}
        frames = [{"language": "ru", "controls": [{"id": "one", "label": "Пример..."}]}]
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "menu-outcomes.json"
            for payload in (frames, {"frames": frames, "unrelated": "not shown"}):
                path.write_text(json.dumps(payload), encoding="utf8")
                self.assertEqual(verify.observed_receipt_json(path, mapping),
                                 {("one", "label"): {"Пример..."}})

    def test_observed_tsv_value_exactness_and_missing_source_key(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "labels.tsv"
            path.write_text("id\tfield\tvalue\none\tlabel\tПример...\n",
                            encoding="utf8")
            mapping = {("one", "label"): "menu.example", ("two", "tooltip"): "missing"}
            report = verify.compare(mapping, {"menu.example": "Пример..."},
                                    verify.observed_tsv(path, mapping))
            self.assertEqual((report["matched"], report["missing_source_key"]), (1, 1))
            path.write_text("id\tfield\ttranslation_key\none\tlabel\tmenu.example\none\tlabel\tmenu.other\n",
                            encoding="utf8")
            with self.assertRaises(verify.ValidationError):
                verify.load_map(path)

if __name__ == "__main__":
    unittest.main()
