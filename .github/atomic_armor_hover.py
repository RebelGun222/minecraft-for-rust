"""Physical inventory hover receipt: verify the actual presented target and hint.

This is a rendered-pixel witness, not OCR. Expected label names follow the
actual world presentation language; the unmodified PNGs permit text review.
"""
from contextlib import contextmanager
import hashlib
import math
import re
import time

from PIL import Image


# The five real input regions (NormalLayout, ordinary two-by-two inventory).
# The last is the first backpack cell, not an armor/tooltip region.
CENTERS = {
    'head': (260,46), 'chest': (293,46), 'legs': (260,83),
    'feet': (293,83), 'mouse-out': (41,130),
}


class ArmorHoverWitness:
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.scale = max(.01, min((w-14)/320, (h-14)/232, 2))
        self.x, self.y = (w-320*self.scale)/2, (h-232*self.scale)/2
        # Inside the single reserved tooltip, avoiding the antialiased border.
        self.strip = self.box(250, 20, 303, 30)
        # Old always-visible bottom-row labels must still be absent here.
        self.old_gutter = self.box(248, 59, 305, 70)

    def box(self, a, b, c, d):
        x,y,k = self.x,self.y,self.scale
        return (math.ceil(x+a*k), math.ceil(y+b*k),
                math.floor(x+c*k), math.floor(y+d*k))

    def point(self, slot):
        a,b=CENTERS[slot]
        return round(self.x+a*self.scale),round(self.y+b*self.scale)

    @staticmethod
    def bright(p):
        return min(p)>=155 and max(p)-min(p)<=38

    @staticmethod
    def near(pixel, color):
        return max(abs(v-t) for v,t in zip(pixel,color))<=3

    def observe(self, image):
        assert image.size==(self.w,self.h), ('inventory client resized',image.size)
        pixels = list(image.crop(self.strip).getdata())
        mask = bytes(self.bright(p) for p in pixels)
        backgrounds={}
        for key,(a,b) in CENTERS.items():
            # Observe a narrow inside ring, between the 24-unit slot border
            # and the central 18-unit item/pictogram. This works even on
            # equipped slots and a backpack cell that contains a stack.
            rects=self.box(a-10.75,b-10.75,a+10.75,b-9.25),self.box(a-10.75,b+9.25,a+10.75,b+10.75),self.box(a-10.75,b-9.25,a-9.25,b+9.25),self.box(a+9.25,b-9.25,a+10.75,b+9.25)
            ring=[pixel for rect in rects for pixel in image.crop(rect).getdata()]
            assert ring, ('empty slot background sample',key,self.w,self.h)
            backgrounds[key] = {
                'hovered_fraction':sum(self.near(p,(83,87,107)) for p in ring)/len(ring),
                'idle_fraction':sum(self.near(p,(54,58,77)) for p in ring)/len(ring),
            }
        return {'glyph_pixels':sum(mask),
                'background_fraction':sum(self.near(p,(17,19,29)) for p in pixels)/len(pixels),
                'old_gutter_glyph_pixels':sum(self.bright(p) for p in image.crop(self.old_gutter).getdata()),
                'glyph_sha256':hashlib.sha256(mask).hexdigest(),
                'slot_backgrounds':backgrounds}

    @staticmethod
    def matches(obs, slot, prior_glyphs):
        # Both hint and selected slot must belong to the SAME presented frame.
        # A merely nonempty tooltip is not sufficient to identify a slot.
        for key,p in obs['slot_backgrounds'].items():
            expected='hovered_fraction' if key==slot else 'idle_fraction'
            opposite='idle_fraction' if key==slot else 'hovered_fraction'
            if p[expected]<.70 or p[opposite]>.10:
                return False
        if obs['old_gutter_glyph_pixels']!=0:
            return False
        if slot=='mouse-out':
            return obs['glyph_pixels']==0 and obs['background_fraction']<.1
        return (obs['glyph_pixels']>=12 and obs['background_fraction']>=.30
                and obs['glyph_sha256'] not in prior_glyphs)


def pointer_is_ready(receipt, target):
    return (receipt['safe'] and receipt['buttons']==0
            and tuple(receipt['client'])==tuple(target))


@contextmanager
def physical_pointer(nav):
    """Read actual client-relative cursor and held buttons, without moving it."""
    if nav.windows:
        import win32api as api
        from atomic_win_pointer import PhysicalPointer
        probe=PhysicalPointer(nav,nav.win,nav.out,True,'armor-hover')
        def read():
            nav.focus()
            p=probe.sample()
            return {'client':p['client'],'screen':p['screen'],'safe':p['safe'],
                    'buttons':int(p['left_down']) | int(p['right_down'])<<1
                        | int(bool(api.GetAsyncKeyState(0x04)&0x8000))<<2}
        yield read
    else:
        # XQueryPointer reports the actual XY relative to the X11 client and
        # the button mask in one call (unlike a remembered injected position).
        import ctypes as c
        x11=c.CDLL('libX11.so.6')
        window=c.c_ulong
        x11.XOpenDisplay.argtypes=[c.c_char_p];x11.XOpenDisplay.restype=c.c_void_p
        x11.XCloseDisplay.argtypes=[c.c_void_p];x11.XCloseDisplay.restype=c.c_int
        x11.XQueryPointer.argtypes=[c.c_void_p,window,c.POINTER(window),c.POINTER(window),
            c.POINTER(c.c_int),c.POINTER(c.c_int),c.POINTER(c.c_int),c.POINTER(c.c_int),
            c.POINTER(c.c_uint)]
        x11.XQueryPointer.restype=c.c_int
        display=x11.XOpenDisplay(None)
        assert display, 'cannot observe real X11 pointer'
        try:
            def read():
                nav.focus()
                root,child=window(),window()
                rx,ry,x,y=c.c_int(),c.c_int(),c.c_int(),c.c_int()
                mask=c.c_uint()
                safe=bool(x11.XQueryPointer(display,int(nav.win),c.byref(root),c.byref(child),
                    c.byref(rx),c.byref(ry),c.byref(x),c.byref(y),c.byref(mask)))
                return {'client':[x.value,y.value],'screen':[rx.value,ry.value],
                        'safe':safe,'buttons':(mask.value>>8)&31}
            yield read
        finally:
            x11.XCloseDisplay(display)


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
    witness=ArmorHoverWitness(*nav.menu.bounds())
    nav.release()
    prior=set()

    def sample(key, pointer):
        target=witness.point(key)
        nav.cursor(*target)
        # On Windows bc55 the physical Feet request initially captured Legs,
        # then the first mouse-out photo showed Feet. Keep the OS pointer on
        # the requested slot and wait for the actual new presented pixels.
        # Every captured attempt is retained under its original unique name.
        stop=time.monotonic()+12
        attempt=0
        history=[]
        while time.monotonic()<stop:
            before=pointer()
            if pointer_is_ready(before,target):
                suffix = '' if attempt==0 else f'-retry{attempt}'
                path=nav.frame(f'{prefix}-{language}-{key}{suffix}')
                attempt+=1
                with Image.open(path) as raw:
                    obs=witness.observe(raw.convert('RGB'))
                after=pointer()
                ok=pointer_is_ready(after,target) and witness.matches(obs,key,prior)
                record={'frame':path.name,'pointer_before':before,'pointer_after':after,
                        'glyph_sha256':obs['glyph_sha256'],'glyph_pixels':obs['glyph_pixels'],
                        'slot_backgrounds':obs['slot_backgrounds'],'accepted':ok}
                history.append(record)
                if ok:
                    return dict(obs, frame=path.name, pointer_before=before,
                                pointer_after=after, attempts=history)
            else:
                history.append({'pointer_before':before,'accepted':False})
            time.sleep(.10)
        raise AssertionError(('ordinary armor hint not visibly rendered/cleared on physical target',
                              key,language,target,history))

    rows=[]
    with physical_pointer(nav) as pointer:
        for key,label in zip(('head','chest','legs','feet'),labels):
            row=dict(sample(key,pointer),slot=key,expected_label=label)
            prior.add(row['glyph_sha256'])
            rows.append(row)
        # A backpack region is still inside the real window, but not armor.
        absent=sample('mouse-out',pointer)
    assert len({row['glyph_sha256'] for row in rows})==4, ('four hovered slots did not render distinct glyphs',rows)
    return {'language':language,'strip':witness.strip,'old_gutter':witness.old_gutter,
            'slots':rows,'mouse_out':absent}
