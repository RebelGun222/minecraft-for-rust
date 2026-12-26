"""Real icon tooltip proof through the native client; no semantic input or OCR.

The observed label is the actual post-present renderer receipt. Unmodified
screenshots independently witness the panel/text pixels and their disappearance.
Only ordinary physical cursor movement and Tab are used; no widget is clicked.
"""
from pathlib import Path
import hashlib
import json
import math
import time
from PIL import Image, ImageStat
from atomic_menu_receipts import MenuInput

LABELS={
    'title.friends':{'ru':'Друзья','en':'Friends'},
    'pause.friends':{'ru':'Друзья','en':'Friends'},
    'title.language':{'ru':'Смена языка','en':'Language...'},
    'title.accessibility':{'ru':'Специальные возможности','en':'Accessibility Settings...'},
}
UNAVAILABLE={'ru':'Недоступно в этой сборке','en':'Unavailable in this build'}


def inside(rect, size):
    x,y,w,h=rect
    return w>0 and h>0 and 0<=x and 0<=y and x+w<=size[0]+.01 and y+h<=size[1]+.01


def overlaps(a,b):
    x,y,w,h=a;v,z,p,q=b
    return x<v+p and v<x+w and y<z+q and z<y+h


def contains(rect, point):
    x,y,w,h=rect
    return x<=point[0]<x+w and y<=point[1]<y+h


def box(rect):
    x,y,w,h=rect
    return math.ceil(x),math.ceil(y),math.floor(x+w),math.floor(y+h)


def glyphs(image):
    return bytes(min(p)>=155 and max(p)-min(p)<=48 for p in image.getdata())


def near(pixel, color, tolerance):
    return max(abs(v-t) for v,t in zip(pixel,color))<=tolerance


def fraction(pixels, match):
    pixels=list(pixels)
    assert pixels,'empty actual pixel sample'
    return sum(match(p) for p in pixels)/len(pixels)


def pixel_pair(shown, away, icon_rect, tooltip_rect, note, expected_size):
    """Exactly seven independent physical picture criteria; not text OCR.

    Inputs are full untouched native client images. All crop geometry comes
    from the actual receipt, not a predetermined expected tooltip position.
    """
    x,y,r,b=box(tooltip_rect)
    ix,iy,ir,ib=box(icon_rect)
    geometry=(inside(icon_rect,expected_size) and inside(tooltip_rect,expected_size)
              and abs(icon_rect[2]-icon_rect[3])<1.1 and not overlaps(icon_rect,tooltip_rect))
    assert geometry, ('tooltip not bounded/disjoint from actual square icon',icon_rect,tooltip_rect)
    assert shown.size==away.size==tuple(expected_size),('native client resized',shown.size,away.size,expected_size)
    pad=max(2,round(icon_rect[3]*.11))
    outer=(x,y,r,b)
    inner=(x+pad,y+pad,r-pad,b-pad)
    assert inner[0]<inner[2] and inner[1]<inner[3],('tooltip too small to inspect',tooltip_rect)
    a=shown.crop(inner);z=away.crop(inner)
    a_mask=glyphs(a);z_mask=glyphs(z)
    if note:
        # Main caption and independently drawn muted note occupy separate
        # bands. The border is excluded from both.
        split=round(a.height*.54)
        primary=sum(glyphs(a.crop((0,0,a.width,split))))
        secondary=sum(glyphs(a.crop((0,split,a.width,a.height))))
    else:
        primary=sum(a_mask);secondary=None
    fill=lambda pic:fraction(pic.getdata(),lambda p:near(p,(20,17,27),9))
    # Measure continuity along each real edge, away from corners. New
    # panels have integral bounds; for archived fractional receipts the
    # old centered stroke can be either side of the reported coordinate.
    def edge(pic):
        x0,y0,w,h=tooltip_rect
        x1,y1=x0+w,y0+h
        integral=all(abs(v-round(v))<.001 for v in (x0,y0,x1,y1))
        thickness=max(1,round(icon_rect[3]/30))
        def band(v, inward):
            start=round(v) if inward>0 else round(v)-1
            if integral:
                return [start+inward*i for i in range(thickness)]
            return range(math.floor(v)-1,math.ceil(v)+1)
        def inside_pixel(v,direction):
            return (round(v) if direction>0 else round(v)-1)+direction*(thickness+1)
        def match(x,y,color,tolerance):
            return (0<=x<pic.width and 0<=y<pic.height
                    and near(pic.getpixel((x,y)),color,tolerance))
        # The panel edge includes its adjacent dark fill, so an unrelated
        # icon bevel underneath a tooltip doesn't count as a stale border.
        # An actual matching stale edge+fill in the away frame still fails.
        def edge_sample(points,inner):
            stroke=[match(i,j,(105,98,112),23) for i,j in points]
            return ((all(stroke) if integral else any(stroke))
                    and match(*inner,(20,17,27),9))
        horizontal=lambda v,d:sum(edge_sample([(i,j) for j in band(v,d)],(i,inside_pixel(v,d)))
            for i in range(x+3,r-3))/max(1,r-x-6)
        vertical=lambda v,d:sum(edge_sample([(i,j) for i in band(v,d)],(inside_pixel(v,d),j))
            for j in range(y+3,b-3))/max(1,b-y-6)
        return dict(top=horizontal(y0,1),bottom=horizontal(y1,-1),
                    left=vertical(x0,1),right=vertical(x1,-1))
    icon=lambda pic:pic.crop((ix+pad,iy+pad,ir-pad,ib-pad))
    visible_icons=[sum(glyphs(icon(pic))) for pic in (shown,away)]
    change=fraction(zip(a.getdata(),z.getdata()),lambda p:max(abs(i-j) for i,j in zip(*p))>=16)
    mask_change=sum(i!=j for i,j in zip(a_mask,z_mask))
    fill_shown,fill_away=fill(a),fill(z)
    shown_edges,away_edges=edge(shown),edge(away)
    outline_shown=min(shown_edges.values());outline_away=min(away_edges.values())
    checks={
        'same_native_client':shown.size==away.size==tuple(expected_size),
        'square_icon_and_disjoint_popup_visible':geometry and min(visible_icons)>=6
            and min(max(ImageStat.Stat(icon(pic)).stddev) for pic in (shown,away))>5.,
        'opaque_dark_popup':fill_shown>=.42,
        'primary_visible_glyphs':primary>=12,
        'separate_disabled_note_if_applicable':secondary is None if not note else secondary>=12,
        'visible_popup_outline':all(shown_edges[k]>=.90 and shown_edges[k]-away_edges[k]>=.50 for k in shown_edges),
        # Actual receipt already says the tooltip disappeared. Reject a
        # stale matching screenshot by requiring the original popup pixels,
        # including caption mask, to change in the second image.
        'away_popup_pixels_disappear':change>=.10 and mask_change>=max(12,.22*sum(a_mask))
            and (fill_shown-fill_away>=.10 or outline_shown-outline_away>=.07),
    }
    return {'checks':checks,'primary_glyph_pixels':primary,'secondary_glyph_pixels':secondary,
            'icon_glyph_pixels':visible_icons,'shown_fill_fraction':fill_shown,'away_fill_fraction':fill_away,
            'shown_outline_fraction':outline_shown,'away_outline_fraction':outline_away,
            'shown_outline_edges':shown_edges,'away_outline_edges':away_edges,
            'changed_crop_fraction':change,'changed_glyph_pixels':mask_change,
            'shown_glyph_sha256':hashlib.sha256(a_mask).hexdigest(),
            'away_glyph_sha256':hashlib.sha256(z_mask).hexdigest(),'observed_box':outer}


class Pointer:
    """Only the foreground test game window; physical coordinates verified."""
    def __init__(self,gui,win,windows):
        self.gui,self.win,self.windows=gui,win,windows
    def __enter__(self):
        if not self.windows:
            import ctypes as c
            self.c=c;self.x11=c.CDLL('libX11.so.6')
            W=c.c_ulong
            self.x11.XOpenDisplay.argtypes=[c.c_char_p];self.x11.XOpenDisplay.restype=c.c_void_p
            self.x11.XCloseDisplay.argtypes=[c.c_void_p]
            self.x11.XQueryPointer.argtypes=[c.c_void_p,W,c.POINTER(W),c.POINTER(W),
                    c.POINTER(c.c_int),c.POINTER(c.c_int),c.POINTER(c.c_int),c.POINTER(c.c_int),c.POINTER(c.c_uint)]
            self.x11.XQueryPointer.restype=c.c_int
            self.display=self.x11.XOpenDisplay(None)
            assert self.display,'no actual X11 pointer'
        return self
    def __exit__(self,*_):
        if not self.windows:self.x11.XCloseDisplay(self.display)
    def focused(self):
        if self.windows:
            import win32gui as g
            return g.GetForegroundWindow()==self.win
        return self.gui.xdo('getwindowfocus')==str(self.win)
    def read(self):
        assert self.focused(),'unexpected foreground window during icon tooltip test'
        if self.windows:
            import win32api as a
            import win32gui as g
            p=a.GetCursorPos();client=g.ScreenToClient(self.win,p)
            hit=g.WindowFromPoint(p)
            return {'client':list(client),'screen':list(p),
                    'safe':hit==self.win or bool(g.IsChild(self.win,hit)),
                    'buttons':sum(bool(a.GetAsyncKeyState(v)&0x8000) for v in (1,2,4))}
        c=self.c;W=c.c_ulong
        root,child=W(),W();rx,ry,x,y=c.c_int(),c.c_int(),c.c_int(),c.c_int();mask=c.c_uint()
        ok=bool(self.x11.XQueryPointer(self.display,int(self.win),c.byref(root),c.byref(child),
                c.byref(rx),c.byref(ry),c.byref(x),c.byref(y),c.byref(mask)))
        return {'client':[x.value,y.value],'screen':[rx.value,ry.value],'safe':ok,'buttons':(mask.value>>8)&31}
    def move(self,point):
        w,h=self.gui.client_size(self.win)
        assert self.focused() and 0<=point[0]<w and 0<=point[1]<h
        if self.windows:
            import win32api as a
            import win32gui as g
            a.SetCursorPos(g.ClientToScreen(self.win,point))
        else:self.gui.xdo('mousemove','--window',self.win,*point)
        return self.gui.wait_for(lambda:self.ready(point),'actual menu pointer did not reach target',12)
    def ready(self,point):
        p=self.read()
        return p if p['safe'] and p['buttons']==0 and tuple(p['client'])==point else None


def receipt(menu):
    return {'screen':menu.screen,'language':menu.language,'offset':menu.offset,'focus':menu.focus,
            'controls':[c.record() for c in menu.controls]}


def capture_icon_hover(gui,win,lines,out,control,language,*,win32,screen=None):
    """Native hover + away + enabled keyboard/focus or disabled skip proof.

    Returns independent field evidence for the caller's genuine current menu.
    All accepted and rejected PNGs remain unmodified in the supplied directory.
    """
    out=Path(out);panel=MenuInput(gui,win,lines,out)
    menu=panel.current()
    assert menu and menu.language==language and (screen is None or menu.screen==screen)
    screen=menu.screen;ident=control.id;expected=LABELS[ident][language]
    assert menu.control(ident) and menu.control(ident).rect==control.rect and control.label==expected
    assert menu.control(ident).presentation=='icon' and menu.control(ident).detail==''
    assert control.enabled==(ident in ('title.language','title.accessibility'))
    note=None if control.enabled else UNAVAILABLE[language]
    rect=control.rect;target=(round(rect[0]+rect[2]/2),round(rect[1]+rect[3]/2))
    size=tuple(gui.client_size(win))
    # A point with no actual controls. Never use a desktop or other window.
    candidates=((8,8),(size[0]-9,8),(8,size[1]-9),(size[0]-9,size[1]-9))
    away=next(p for p in candidates if not any(contains(c.rect,p) for c in menu.controls))
    prefix='icon-'+language+'-'+ident.replace('.','-')
    attempts=[]

    def no_tooltip(m):return all(c.tooltip is None for c in m.controls)
    def tip(m,source):
        c=m.control(ident)
        return bool(c and c.rect==rect and c.enabled==control.enabled and c.tooltip==expected
                    and c.tooltip_detail==note and c.tooltip_trigger==source and c.tooltip_rect
                    and inside(c.tooltip_rect,size) and not overlaps(c.tooltip_rect,rect)
                    and (source!='focus' or m.focus==ident))
    def wait(predicate,after=0,seconds=20):
        return panel.wait(screen,language=language,predicate=predicate,after=after,seconds=seconds)
    def physical_tab(pointer):
        old=panel.current().focus;at=panel.mark()
        assert pointer.focused(),'keyboard focus left the game'
        gui.press('Tab')
        return wait(lambda m:m.focus is not None and m.focus!=old,after=at)

    with Pointer(gui,win,win32) as pointer:
        def neutral():
            pointer.move(away)
            for _ in range(len(menu.controls)+1):
                current=panel.current()
                if current.focus is None or current.control(current.focus).presentation!='icon':
                    return wait(no_tooltip)
                physical_tab(pointer)
            raise AssertionError('could not leave icon keyboard focus by ordinary Tab')

        def photo(tag,point,predicate):
            before=wait(predicate)
            p=pointer.ready(point)
            assert p,'wrong actual native pointer before frame'
            name=prefix+'-'+tag
            assert not (out/(name+'.png')).exists(),'refusing to overwrite native evidence'
            gui.frame(out,win,name)
            path=out/(name+'.png')
            with Image.open(path) as raw:image=raw.convert('RGB')
            q=pointer.ready(point)
            after=panel.current()
            assert q and after.offset==before.offset and predicate(after),('native menu changed during capture',tag)
            assert image.size==size
            info={'frame':path.name,'sha256':hashlib.sha256(path.read_bytes()).hexdigest(),
                  'pointer_before':p,'pointer_after':q,'receipt':receipt(before)}
            return image,info

        def pair(source):
            neutral()
            if source=='hover':
                at=panel.mark();pointer.move(target);active=wait(lambda m:tip(m,source),after=at)
                point=target
            else:
                for _ in range(len(menu.controls)+1):
                    active=physical_tab(pointer)
                    if tip(active,source):break
                else:raise AssertionError(('actual enabled icon never got keyboard focus',ident))
                point=away
            drawn=active.control(ident).tooltip_rect
            assert not contains(drawn,away),'mouse-out point falls inside the real drawn tooltip'
            # The post-present receipt and framebuffer can briefly differ on a
            # loaded CI desktop. Show capture retries keep every raw attempt.
            # Pair the accepted hover against a fresh actual away receipt and
            # retry the whole physical gesture if either image is stale.
            deadline=time.monotonic()+25
            n=0
            while time.monotonic()<deadline:
                shown,shown_info=photo(source+f'-{n:02d}',point,lambda m:tip(m,source))
                before_away=panel.mark()
                gone=neutral()
                assert gone.offset>before_away, 'no fresh pointer/focus-away presented receipt'
                absent,absent_info=photo(source+f'-away-{n:02d}',away,no_tooltip)
                observed=pixel_pair(shown,absent,rect,drawn,note,size)
                attempt={'source':source,'shown':shown_info,'away':absent_info,'pixels':observed}
                attempts.append(attempt)
                with (out/(prefix+'-attempts.jsonl')).open('a',encoding='utf8') as trace:
                    trace.write(json.dumps(attempt,ensure_ascii=False)+'\n')
                if all(observed['checks'].values()):
                    return shown_info,absent_info,observed
                n+=1;time.sleep(.1)
                if source=='hover':
                    at=panel.mark();pointer.move(target)
                    active=wait(lambda m:tip(m,source),after=at)
                else:
                    for _ in range(len(menu.controls)+1):
                        active=physical_tab(pointer)
                        if tip(active,source):break
                    else:raise AssertionError('enabled focus could not be reacquired')
                assert active.control(ident).tooltip_rect==drawn
            raise AssertionError(('actual tooltip/away pixels did not meet seven criteria',ident,source,attempts))

        shown,absent,observed=pair('hover')
        if control.enabled:
            fs,fa,fp=pair('focus')
            keyboard={'kind':'enabled_keyboard_focus','focus_png':fs['frame'],'away_png':fa['frame'],
                      'focus_receipt':fs['receipt'],'away_receipt':fa['receipt'],'pixels':fp}
        else:
            # Donor evidence excludes disabled icons from focus. Verify a
            # complete real Tab cycle, rather than manufacturing focus or
            # clicking a disabled control. Preserve the actual enabled focus
            # states, and a native frame on a legitimate focus stop.
            neutral();expected_stops={c.id for c in menu.controls if c.enabled}
            visited=[];skipped_receipts=[]
            for _ in range(len(expected_stops)+1):
                m=physical_tab(pointer)
                assert m.focus in expected_stops and m.focus!=ident and m.control(ident).tooltip is None
                visited.append(m.focus);skipped_receipts.append(receipt(m))
                if set(visited)==expected_stops:break
            assert set(visited)==expected_stops,('Tab did not traverse every real enabled control',ident,visited)
            stop_info=photo('disabled-focus-skipped',away,lambda m:m.focus in expected_stops and m.control(ident).tooltip is None)[1]
            keyboard={'kind':'disabled_skipped_by_tab','disabled_id':ident,'visited':visited,
                      'focus_receipts':skipped_receipts,'focus_png':stop_info['frame']}
            neutral()
    return {'id':ident,'field':'tooltip','value':expected,'screen':screen,'language':language,
            'tooltip_detail':note,'hover_png':shown['frame'],'away_png':absent['frame'],
            'hover_receipt':shown['receipt'],'away_receipt':absent['receipt'],
            'pixels':observed,'focus':keyboard,'attempts':attempts}
