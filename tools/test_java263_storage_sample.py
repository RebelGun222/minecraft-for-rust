import copy
import unittest
from java263_storage_sample import project


PAIRS = (('coal','coal_block','coal'),('iron_ingot','iron_block','iron_ingot_from_iron_block'),('raw_iron','raw_iron_block','raw_iron'))


def fixture():
    known, recipes, components = [], {}, {}
    for unit, block, reverse in PAIRS:
        unit, block, reverse = ('minecraft:' + key for key in (unit, block, reverse))
        known.extend([unit, block])
        components[unit] = {'minecraft:max_stack_size': 64}
        components[block] = {'minecraft:max_stack_size': 64}
        recipes[block] = {'kind':'shaped', 'station':'workbench', 'shape': [[[unit] for _ in range(3)] for _ in range(3)], 'mirror':True, 'result':{'item':block,'count':1}}
        recipes[reverse] = {'kind':'shapeless', 'station':'hand_or_workbench','ingredients':[[block]],'result':{'item':unit,'count':9}}
    base = {'schema':1,'target':'26.3','items':known,'recipes':recipes,'loot':{'noise':True},'item_tags':{'noise':True}}
    return base, components


class StorageEvidence(unittest.TestCase):
    def test_exact_six_independently_validated_rules_and_nothing_executable_beyond(self):
        source, components = fixture()
        original = copy.deepcopy(source)
        result = project(source, components)
        self.assertEqual(source, original)
        self.assertEqual(set(result['recipes']), set(original['recipes']))
        self.assertEqual(result['loot'], {})
        self.assertEqual(result['item_tags'], {})
        self.assertEqual(result['recipes']['minecraft:coal']['result'], {'item':'minecraft:coal','count':9})
        self.assertTrue(all(v['remainders']=={} for v in result['recipes'].values()))

    def test_rejects_bad_version_extra_ingredient_station_and_bad_amount(self):
        for change in (lambda s: s.update(target='26.4'),
                       lambda s: s['recipes']['minecraft:coal_block']['shape'][2].__setitem__(1,['minecraft:raw_iron']),
                       lambda s: s['recipes']['minecraft:coal_block'].update(station='hand_or_workbench'),
                       lambda s: s['recipes']['minecraft:coal']['result'].update(count=8),
                       lambda s: s['recipes']['minecraft:coal'].update(ingredients=[['minecraft:coal_block'],['minecraft:raw_iron']]),
                       lambda s: s['recipes']['minecraft:coal'].update(remainders={'minecraft:coal_block':{'item':'minecraft:raw_iron','count':1}})):
            with self.subTest(change=change):
                source, components = fixture()
                change(source)
                with self.assertRaises(ValueError):
                    project(source, components)

    def test_requires_default_stack_and_remainder_evidence_in_both_directions(self):
        for key in ('minecraft:raw_iron','minecraft:raw_iron_block'):
            for change in (lambda r: r.pop('minecraft:max_stack_size'),lambda r: r.update({'minecraft:max_stack_size':8}),lambda r: r.update({'minecraft:use_remainder':{}})):
                with self.subTest(key=key,change=change):
                    source, components = fixture()
                    change(components[key])
                    with self.assertRaises(ValueError):
                        project(source, components)


if __name__ == '__main__':
    unittest.main()
