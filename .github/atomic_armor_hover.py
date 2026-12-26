"""Physical inventory hover receipt: compare only the visible armor hint strip.

This is a rendered-pixel witness, not OCR. Expected label names follow the
actual world presentation language; the unmodified PNGs permit text review.
"""
import hashlib
import math
import re
import time

from PIL import Image


def armor_hover(nav, prefix, expected_language=None):
    # Call only with the ordinary Survival hands inventory already open.
    languages = re.findall(r'^Atomic world view presented: mode=survival language=(ru|en) ', nav.log(), re.M)
    assert languages, 'no actual Survival world locale receipt'
    language = languages[-1]
    if expected_language is not None:
        assert language == expected_language, ('wrong actual inventory locale', language, expected_language)
    labels = {
        'ru': ('Шлем', 'Кираса', 'Поножи', 'Сапоги'),
        'en': ('Head', 'Chest', 'Legs', 'Feet'),
    }[language]
    w, h = nav.menu.bounds()
    scale = max(.01, min((w-14)/320, (h-14)/232, 2))
    x, y = (w-320*scale)/2, (h-232*scale)/2

    def box(a, b, c, d):
        return (math.ceil(x+a*scale), math.ceil(y+b*scale),
                math.floor(x+c*scale), math.floor(y+d*scale))

    # Inside the single reserved tooltip, avoiding antialiased border pixels.
    strip = box(250, 20, 303, 30)
    # The old bottom-row labels were drawn into this empty gutter.
    old_gutter = box(248, 59, 305, 70)
    def bright(p):
        return min(p) >= 155 and max(p)-min(p) <= 38

    def sample(key, a, b, visible):
        nav.cursor(round(x+a*scale),round(y+b*scale))
        # Allow ordinary OS pointer delivery, but do not fake or edit a frame.
        for attempt in range(3):
            time.sleep(.20)
            suffix = '' if attempt == 0 else f'-retry{attempt}'
            path = nav.frame(f'{prefix}-{language}-{key}{suffix}')
            with Image.open(path) as raw:
                assert raw.size == (w,h), ('inventory client resized', path, raw.size)
                image = raw.convert('RGB')
            pixels = list(image.crop(strip).getdata())
            mask = bytes(bright(p) for p in pixels)
            glyphs = sum(mask)
            background = sum(max(abs(v-t) for v,t in zip(p,(17,19,29)))<=3 for p in pixels)/len(pixels)
            gutter = sum(bright(p) for p in image.crop(old_gutter).getdata())
            if visible and glyphs >= 12 and background >= .30 and gutter == 0:
                return {'frame':path.name,'glyph_pixels':glyphs,'background_fraction':round(background,3),
                        'old_gutter_glyph_pixels':gutter,'glyph_sha256':hashlib.sha256(mask).hexdigest()}
            if not visible and glyphs == 0 and background < .1 and gutter == 0:
                return {'frame':path.name,'glyph_pixels':glyphs,'background_fraction':round(background,3),
                        'old_gutter_glyph_pixels':gutter,'glyph_sha256':hashlib.sha256(mask).hexdigest()}
        raise AssertionError(('ordinary armor hint not visibly rendered/cleared',key,language,glyphs,background,gutter,path))

    # Actual four production hit regions (same centers used for equipping).
    rows = []
    for key, label, a, b in zip(('head','chest','legs','feet'),labels,(260,293,260,293),(46,46,83,83)):
        rows.append(dict(sample(key,a,b,True),slot=key,expected_label=label))
    # A backpack region is still inside the real window, but not armor.
    absent = sample('mouse-out',41,130,False)
    assert len({row['glyph_sha256'] for row in rows}) == 4, ('four hovered slots did not render distinct glyphs',rows)
    return {'language':language,'strip':strip,'old_gutter':old_gutter,'slots':rows,'mouse_out':absent}
