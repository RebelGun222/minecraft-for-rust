import copy
import unittest
from java263_mineral_blocks import audit

NAMES=('coal_block','iron_block','raw_iron_block')
KEYS=['minecraft:'+k for k in NAMES]
CUBE=[[0,0,0,1,1,1]]

def fixture():
    report={'block_parameters':{},'item_parameters':{},'state_geometry':{},'block_tags':{},'differences':[]}
    rules={'schema':1,'target':'26.3','items':KEYS[:],'loot':{}}
    for key in KEYS:
        report['block_parameters'][key]={n:{'value':v,'status':'agreed_reference_not_measured'}
            for n,v in [('hardness',5),('blast_resistance',6),('default_blocked_light',15),('default_emitted_light',0)]}
        report['block_parameters'][key]['requires_tool_flag']=True
        report['item_parameters'][key]={'stack_limit':{'value':64},'max_durability':{'value':None}}
        report['state_geometry'][key]={k:copy.deepcopy(CUBE) for k in ('collision','occlusion','selection','visual')}
        report['state_geometry'][key]['interaction']=[]
        table=key.replace(':',':blocks/',1)
        rules['loot'][table]={'context':'block','functions':[],'random_sequence':'not_transferred','pools':[
            {'rolls':{'op':'constant','value':1},'bonus_rolls':{'op':'constant','value':0},
             'conditions':[{'op':'survives_explosion'}],'functions':[],
             'entries':[{'kind':'item','weight':1,'quality':0,'item':key,'conditions':[],'functions':[]}]}]}
    report['block_tags']={'minecraft:mineable/pickaxe':KEYS[:],
        'minecraft:incorrect_for_wooden_tool':['#minecraft:needs_stone_tool'],
        'minecraft:needs_stone_tool':KEYS[1:],'minecraft:incorrect_for_stone_tool':[]}
    return rules,report

class MineralBoundaries(unittest.TestCase):
    def test_projects_only_guarded_three_drops_and_expands_exact_tiers(self):
        rules,report=fixture()
        original=copy.deepcopy(rules)
        packet,facts=audit(rules,report)
        self.assertEqual(original,rules)
        self.assertEqual(len(packet['loot']),3)
        self.assertTrue(all(t['random_sequence'] is None for t in packet['loot'].values()))
        self.assertEqual(packet['recipes'],{})
        self.assertEqual([facts[k]['tier'] for k in KEYS],['wood','stone','stone'])
        self.assertTrue(all(f['hardness']==5 and f['resistance']==6 for f in facts.values()))

    def test_rejects_mismatched_version_shape_rule_tags_or_facts(self):
        for mutate in (
            lambda rules,report: rules.update(target='26.4'),
            lambda rules,report: report['state_geometry'][KEYS[0]].pop('visual'),
            lambda rules,report: report['state_geometry'][KEYS[0]].update(selection=[]),
            lambda rules,report: report['state_geometry'].update({'minecraft:coal_block[dummy=true]': {}}),
            lambda rules,report: report['block_tags']['minecraft:needs_stone_tool'].append('#minecraft:incorrect_for_wooden_tool'),
            lambda rules,report: report['block_tags']['minecraft:needs_stone_tool'].append(KEYS[0]),
            lambda rules,report: report['block_parameters'][KEYS[0]]['hardness'].update(status='no_reference'),
            lambda rules,report: rules['loot']['minecraft:blocks/iron_block']['pools'][0].update(conditions=[]),
            lambda rules,report: report['item_parameters'][KEYS[0]]['stack_limit'].update(value=16),
        ):
            with self.subTest(case=mutate):
                rules,report=fixture();mutate(rules,report)
                with self.assertRaises(ValueError):
                    audit(rules,report)

if __name__=='__main__': unittest.main()
