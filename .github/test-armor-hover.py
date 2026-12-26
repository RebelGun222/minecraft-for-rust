"""Unit tests for the native pixel acceptance gate, plus optional raw-PNG replay.

ATOMIC_ARMOR_HOVER_REF and ATOMIC_ARMOR_HOVER_FAIL may point to the independent
0386 successful and bc55 failed Windows artifact ZIPs respectively. Replay does
not send input or claim to be a freshly executed OS-native scenario.
"""
from pathlib import Path
from contextlib import contextmanager
import io
import os
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

from PIL import Image
from atomic_armor_hover import ArmorHoverWitness, armor_hover, pointer_is_ready


class HoverAcceptance(unittest.TestCase):
    def setUp(self):
        self.witness = ArmorHoverWitness(1000, 680)
        self.slots = ('head', 'chest', 'legs', 'feet', 'mouse-out')

    def record(self, slot, sha='new', glyphs=315, background=.6, gutter=0):
        return {'glyph_pixels': glyphs, 'background_fraction': background,
                'old_gutter_glyph_pixels': gutter, 'glyph_sha256': sha,
                'slot_backgrounds': {
                    k: {'hovered_fraction': float(k == slot),
                        'idle_fraction': float(k != slot)} for k in self.slots}}

    def test_presented_slot_not_just_some_text(self):
        stale = self.record('legs', 'legs-sha', 364)
        self.assertFalse(self.witness.matches(stale, 'feet', {'legs-sha'}))
        self.assertFalse(self.witness.matches(stale, 'feet', set()))
        self.assertFalse(self.witness.matches(self.record('feet', 'legs-sha'), 'feet', {'legs-sha'}))
        self.assertTrue(self.witness.matches(self.record('feet', 'feet-sha', 325), 'feet', {'legs-sha'}))

    def test_exclusive_highlight_required(self):
        mixed = self.record('feet')
        mixed['slot_backgrounds']['legs'] = {'hovered_fraction': 1., 'idle_fraction': 0.}
        self.assertFalse(self.witness.matches(mixed, 'feet', set()))
        hidden = self.record('feet')
        hidden['slot_backgrounds']['feet'] = {'hovered_fraction': .0, 'idle_fraction': .0}
        self.assertFalse(self.witness.matches(hidden, 'feet', set()))
        self.assertFalse(self.witness.matches(self.record('feet', gutter=1), 'feet', set()))
        self.assertFalse(self.witness.matches(self.record('feet', glyphs=0), 'feet', set()))

    def test_mouse_out_needs_cleared_strip_and_actual_bag_highlight(self):
        self.assertFalse(self.witness.matches(self.record('feet'), 'mouse-out', set()))
        self.assertFalse(self.witness.matches(self.record('mouse-out'), 'mouse-out', set()))
        self.assertFalse(self.witness.matches(self.record('legs', glyphs=0, background=0), 'mouse-out', set()))
        self.assertTrue(self.witness.matches(self.record('mouse-out', glyphs=0, background=0), 'mouse-out', set()))

    def test_cursor_and_released_buttons(self):
        self.assertTrue(pointer_is_ready({'client':[85,94],'buttons':0,'safe':True}, (85,94)))
        self.assertFalse(pointer_is_ready({'client':[85,94],'buttons':1,'safe':True}, (85,94)))
        self.assertFalse(pointer_is_ready({'client':[85,94],'buttons':0,'safe':False}, (85,94)))
        self.assertFalse(pointer_is_ready({'client':[84,94],'buttons':0,'safe':True}, (85,94)))

    def open_record(self, archive, name):
        with Image.open(io.BytesIO(archive.read('survival-2-empty-hover-'+name+'.png'))) as image:
            self.assertEqual(image.size, (1000, 680))
            return self.witness.observe(image.convert('RGB'))

    @unittest.skipUnless(os.getenv('ATOMIC_ARMOR_HOVER_REF'), 'independent actual native ZIP not supplied')
    def test_independent_success_raw_frames_in_both_languages(self):
        with ZipFile(Path(os.environ['ATOMIC_ARMOR_HOVER_REF'])) as archive:
            digests={}
            for locale in ('ru','en'):
                previous=set()
                for slot in self.slots:
                    frame=self.open_record(archive, locale+'-'+slot)
                    self.assertTrue(self.witness.matches(frame, slot, previous), (locale, slot, frame))
                    if slot!='mouse-out':
                        previous.add(frame['glyph_sha256'])
                        digests[locale,slot]=frame['glyph_sha256']
            for slot in self.slots[:-1]:
                self.assertNotEqual(digests['ru',slot],digests['en',slot])

    @unittest.skipUnless(os.getenv('ATOMIC_ARMOR_HOVER_FAIL'), 'failed actual native ZIP not supplied')
    def test_exact_failure_replay_rejects_stale_legs_and_delayed_no_hover(self):
        with ZipFile(Path(os.environ['ATOMIC_ARMOR_HOVER_FAIL'])) as archive:
            legs=self.open_record(archive,'ru-legs')
            feet_stale=self.open_record(archive,'ru-feet')
            delayed=self.open_record(archive,'ru-mouse-out')
            clear=self.open_record(archive,'ru-mouse-out-retry1')
            self.assertEqual(legs['glyph_sha256'], feet_stale['glyph_sha256'])
            self.assertEqual(364, feet_stale['glyph_pixels'])
            self.assertFalse(self.witness.matches(feet_stale,'feet',{legs['glyph_sha256']}))
            # The next *unchanged* original artifact is demonstrably a late
            # Feet rendering, not a successful mouse-out photograph. Native
            # polling must capture it while the physical mouse is still Feet.
            self.assertEqual(325, delayed['glyph_pixels'])
            self.assertTrue(self.witness.matches(delayed,'feet',{legs['glyph_sha256']}))
            self.assertFalse(self.witness.matches(delayed,'mouse-out',set()))
            self.assertTrue(self.witness.matches(clear,'mouse-out',set()))


    @unittest.skipUnless(os.getenv('ATOMIC_ARMOR_HOVER_FAIL'), 'failed actual native ZIP not supplied')
    def test_polling_replays_late_frames_without_advancing_physical_target(self):
        # Mock only the OS I/O boundary for this unit test. Frames come from the
        # raw failure archive and preserve their original filenames here.
        from types import SimpleNamespace
        requests = []
        points = []
        captures = [
            'ru-head','ru-chest','ru-legs','ru-feet','ru-mouse-out',
            'ru-mouse-out','ru-mouse-out-retry1',
        ]
        with tempfile.TemporaryDirectory() as td, ZipFile(os.environ['ATOMIC_ARMOR_HOVER_FAIL']) as archive:
            class ReplayNav:
                menu = SimpleNamespace(bounds=lambda:(1000,680))
                def log(self):return 'Atomic world view presented: mode=survival language=ru fov=70 menu_scale=100'
                def release(self):pass
                def cursor(self,x,y):points.append((x,y))
                def frame(self,label):
                    requests.append((points[-1],label))
                    name='survival-2-empty-hover-'+captures[len(requests)-1]+'.png'
                    return Path(archive.extract(name,td))
            @contextmanager
            def mock_os_pointer(nav):
                yield lambda: {'client':list(points[-1]),'buttons':0,'safe':True}
            with patch('atomic_armor_hover.physical_pointer',mock_os_pointer):
                report=armor_hover(ReplayNav(),'test-replay','ru')
            self.assertEqual(points,[self.witness.point(k) for k in self.slots])
            self.assertEqual(len(requests),7)
            self.assertEqual(requests[3][0],requests[4][0])
            self.assertEqual(requests[5][0],requests[6][0])
            self.assertTrue(requests[4][1].endswith('-feet-retry1'))
            self.assertTrue(requests[6][1].endswith('-mouse-out-retry1'))
            self.assertEqual([r['glyph_pixels'] for r in report['slots']],[315,357,364,325])
            self.assertEqual(report['mouse_out']['glyph_pixels'],0)
            self.assertEqual([a['accepted'] for a in report['slots'][-1]['attempts']],[False,True])
            self.assertEqual([a['accepted'] for a in report['mouse_out']['attempts']],[False,True])


if __name__ == '__main__':
    unittest.main()
