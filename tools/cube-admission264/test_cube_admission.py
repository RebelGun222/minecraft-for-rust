"""Offline CI projection and optional reproducible audit with separately supplied pinned inputs."""
import copy
import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest

import cube_admission as audit

class CommittedMasonry(unittest.TestCase):
    def test_exact_factual_snapshot_agrees_with_runtime_table_without_remote_inputs(self):
        root = audit.discover_checkout()
        if root is None:
            self.skipTest('requires checked-out Atomic repository')
        canonical = (audit.HERE/'cube-admission-34.json').read_text(encoding='utf-8').encode()
        self.assertEqual(hashlib.sha256(canonical).hexdigest(),
                         '60ee09a4543fbd859075173d2a281f68926654f7e036d677f409e5271a041986')
        compact = json.loads(canonical)
        self.assertEqual(compact['fully_verified_java_visuals'],0)
        self.assertEqual(compact['reviewed_family_candidates'],34)
        self.assertEqual(audit.verify_masonry({'candidates':compact['rows'], 'family_counts':compact['family_counts']},root),34)

class AdmissionTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        checkout=os.environ.get('ATOMIC_CUBE_CHECKOUT') or audit.discover_checkout()
        sources=os.environ.get('ATOMIC_CUBE_SOURCES')
        reference=os.environ.get('ATOMIC_CUBE_MCMETA')
        if not (checkout and sources and reference):
            raise unittest.SkipTest('set ATOMIC_CUBE_CHECKOUT (outside Git), ATOMIC_CUBE_SOURCES and ATOMIC_CUBE_MCMETA for source integration tests')
        cls.checkout=Path(checkout)
        cls.baseline=Path(os.environ.get('ATOMIC_CUBE_BASELINE',cls.checkout))
        cls.sources=Path(sources)
        cls.reference=Path(reference)
        cls.report=audit.report(cls.checkout,cls.sources,cls.reference,cls.baseline)

    def test_locked_reproduction_and_scope(self):
        r=self.report
        full=audit.HERE/'cube-admission-report.json'
        if full.exists():self.assertEqual(audit.encode(r),full.read_bytes())
        snapshot=audit.compact(r)
        self.assertEqual(audit.encode(snapshot),(audit.HERE/'cube-admission-34.json').read_bytes())
        self.assertEqual(snapshot['full_report_sha256'],'47893157cb0af34612830451aa411b31d91299188494d8bce81e26969f3e32ae')
        self.assertEqual(snapshot['baseline_tree'],audit.BASELINE_TREE)
        self.assertEqual(snapshot['baseline_published_commit'],audit.BASELINE_REMOTE_COMMIT)
        self.assertEqual(snapshot['baseline_code_sha256'],audit.CHECKOUT_HASHES[audit.BASELINE_CODE])
        self.assertEqual(len(snapshot['rows']),34)
        self.assertEqual(r['version'],['26.4',778,5136,'104.0','129.0'])
        self.assertEqual(sum(r['screen'].values()),1232)
        self.assertEqual(r['screen'],audit.EXPECTED_SCREEN)
        self.assertEqual(r['mechanical_candidates'],126)
        self.assertEqual(r['reviewed_family_candidates'],34)
        self.assertEqual(r['fully_verified_java_visuals'],0)
        self.assertEqual(r['fully_verified_new_gameplay'],0)
        self.assertEqual(len(r['all_blocks']),1311)
        self.assertEqual(len({x['block_id'] for x in r['all_blocks']}),1311)

    def test_all_candidate_ids_and_visual_honesty(self):
        expected={
            'granite':(2,2),'polished_granite':(3,3),'diorite':(4,4),
            'polished_diorite':(5,5),'andesite':(6,6),'polished_andesite':(7,7),
            'polished_blackstone':(1028,26428),'polished_blackstone_bricks':(1029,26429),
            'cracked_polished_blackstone_bricks':(1030,26430),
            'tuff':(1085,27650),'polished_tuff':(1089,28061),'tuff_bricks':(1094,28473),
            'cobbled_deepslate':(1267,35893),'polished_deepslate':(1271,36304),
            'deepslate_bricks':(1279,37126),'deepslate_tiles':(1275,36715),
            'cracked_deepslate_bricks':(1284,37538),'cracked_deepslate_tiles':(1285,37539),
            'sulfur':(1099,28885),'polished_sulfur':(1104,29301),'sulfur_bricks':(1108,29712),
            'cinnabar':(1113,30124),'polished_cinnabar':(1117,30535),'cinnabar_bricks':(1121,30946),
            'calcite':(1126,31358),'polished_calcite':(1131,31772),'polished_calcite_bricks':(1135,32183),
            'bricks':(219,3832),'mud_bricks':(385,9906),'nether_bricks':(435,11481),
            'red_nether_bricks':(741,17657),'cracked_nether_bricks':(1042,27280),
            'end_stone':(447,11624),'end_stone_bricks':(728,17602),
        }
        got={x['key'].removeprefix('minecraft:'):(x['block_id'],x['default_state_id']) for x in self.report['candidates']}
        self.assertEqual(got,expected)
        for row in self.report['candidates']:
            self.assertEqual(row['state_count'],1)
            self.assertEqual(row['shape_pattern'],audit.PATTERN)
            self.assertEqual(row['item_stack'],64)
            self.assertEqual(row['loot_mode'],'self_one')
            self.assertEqual(row['min_tool'],'wooden_pickaxe')
            self.assertFalse(row['licensed_texture_approval'])
            self.assertFalse(row['live_gameplay_verification'])
            self.assertFalse(row['transform_predicate_source_or_neighbor'])

    def test_first_exclusions_and_borderline_mechanical_rows(self):
        rows={x['key'].removeprefix('minecraft:'):x for x in self.report['all_blocks']}
        for key,reason in {
            'air':'excluded_shape_channel_evidence','podzol':'excluded_stateful',
            'sand':'excluded_special_flags','bedrock':'excluded_physical',
            'white_concrete_powder':'excluded_special_flags','gold_ore':'excluded_loot',
            'glowstone':'excluded_opacity_light','white_stained_glass':'excluded_shape_channel_evidence',
            'deepslate':'excluded_stateful','oak_log':'already_present_legacy',
            'copper_block':'mechanical_only_unreviewed_family','cartography_table':'mechanical_only_unreviewed_family',
            'sponge':'mechanical_only_unreviewed_family'
        }.items():
            self.assertEqual(rows[key]['decision'],reason,key)
        self.assertTrue(rows['copper_block']['transform_predicate_source_or_neighbor'])
        self.assertEqual(rows['sand']['observed_flags']['gravity'],True)
        self.assertEqual(rows['white_stained_glass']['occludes'],False)
        self.assertEqual(rows['podzol']['state_count'],2)

    def test_99_masonry_projection_when_requested(self):
        if os.environ.get('ATOMIC_CUBE_VERIFY_MASONRY')!='1':
            self.skipTest('set ATOMIC_CUBE_VERIFY_MASONRY=1 on the 99-tree checkout')
        self.assertEqual(audit.verify_masonry(self.report,self.checkout),34)
        source=self.checkout/'atomic-client/assets/creative-masonry-26.4.json'
        altered=json.loads(source.read_text())
        altered['rows'][0]['state']+=1
        with tempfile.TemporaryDirectory() as td:
            root=Path(td); p=root/'atomic-client/assets';p.mkdir(parents=True)
            (p/'creative-masonry-26.4.json').write_text(json.dumps(altered))
            with self.assertRaisesRegex(ValueError,'projection differs'):
                audit.verify_masonry(self.report,root)

class PureAdmissionTests(unittest.TestCase):
    def test_filter_fails_closed_on_unsupported_facts(self):
        k='minecraft:test'
        base=dict(id=0,states={'[]':{'stateId':0}},solid=True,occludes=True,
                  lightBlock=15,friction=.6,hardness=1.5,correspondingItem=k)
        records={k:base}; items={k:[k,64,0,None]}; patterns=[audit.PATTERN.copy()]
        props=[[1.5,6,.6,True,k,False]]
        loot={'tables':{'minecraft:blocks/test':{'mode':'self_one'}}}
        row=[k,0,0,[]]
        def decide(records=records,items=items,patterns=patterns,props=props,loot=loot):
            return audit.screen(k,row,records,items,patterns,props,loot)
        self.assertEqual(decide(),'passed')
        for field,value,why in [('gravity',True,'special_flags'),('occludes',False,'opacity_light'),
                                ('lightEmission',1,'opacity_light'),('blockEntity','minecraft:test','special_flags'),
                                ('hardness',0,'physical'),('fluid',True,'special_flags')]:
            changed=copy.deepcopy(records);changed[k][field]=value
            self.assertEqual(decide(records=changed),why)
        self.assertEqual(decide(patterns=[[1,1,0,0,0,3]]),'shape_channel_evidence')
        self.assertEqual(decide(items={k:[k,16,0,None]}),'item')
        self.assertEqual(decide(loot={'tables':{'minecraft:blocks/test':{'mode':None}}}),'loot')

    def test_hash_refuses_modified_bytes(self):
        with tempfile.TemporaryDirectory() as td:
            p=Path(td)/'source'
            p.write_bytes(b'verified')
            h=hashlib.sha256(b'verified').hexdigest()
            self.assertEqual(audit.check_sha(p,h),h)
            p.write_bytes(b'modified')
            with self.assertRaisesRegex(ValueError,'source hash mismatch'):
                audit.check_sha(p,h)
if __name__=='__main__':unittest.main()
