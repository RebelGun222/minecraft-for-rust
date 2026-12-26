"""Deliberate malformed *synthetic* snapshots, never native game proof."""
import copy
import json
import csv
import tempfile
import unittest
from pathlib import Path
from atomic_menu_contract264 import ContractError, validate_proofs

COLS = 'screen context order id decision source confidence label_en label_ru enabled'.split()
URL = 'https://example.org/reference'
def row(screen,context,order,id,decision='keep',confidence='original',en='-',ru='-',enabled='-'):
    return [screen,context,str(order),id,decision,URL,confidence,en,ru,enabled]
ROWS = [
    row('title','*',0,'title.play',en='Singleplayer',ru='Одиночная игра',enabled='true'),
    row('title','*','-','title.fake','remove','unknown'),
    row('solo','worlds=nonempty;list=visible',0,'solo.world.N',confidence='donor'),
    row('solo','*',1,'solo.create',en='Create New World',ru='Создать новый мир'),
    row('pause','mode=singleplayer',0,'pause.resume'),
    row('pause','mode=multiplayer',1,'pause.other_players'),
    row('pause','mode=singleplayer','-','pause.other_players','omit','unknown'),
    row('create','*',0,'create.tab.game'),
    row('create','*',1,'create.tab.world'),
    row('create','*',2,'create.tab.more'),
    row('create','tab=game',3,'create.mode'),
    row('create','tab=world',3,'create.seed',confidence='historical'),
    row('create','tab=more;feature=on',3,'create.experiment',confidence='donor'),
    row('create','*',4,'create.cancel'),
]
def ctrl(id,label='control',selected=False,i=0,enabled=True):
    return dict(id=id,label=label,enabled=enabled,selected=selected,rect=[0,i*36,100,30])
def proof(screen,ids,context=None,language='en'):
    return dict(screen=screen,language=language,frame=screen+'.png',context=context or {}, controls=[
        dict(c,rect=[0,i*36,100,30]) for i,c in enumerate(ids)])
def create(tab,extra=[]):
    return proof('create',[ctrl('create.tab.'+t,selected=t==tab) for t in ('game','world','more')]+extra+[ctrl('create.cancel')], {'feature':'on'})

# Actual earlier Windows 0386 receipt extracts, intentionally *not* new native proof.
LEGACY_0386 = json.loads('[{"screen":"create","language":"en","frame":"survival-2-menu-create-more-en.png","controls":[{"id":"create.tab.game","label":"Game","enabled":true,"selected":false,"rect":[153.30801391601562,181.94924926757812,224.33010864257812,47.585174560546875]},{"id":"create.tab.world","label":"World","enabled":true,"selected":false,"rect":[387.8349609375,181.94924926757812,224.33010864257812,47.585174560546875]},{"id":"create.tab.more","label":"More","enabled":true,"selected":true,"rect":[622.3618774414062,181.94924926757812,224.33010864257812,47.585174560546875]},{"id":"create.gamerules","label":"Game Rules","enabled":false,"selected":false,"rect":[153.30801391601562,253.3270263671875,693.3839721679688,64.57987976074219]},{"id":"create.datapacks","label":"Data Packs","enabled":false,"selected":false,"rect":[153.30801391601562,336.60107421875,693.3839721679688,64.57987976074219]},{"id":"create.commands","label":"Allow Commands","enabled":false,"selected":false,"rect":[153.30801391601562,419.8751220703125,693.3839721679688,64.57987976074219]},{"id":"create.commit","label":"Create New World","enabled":true,"selected":false,"rect":[153.30801391601562,540.5375366210938,339.89410400390625,50.98411560058594]},{"id":"create.back","label":"Cancel","enabled":true,"selected":false,"rect":[506.7978820800781,540.5375366210938,339.89410400390625,50.98411560058594]}]},{"screen":"solo","language":"en","frame":"native-survival-2-reopen1-solo.png","controls":[{"id":"solo.world.0","label":"native-survival-2","enabled":true,"selected":true,"rect":[153.30801391601562,181.94924926757812,693.3839721679688,54.383056640625]},{"id":"solo.prev","label":"Previous","enabled":false,"selected":false,"rect":[153.30801391601562,431.77142333984375,178.44439697265625,37.38835144042969]},{"id":"solo.next","label":"Next","enabled":false,"selected":false,"rect":[668.24755859375,431.77142333984375,178.44439697265625,37.38835144042969]},{"id":"solo.play","label":"Play Selected World","enabled":true,"selected":false,"rect":[153.30801391601562,477.6571350097656,339.89410400390625,50.98411560058594]},{"id":"solo.create","label":"Create New World","enabled":true,"selected":false,"rect":[506.7978820800781,477.6571350097656,339.89410400390625,50.98411560058594]},{"id":"solo.edit","label":"Edit","enabled":true,"selected":false,"rect":[153.30801391601562,540.5375366210938,163.149169921875,50.98411560058594]},{"id":"solo.delete","label":"Delete","enabled":true,"selected":false,"rect":[330.0529479980469,540.5375366210938,163.149169921875,50.98411560058594]},{"id":"solo.recreate","label":"Re-create","enabled":true,"selected":false,"rect":[506.7978820800781,540.5375366210938,163.149169921875,50.98411560058594]},{"id":"solo.back","label":"Cancel","enabled":true,"selected":false,"rect":[683.5428466796875,540.5375366210938,163.149169921875,50.98411560058594]}]},{"screen":"editworld","language":"en","frame":"survival-2-menu-edit-rename.png","controls":[{"id":"edit.name","label":"World Name","enabled":true,"selected":false,"rect":[153.30801391601562,251.62754821777344,693.3839721679688,71.37776184082031]},{"id":"edit.info","label":"Game and world data are preserved","enabled":false,"selected":false,"rect":[153.30801391601562,360.3936767578125,693.3839721679688,64.57987976074219]},{"id":"edit.save","label":"Save","enabled":true,"selected":false,"rect":[153.30801391601562,540.5375366210938,339.89410400390625,50.98411560058594]},{"id":"edit.cancel","label":"Cancel","enabled":true,"selected":false,"rect":[506.7978820800781,540.5375366210938,339.89410400390625,50.98411560058594]}]}]')

class Tests(unittest.TestCase):
    def setUp(self):
        self.d=tempfile.TemporaryDirectory()
        self.paths=[Path(self.d.name)/x for x in ('a.tsv','b.tsv')]
        self.write(ROWS)
        self.valid=proof('title',[ctrl('title.play','Singleplayer')])
    def tearDown(self):self.d.cleanup()
    def write(self,rows):
        for path,part in zip(self.paths,(rows[:len(rows)//2],rows[len(rows)//2:])):
            with path.open('w',encoding='utf-8',newline='') as f:
                w=csv.writer(f,delimiter='\t');w.writerow(COLS);w.writerows(part)
    def check(self,p,**kwargs):
        return validate_proofs(p,self.paths,**kwargs)
    def reject(self,p,**kwargs):
        with self.assertRaises(ContractError):self.check(p,**kwargs)
    def test_valid(self):
        report=self.check([self.valid,proof('solo',[ctrl('solo.world.4'),ctrl('solo.world.5'),ctrl('solo.create','Create New World')],{'worlds':'nonempty','list':'visible'}),create('game',[ctrl('create.mode')]),create('world',[ctrl('create.seed')]),create('more',[ctrl('create.experiment')])])
        self.assertFalse(report['java_parity'])
        self.assertGreater(report['confidence']['donor'],0)
        self.assertTrue(any(v['confidence']=='donor' and v['source']==URL for v in report['non_original_evidence']))
    def test_extra(self):
        self.valid['controls'].append(ctrl('title.unsourced'));self.reject([self.valid])
    def test_duplicate(self):
        self.valid['controls']*=2;self.reject([self.valid])
    def test_unlisted_screen(self):
        self.valid['screen']='surprise';self.reject([self.valid])
    def test_remove(self):
        self.valid['controls'].append(ctrl('title.fake'));self.reject([self.valid])
    def test_missing_keep(self):
        self.valid['controls']=[];self.reject([self.valid])
    def test_wrong_context(self):
        self.reject([proof('pause',[ctrl('pause.resume'),ctrl('pause.other_players')],{'mode':'singleplayer'})])
    def test_missing_context(self):
        self.reject([proof('pause',[ctrl('pause.resume')])])
    def test_wrong_tab(self):
        self.reject([create('game',[ctrl('create.seed')])])
    def test_multiple_selected_tabs(self):
        p=create('game',[ctrl('create.mode')]);p['controls'][1]['selected']=True;self.reject([p])
    def test_context_conflicts_with_tab(self):
        p=create('game',[ctrl('create.mode')]);p['context']['tab']='world';self.reject([p])
    def test_missing_feature(self):
        p=create('more',[ctrl('create.experiment')]);p['context']={};self.reject([p])
    def test_wrong_label(self):
        self.valid['language']='ru';self.reject([self.valid])
    def test_wrong_enabled(self):
        self.valid['controls'][0]['enabled']=False;self.reject([self.valid])
    def test_order(self):
        p=create('game',[ctrl('create.mode')]);p['controls'][2],p['controls'][3]=p['controls'][3],p['controls'][2];self.reject([p])
    def test_bad_rect(self):
        self.valid['controls'][0]['rect']=[0,0,-2,1];self.reject([self.valid])
    def test_unknown_world_family_member(self):
        self.reject([proof('solo',[ctrl('solo.world.whatever'),ctrl('solo.create','Create New World')],{'worlds':'nonempty','list':'visible'})])
    def test_empty_world_has_no_row(self):
        self.check([proof('solo',[ctrl('solo.create','Create New World')],{'worlds':'empty','list':'empty'})])
    def test_conflicting_contract(self):
        self.write(ROWS+[row('title','*','-','title.play','remove','unknown')]);self.reject([self.valid])
    def test_missing_source(self):
        data=copy.deepcopy(ROWS);data[0][5]='absent';self.write(data);self.reject([self.valid])
    def test_required_languages(self):
        self.reject([self.valid],required_cases=[('title',{'language':'ru'})])
        p=copy.deepcopy(self.valid);p['language']='ru';p['controls'][0]['label']='Одиночная игра'
        self.check([self.valid,p],required_cases=[('title',{'language':'en'}),('title',{'language':'ru'})])
    def test_window_clipping(self):
        self.valid['size']=[99,100];self.reject([self.valid])
    def test_missing_case(self):
        self.reject([self.valid],required_cases=[('create',{'tab':'world'})])
    def test_historical_windows_receipts_reject_the_known_wrong_controls(self):
        # Minimal independent allow-list for these old frames. Every unaffected
        # historical control is kept, so rejection specifically witnesses the
        # currently identified unwanted control, not a missing context/case.
        for p,unwanted,context in zip(LEGACY_0386,
                ('create.commands','solo.prev','edit.info'),
                ({'tab':'more'},{'worlds':'nonempty','list':'visible'},{})):
            with self.subTest(frame=p['frame']):
                p=copy.deepcopy(p)
                p['context']=context
                rows=[row(p['screen'],'*',i,c['id'],confidence='historical')
                      for i,c in enumerate(p['controls']) if c['id']!=unwanted]
                # Split requires both files nonempty; all three frames have
                # enough unaffected controls.
                self.write(rows)
                with self.assertRaisesRegex(ContractError,'unexpected/removed control '+unwanted):
                    self.check([p])
                p['controls']=[c for c in p['controls'] if c['id']!=unwanted]
                self.check([p])
    def test_no_proofs(self):
        self.reject([])
    def test_external_context(self):
        p=proof('pause',[ctrl('pause.resume')]);self.check([p],contexts=[{'mode':'singleplayer'}])
        self.reject([p],contexts=[])
if __name__=='__main__':unittest.main()
