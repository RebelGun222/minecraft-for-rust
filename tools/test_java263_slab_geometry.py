import copy
import unittest

from java263_catalog import CatalogError, build_catalog
from test_java263_catalog import fixture as catalog_fixture
from java263_slab_geometry import build


def sample():
    block = "minecraft:synthetic_slab"
    rows = []
    geometry = {}
    blocks = [{"key": block, "properties": {"type": ["bottom", "top", "double"],
                                           "waterlogged": ["true", "false"]}}]
    for kind, a, b in [("bottom", 0.0, 0.5), ("top", 0.5, 1.0), ("double", 0.0, 1.0)]:
        for wet in ("false", "true"):
            key = f"{block}[type={kind},waterlogged={wet}]"
            rows.append({"key": key, "block": block, "properties": {"type": kind, "waterlogged": wet}})
            geometry[key] = {f: [[0., a, 0., 1., b, 1.]] for f in
                             ("collision", "selection", "occlusion", "visual")}
            geometry[key]["interaction"] = []
    return {"blocks": blocks, "block_states": rows, "state_geometry": geometry,
            "differences": [], "target": {"version": "26.3", "edition": "java",
                                          "protocol": 777, "world_version": 5023}}


class SlabGeometryTest(unittest.TestCase):
    def test_version_envelope_matches_the_production_catalog_builder(self):
        actual = build(build_catalog(*catalog_fixture()), expected_count=0)
        self.assertEqual((actual["version"], actual["states"]), ("26.3", []))

    def test_exact_states_and_modes_are_distinct(self):
        src = sample()
        actual = build(src, expected_count=1)
        self.assertEqual(actual["schema"], "atomic_slab_static_reference_v1")
        self.assertEqual((actual["blocks"], len(actual["states"])), (1, 6))
        self.assertEqual({(r["kind"], r["waterlogged"]) for r in actual["states"]},
                         {(k, w) for k in ("top", "bottom", "double") for w in (True, False)})
        self.assertEqual(actual["states"][0]["selection"], [[0., 0., 0.], [1., 0.5, 1.]])
        src["block_states"].reverse()
        self.assertEqual(build(src, expected_count=1), actual)

    def test_missing_duplicate_and_fictional_state_rejected(self):
        for mutation, error in [
            (lambda d: d["block_states"].pop(), "incomplete"),
            (lambda d: d["block_states"].append(copy.deepcopy(d["block_states"][0])), "duplicate"),
            (lambda d: d["block_states"][0]["properties"].update(waterlogged="0"), "state options"),
            (lambda d: d["block_states"][0].update(key="stone"), "canonical"),
        ]:
            with self.subTest(error=error):
                src = sample()
                mutation(src)
                with self.assertRaisesRegex(CatalogError, error):
                    build(src, expected_count=1)

    def test_differing_shape_and_source_are_not_assumed(self):
        src = sample()
        first = src["block_states"][0]["key"]
        for field in ("collision", "selection", "occlusion", "visual", "interaction"):
            edited = copy.deepcopy(src)
            edited["state_geometry"][first][field] = [[0., 0., 0., 1., 0.75, 1.]]
            with self.subTest(field=field), self.assertRaisesRegex(CatalogError, field):
                build(edited, expected_count=1)
        src["target"]["version"] = "26.4"
        with self.assertRaisesRegex(CatalogError, "version"):
            build(src, expected_count=1)
