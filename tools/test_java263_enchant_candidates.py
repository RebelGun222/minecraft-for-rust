import copy
import unittest

from java263_catalog import CatalogError
from java263_enchant_candidates import capture


def fixture():
    e1, e2 = 'minecraft:fortune', 'minecraft:sharpness'
    item, other, book = 'minecraft:wooden_pickaxe', 'minecraft:golden_axe', 'minecraft:book'
    enchantments = {
        e1: {'max_level': 3, 'supported_items': {'tag': 'minecraft:mining'}},
        e2: {'max_level': 5, 'supported_items': {'tag': 'minecraft:combat'}},
    }
    it = {'minecraft:mining': ['#minecraft:picks'], 'minecraft:picks': [item],
          'minecraft:combat': [other]}
    et = {'minecraft:random': ['#minecraft:reviewed', e1], 'minecraft:reviewed': [e2]}
    def function(op='enchant_randomly', **kw):
        base = {'options': ['#minecraft:random'], **kw}
        return {'op': 'requires_system', 'system': 'enchantment_selection', 'operation': op,
                'parameters': base, 'conditions': []}
    def entry(item, *func):
        return {'kind': 'item', 'item': item, 'functions': list(func)}
    ref = {'schema': 'atomic_loot_reference_v1', 'version': {'name':'26.3','edition':'java','protocol':777,'data_version':5023}, 'runtime_loadable': False, 'domains': {
        'containers': {'tables': {'minecraft:chests/test': {'table': {'pools': [
            {'entries': [
                {'kind': 'group', 'children': [entry(item, function()), entry(book, function())]},
                entry(other, function(only_compatible=False)),
                entry(other, function('enchant_with_levels', levels={'op': 'constant', 'value': 30})),
            ]}
        ]}}}}
    }}
    return ref, enchantments, it, et, {item, other, book}


class EnchantCandidateTest(unittest.TestCase):
    def test_expands_nested_tags_filters_equipment_and_keeps_book_exception(self):
        r = capture(*fixture())['rows']
        self.assertEqual(len(r), 4)
        self.assertEqual(r[0]['eligible'], ['minecraft:fortune'])
        self.assertEqual(r[1]['eligible'], sorted(['minecraft:fortune', 'minecraft:sharpness']))
        self.assertEqual(r[1]['eligibility_basis'], 'book_exception')
        self.assertEqual(r[2]['eligible'], r[2]['declared'])
        self.assertEqual(r[2]['eligibility_basis'], 'selector_disabled')
        self.assertIsNone(r[3]['eligible'])
        self.assertEqual(r[3]['eligibility_basis'], 'levels_algorithm_unverified')
        self.assertTrue(all(row['probability'] is None for row in r))
        self.assertEqual(len({(row['table'], row['path']) for row in r}), 4)

    def test_direct_supported_items_are_exact_ids(self):
        ref, definitions, it, et, usable = fixture()
        defense = definitions['minecraft:sharpness']
        defense['supported_items'] = {'values': ['minecraft:wooden_pickaxe']}
        picked = capture(ref, definitions, it, et, usable)['rows'][0]
        self.assertEqual(picked['eligible'], ['minecraft:fortune', 'minecraft:sharpness'])
        self.assertEqual(picked['nominal_enchantment_max'], {'minecraft:fortune': 3, 'minecraft:sharpness': 5})
        self.assertIsNone(picked['probability'])

    def test_context_or_item_transform_cannot_be_mistaken_for_direct_leaf(self):
        for mutation in [
            lambda e: e['functions'].insert(0, {'op': 'furnace_smelt'}),
            lambda e: e.update(kind='table'),
            lambda e: e.update(item='minecraft:not_in_source'),
        ]:
            ref, *rest = fixture()
            target = ref['domains']['containers']['tables']['minecraft:chests/test']['table']['pools'][0]['entries'][0]['children'][0]
            mutation(target)
            with self.assertRaisesRegex(CatalogError, 'direct|unknown|transform'):
                capture(ref, *rest)

    def test_unresolved_tag_cycle_and_gap_fail_closed(self):
        for data in ({'minecraft:random': ['#minecraft:random']}, {'minecraft:random': ['minecraft:unknown']}):
            ref, en, it, _, usable = fixture()
            with self.assertRaisesRegex(CatalogError, 'cycle|unknown'):
                capture(ref, en, it, data, usable)
        ref, en, it, et, usable = fixture()
        del it['minecraft:mining']
        with self.assertRaisesRegex(CatalogError, 'unknown'):
            capture(ref, en, it, et, usable)

    def test_version_gate_and_empty_unsupported_options(self):
        ref, *rest = fixture()
        changed = copy.deepcopy(ref)
        changed['version']['name'] = '26.4'
        with self.assertRaisesRegex(CatalogError, 'version'):
            capture(changed, *rest)
        chosen = ref['domains']['containers']['tables']['minecraft:chests/test']['table']['pools'][0]['entries'][1]
        chosen['functions'][0]['parameters']['options'] = []
        with self.assertRaisesRegex(CatalogError, 'options'):
            capture(ref, *rest)
