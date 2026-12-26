"""Synthetic unit fixtures to reject malformed receipts/stale pictures.

No fixture or image constructed here is native evidence. The real native
driver must read the game's post-present stdout and unmodified OS PNGs.
"""
import copy
import importlib.util
import json
from pathlib import Path
import unittest
from PIL import Image, ImageDraw
from atomic_menu_receipts import PREFIX, latest, read_menus

path=Path(__file__).with_name('atomic-menu-hover264.py')
spec=importlib.util.spec_from_file_location('icon_hover',path)
hover=importlib.util.module_from_spec(spec);spec.loader.exec_module(hover)


def frame():
    return {'screen':'title','language':'ru','focus':None,'controls':[
        {'id':'title.friends','label':'Друзья','enabled':False,'presentation':'icon','rect':[100.,50.,30.,30.],
         'detail':'','tooltip':'Друзья','tooltip_detail':'Недоступно в этой сборке',
         'tooltip_rect':[136.,40.,170.,50.],'tooltip_trigger':'hover'},
        {'id':'title.language','label':'Смена языка','enabled':True,'presentation':'icon','rect':[134.,50.,30.,30.]},
        {'id':'title.settings','label':'Настройки...','enabled':True,'rect':[100.,120.,200.,30.]},
    ]}


def raw(doc):return PREFIX+json.dumps(doc,ensure_ascii=False)+'\n'


class ReceiptTests(unittest.TestCase):
    def test_actual_shape_separate_label_note(self):
        m=latest(raw(frame()));c=m.control('title.friends')
        self.assertEqual(c.tooltip,'Друзья')
        self.assertEqual(c.tooltip_detail,'Недоступно в этой сборке')
        self.assertEqual(c.tooltip_rect,(136.,40.,170.,50.))
        self.assertEqual(c.tooltip_trigger,'hover')
        self.assertNotIn('tooltip',m.control('title.language').record())
    def test_absent_and_older_receipt_both_accepted(self):
        old=frame()
        for c in old['controls']:
            for k in ('presentation','tooltip','tooltip_detail','tooltip_rect','tooltip_trigger'):
                c.pop(k,None)
        old.pop('focus')
        m=latest(raw(old));self.assertIsNone(m.control('title.friends').tooltip)
        shown=frame();gone=copy.deepcopy(shown)
        for k in ('tooltip','tooltip_detail','tooltip_rect','tooltip_trigger'):gone['controls'][0].pop(k)
        hist=list(read_menus(raw(shown)+raw(gone)))
        self.assertGreater(hist[-1].offset,hist[0].offset)
        self.assertIsNone(hist[-1].control('title.friends').tooltip)
    def test_missing_note_wrong_exact_label_and_partial_rect_rejected(self):
        for k,v in [('tooltip_detail',None),('tooltip','Друзья · Недоступно'),('tooltip_rect',[136.,40.,0.,50.]),('tooltip_trigger','fake')]:
            bad=frame();bad['controls'][0][k]=v
            with self.assertRaises(AssertionError):latest(raw(bad))
    def test_two_tips_and_non_icon_rejected(self):
        bad=frame();bad['controls'][1].update(tooltip='Смена языка',tooltip_trigger='hover',tooltip_rect=[200.,40.,200.,30.])
        with self.assertRaises(AssertionError):latest(raw(bad))
        bad=frame();bad['controls'][0]['presentation']='text'
        with self.assertRaises(AssertionError):latest(raw(bad))
    def test_disabled_focus_rejected_enabled_focus_requires_exact_target(self):
        bad=frame();bad['focus']='title.friends';bad['controls'][0]['tooltip_trigger']='focus'
        with self.assertRaises(AssertionError):latest(raw(bad))
        f=frame()
        for k in ('tooltip','tooltip_detail','tooltip_rect','tooltip_trigger'):f['controls'][0].pop(k)
        f['controls'][1].update(tooltip='Смена языка',tooltip_trigger='focus',tooltip_rect=[200.,40.,200.,30.])
        with self.assertRaises(AssertionError):latest(raw(f))
        f['focus']='title.language'
        self.assertEqual(latest(raw(f)).focus,'title.language')


class PixelTests(unittest.TestCase):
    size=(480,340);icon=(100.,110.,30.,30.);tip=(138.,100.,160.,50.)
    def fixture(self, note=True):
        # Plain synthetic color fixture only, never output as a native frame.
        away=Image.new('RGB',self.size,(61,75,99));d=ImageDraw.Draw(away)
        d.rectangle((100,110,129,139),fill=(45,42,53),outline=(105,98,112))
        d.rectangle((109,119,112,130),fill=(188,180,201))
        d.rectangle((118,119,121,130),fill=(188,180,201))
        shown=away.copy();d=ImageDraw.Draw(shown)
        d.rectangle((138,100,297,149),fill=(20,17,27),outline=(105,98,112))
        for x in range(194,242,5):
            d.rectangle((x,110,x+2,117),fill=(244,240,250))
        if note:
            for x in range(163,270,5):
                d.rectangle((x,133,x+2,140),fill=(188,180,201))
        return shown,away
    def check(self,shown,away,note=True):
        return hover.pixel_pair(shown,away,self.icon,self.tip,note,self.size)['checks']
    def test_all_seven_criteria_for_distinct_synthetic_fixture(self):
        shown,away=self.fixture()
        checks=self.check(shown,away)
        self.assertEqual(len(checks),7)
        self.assertTrue(all(checks.values()),checks)
    def test_stale_same_popup_not_accepted_as_away(self):
        shown,away=self.fixture()
        self.assertFalse(self.check(shown,shown)['away_popup_pixels_disappear'])
    def test_missing_glyphs_or_note_rejected(self):
        shown,away=self.fixture()
        ImageDraw.Draw(shown).rectangle((142,105,293,124),fill=(20,17,27))
        self.assertFalse(self.check(shown,away)['primary_visible_glyphs'])
        shown,away=self.fixture(False)
        self.assertFalse(self.check(shown,away)['separate_disabled_note_if_applicable'])
        self.assertTrue(self.check(shown,away,False)['separate_disabled_note_if_applicable'])
    def test_missing_outline_or_blank_icon_rejected(self):
        shown,away=self.fixture()
        d=ImageDraw.Draw(shown)
        d.rectangle((138,100,297,149),outline=(20,17,27))
        self.assertFalse(self.check(shown,away)['visible_popup_outline'])
        ImageDraw.Draw(shown).rectangle((103,113,126,136),fill=(45,42,53))
        self.assertFalse(self.check(shown,away)['square_icon_and_disjoint_popup_visible'])
    def test_each_missing_side_and_matching_away_rejected(self):
        for line in ((138,100,297,100),(138,149,297,149),
                     (138,100,138,149),(297,100,297,149)):
            shown,away=self.fixture()
            ImageDraw.Draw(shown).line(line,fill=(20,17,27))
            self.assertFalse(self.check(shown,away)['visible_popup_outline'],line)
        shown,away=self.fixture()
        ImageDraw.Draw(away).rectangle((295,100,297,149),fill=(20,17,27))
        ImageDraw.Draw(away).line((297,100,297,149),fill=(105,98,112))
        self.assertFalse(self.check(shown,away)['visible_popup_outline'])
    def test_clipped_or_overlapping_geometry_not_accepted(self):
        shown,away=self.fixture()
        for tip in [(120.,110.,160.,50.),(440.,100.,160.,50.)]:
            with self.assertRaises(AssertionError):hover.pixel_pair(shown,away,self.icon,tip,True,self.size)

if __name__=='__main__':unittest.main()
