"""The already-bundled Inter must actually contain the new Russian UI glyphs."""
import re
import struct
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


def unicode_tables(data):
    u16 = lambda i: struct.unpack_from('>H', data, i)[0]
    u32 = lambda i: struct.unpack_from('>I', data, i)[0]
    for i in range(u16(4)):
        start = 12 + i * 16
        if data[start:start + 4] == b'cmap':
            offset = u32(start + 8)
            for i in range(u16(offset + 2)):
                rec = offset + 4 + i * 8
                platform, encoding = u16(rec), u16(rec + 2)
                if platform == 0 or (platform == 3 and encoding in (1, 10)):
                    yield offset + u32(rec + 4)
            return


def glyph_exists(data, table, cp):
    u16 = lambda i: struct.unpack_from('>H', data, i)[0]
    u32 = lambda i: struct.unpack_from('>I', data, i)[0]
    fmt = u16(table)
    if fmt == 12:
        for i in range(u32(table + 12)):
            j = table + 16 + i * 12
            if u32(j) <= cp <= u32(j + 4):
                return u32(j + 8) + cp - u32(j) != 0
    elif fmt == 4 and cp <= 0xffff:
        count = u16(table + 6) // 2
        ends = table + 14
        starts = ends + count * 2 + 2
        deltas = starts + count * 2
        ranges = deltas + count * 2
        for i in range(count):
            n = i * 2
            if u16(starts + n) <= cp <= u16(ends + n):
                delta = u16(deltas + n)
                r = u16(ranges + n)
                if r == 0:
                    return (cp + delta) & 0xffff != 0
                gid = u16(ranges + n + r + (cp - u16(starts + n)) * 2)
                return gid != 0 and (gid + delta) & 0xffff != 0
    return False


class BundledAtomicFont(unittest.TestCase):
    def test_inter_contains_every_new_cyrillic_palette_glyph(self):
        data = (ROOT / 'rebel-launcher/assets/fonts/Inter-Regular.ttf').read_bytes()
        screen = (ROOT / 'atomic-client/src/creative_palette.rs').read_text(encoding='utf-8')
        chars = set(re.findall(r'[\u0400-\u04ff\u00b7]', screen))
        self.assertGreaterEqual(len(chars), 30)
        offsets = list(unicode_tables(data))
        self.assertTrue(offsets)
        self.assertEqual([], sorted(c for c in chars if not any(glyph_exists(data, t, ord(c)) for t in offsets)))
