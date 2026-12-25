import copy,unittest
from atomic264_component_programs import compile_template,COPY_NAME,SURVIVES
KEY="minecraft:furnace"
TABLE={'type':'minecraft:block','random_sequence':'minecraft:blocks/furnace',
       'pools':[{'rolls':1,'condition':SURVIVES,'entries':[{'type':'minecraft:item','name':KEY,'modifier':COPY_NAME}]}]}
class ComponentTemplates(unittest.TestCase):
    def test_exact_self_only_template(self):
        for cond in (True,False):
            t=copy.deepcopy(TABLE)
            if not cond:del t['pools'][0]['condition']
            p=compile_template(KEY,t)
            self.assertEqual(p['entry']['kind'],{'op':'item','item':KEY,'modifiers':[{'op':'copy_custom_name'}]})
            self.assertEqual(p['test']['op'],'survives_explosion' if cond else 'always')
    def test_reject_extra_components_state_sources_and_unknown_fields(self):
        for change in (
            lambda x:x['pools'][0]['entries'][0]['modifier'].update(include=['minecraft:custom_name','minecraft:container']),
            lambda x:x['pools'][0]['entries'][0]['modifier'].update(source='tool'),
            lambda x:x['pools'][0]['entries'][0]['modifier'].update(exclude=[]),
            lambda x:x['pools'][0]['entries'][0].update(modifier=[COPY_NAME,{'type':'minecraft:copy_state','properties':['facing'],'block':KEY}]),
            lambda x:x['pools'][0].update(condition={'type':'minecraft:match_block','blocks':KEY,'state':{'lit':'true'}}),
            lambda x:x['pools'][0].update(rolls=2),
            lambda x:x['pools'][0].update(rolls=True),
            lambda x:x['pools'][0].update(condition=None),
            lambda x:x['pools'][0]['entries'][0].update(name='minecraft:chest'),
            lambda x:x.update(unknown=True),
        ):
            with self.subTest(change=change):
                t=copy.deepcopy(TABLE);change(t)
                self.assertIsNone(compile_template(KEY,t))
