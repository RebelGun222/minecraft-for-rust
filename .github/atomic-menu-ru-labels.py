"""Targeted genuine native RU label evidence, without running the long menu/game loop.

Usage: python -B .github/atomic-menu-ru-labels.py EXE EMPTY_OUTPUT_DIRECTORY [--with-tooltips]
Run only on a disposable CI desktop. The application receives a fresh temporary
profile. No account, existing save, direct widget injection, or asset substitution.
"""
from pathlib import Path
import argparse
import csv
import hashlib
import importlib.util
import json
import os
import signal
import subprocess
import tempfile
import time
import traceback

from PIL import Image

DRIVER=Path(__file__).with_name('atomic-seeded-window.py')
spec=importlib.util.spec_from_file_location('physical_seeded_driver',DRIVER)
native=importlib.util.module_from_spec(spec);spec.loader.exec_module(native)
gui, WIN, nm, MenuInput=native.gui,native.WIN,native.nm,native.MenuInput

EXPECTED={
    'graphics.done':'Готово',
    'edit.save':'Сохранить',
    'edit.cancel':'Отмена',
    'delete.confirm':'Удалить',
    'delete.cancel':'Отмена',
}
TOOLTIP_IDS=('title.friends','title.language','title.accessibility','pause.friends')
SEED=71
WORLD_NAME='ru-label-world'


def caption_bits(image,rect):
    # Only actual inner caption pixels, avoiding border/highlight strokes.
    # The native label receipt is the text witness: this mask is not OCR.
    x,y,w,h=rect
    crop=image.crop((int(x+w*.18),int(y+h*.23),
                     int(x+w*.82),int(y+h*.77)))
    return bytes(min(p)>=150 and max(p)-min(p)<=45 for p in crop.getdata())


def caption_mask(image,rect):
    mask=caption_bits(image,rect)
    return {'caption_glyph_pixels':sum(mask),
            'caption_glyph_sha256':hashlib.sha256(mask).hexdigest()}


def continuous_button_face(image,rect):
    # Edit/Delete have two wide buttons. Before them, Select World has
    # FOUR narrow buttons in the same space. A generic palette check alone
    # can pass that stale frame. The actual wide face has no center seam.
    x,y,w,h=rect
    for v in (.17,.83):
        pixels=[image.getpixel((round(x+w*u),round(y+h*v)))[:3]
                for u in (.40,.44,.47,.49,.50,.51,.53,.56,.60)]
        if max(max(p[channel] for p in pixels)-min(p[channel] for p in pixels)
               for channel in range(3))>7:
            return False
    return True


def changed_captions(previous,current,rects):
    # A stale Options page may pass every generic Video Settings button
    # rectangle (same layout and Done label). Compare real non-Done glyph
    # masks inside those opaque buttons to the preceding actual frame.
    changed=0
    for rect in rects:
        a,b=caption_bits(previous,rect),caption_bits(current,rect)
        assert len(a)==len(b)
        if sum(x!=y for x,y in zip(a,b))>=max(20,.20*max(sum(a),sum(b))):
            changed+=1
    return changed


def physical_text(panel, screen, identifier, value):
    # Existing production editor starts with a selection on physical click.
    # Wait for the real editable caret, then input the literal ASCII value.
    at=panel.click(screen,identifier)
    panel.wait(screen,after=at,language='ru',predicate=lambda m:bool(
        m.control(identifier) and m.control(identifier).detail.endswith('▏')))
    at=panel.mark()
    for ch in value:
        gui.press({'-':'minus',' ':'space'}.get(ch,ch))
    panel.wait(screen,after=at,language='ru',predicate=lambda m:bool(
        m.control(identifier) and m.control(identifier).detail==value+'▏'))
    at=panel.mark();gui.press('Return')
    panel.wait(screen,after=at,language='ru',predicate=lambda m:bool(
        m.control(identifier) and m.control(identifier).detail==value))


def run(exe,out,with_tooltips=False):
    out.mkdir(parents=True,exist_ok=True)
    assert not any(out.iterdir()), 'use an empty evidence directory, never overwrite prior native frames'
    hover=None
    if with_tooltips:
        hover_spec=importlib.util.spec_from_file_location('actual_icon_hover',Path(__file__).with_name('atomic-menu-hover264.py'))
        hover=importlib.util.module_from_spec(hover_spec);hover_spec.loader.exec_module(hover)
    with tempfile.TemporaryDirectory(prefix='atomic-ru-labels-') as td:
        home=Path(td).resolve()
        data=home/'data';data.mkdir()
        env=dict(os.environ,HOME=str(home),APPDATA=str(data),LOCALAPPDATA=str(data),
                 USERPROFILE=str(home),XDG_DATA_HOME=str(data),XDG_CACHE_HOME=str(home/'cache'),
                 XDG_CONFIG_HOME=str(home/'cfg'),ATOMIC_GUI_PROBE='1',LIBGL_ALWAYS_SOFTWARE='1')
        for key in ('ATOMIC_TEST_SIGHT','ATOMIC_MOTION_TRACK'):
            env.pop(key,None)
        log=home/'native-events.log'
        def lines():return log.read_text(encoding='utf8',errors='replace')
        with log.open('wb') as fp:
            child=subprocess.Popen([str(exe)],cwd=home,env=env,stdout=fp,stderr=fp,start_new_session=not WIN)
        panel=None;observed={};screens={};tooltips={}
        try:
            launch=gui.find('^Atomic Preview');gui.click(launch,314,337)
            win=gui.find('^Atomic Client')
            panel=MenuInput(gui,win,lines,out)
            title=panel.wait('title',language='ru')
            assert title.control('title.singleplayer').label=='Одиночная игра'
            assert not list(data.rglob('created/world-*/*')), 'disposable profile unexpectedly contains an existing save'
            assert not list(data.rglob('client-options.json')), 'disposable profile unexpectedly contains old preferences'

            def tooltip_group(menu,ids):
                if not with_tooltips:return
                for identifier in ids:
                    control=menu.control(identifier)
                    assert control and menu.language=='ru'
                    proof=hover.capture_icon_hover(gui,win,lines,out,control,'ru',win32=WIN,screen=menu.screen)
                    assert proof['id']==identifier and proof['field']=='tooltip'
                    assert proof['screen']==menu.screen and proof['language']=='ru'
                    assert proof['hover_receipt'] and proof['away_receipt'] and proof['hover_png'] and proof['away_png']
                    assert isinstance(proof['value'],str) and proof['value']
                    tooltips[identifier]=proof

            tooltip_group(title,TOOLTIP_IDS[:3])

            def capture(screen,targets,origin,prior_caption=None,field=None,prior_screen=None):
                # Every candidate is an actual native window screenshot with
                # real presented receipt bounds. If a queued prior frame
                # survives the generic face check, the distinct left caption
                # or Edit field checks below reject it without relabeling it.
                deadline=time.monotonic()+20
                attempt=0
                while time.monotonic()<deadline:
                    current=panel.wait(screen,language='ru')
                    assert all(current.control(i) and current.control(i).enabled
                               and current.control(i).label==EXPECTED[i] for i in targets),(
                                   'wrong actual RU labels / states',screen,current.controls)
                    required=tuple(c.id for c in current.controls)
                    captured=nm.capture_menu(panel,data,screen,
                        f'ru-{screen}-{attempt:02d}',required,origin)
                    attempt+=1
                    proof=panel.proofs[-1]
                    path=out/proof['frame']
                    assert captured.language=='ru' and path.is_file()
                    with Image.open(path) as raw:
                        image=raw.convert('RGB')
                    masks={i:caption_mask(image,captured.control(i).rect) for i in targets}
                    reason=None
                    if not all(x['caption_glyph_pixels']>=12 for x in masks.values()):
                        reason='caption pixels not visible yet'
                    if screen in ('editworld','deleteconfirm') and not all(
                            continuous_button_face(image,captured.control(i).rect) for i in targets):
                        reason='split Select World footer still presented'
                    if prior_screen is not None:
                        assert image.size==prior_screen.size
                        if changed_captions(prior_screen,image,
                                [c.rect for c in captured.controls if c.id!='graphics.done'])<2:
                            reason='prior Options captions still presented'
                    if field is not None and not nm.button_face_present(image,captured.control(field).rect):
                        reason='edit name field not visible yet'
                    if prior_caption is not None and masks[targets[0]]['caption_glyph_sha256']==prior_caption:
                        reason='previous Edit left caption still presented'
                    if reason:
                        panel.proofs.pop() # image remains raw under original candidate name
                        print('Rejected actual frame',path.name,reason,flush=True)
                        time.sleep(.1);continue
                    assert all(captured.control(i).label==EXPECTED[i] and captured.control(i).enabled for i in targets)
                    for i in targets:
                        c=captured.control(i)
                        observed[i]={'label':c.label,'rect':list(c.rect),'enabled':c.enabled,
                                     'frame':path.name,**masks[i]}
                    screens[screen]={'frame':path.name,'sha256':hashlib.sha256(path.read_bytes()).hexdigest()}
                    return captured
                raise AssertionError(('no matching real RU label frame',screen,targets))

            # Ordinary Options / Video Settings -> actual Done button.
            settings=panel.open('title','title.settings','settings',language='ru')
            nm.capture_menu(panel,data,'settings','ru-settings-before-graphics',
                            tuple(c.id for c in settings.controls),'title')
            with Image.open(out/panel.proofs[-1]['frame']) as previous:
                prior_settings=previous.convert('RGB')
            panel.open('settings','settings.graphics','graphics',language='ru')
            capture('graphics',('graphics.done',),'title',prior_screen=prior_settings)
            panel.open('graphics','graphics.done','settings',language='ru')
            panel.open('settings','settings.done','title',language='ru')

            # Real first-world creation in this unique profile, not a copied
            # or fixture save; stock Survival, deterministic ordinary seed.
            at=panel.mark()
            panel.open('title','title.singleplayer','create',language='ru')
            assert not any(m.screen=='solo' for m in native.read_menus(lines()[at:]))
            assert panel.semantic('create','create.mode').detail=='Выживание'
            physical_text(panel,'create','create.name',WORLD_NAME)
            at=panel.click('create','create.tab.world')
            panel.wait('create',after=at,language='ru',predicate=lambda m:bool(m.control('create.seed')))
            physical_text(panel,'create','create.seed',str(SEED))
            at=panel.click('create','create.commit')
            gui.wait_for(lambda:'Atomic client world: Survival' in lines()[at:],'ordinary Survival did not start',125)
            gui.wait_for(lambda:f'Atomic seeded first frame: {SEED} ' in lines()[at:],'ordinary seeded world did not present',125)
            nav=nm.Nav(gui,win,lines,out,WIN,data,panel,SEED,WORLD_NAME,'survival')
            if with_tooltips:
                pause=nav.open_pause()
                tooltip_group(pause,TOOLTIP_IDS[3:])
                panel.open('pause','pause.save_quit','title',language='ru')
                saved=nav.read_save()
            else:saved=nav.save_and_quit()
            assert saved['version']==17 and saved['world']['terrain']['seed']==SEED
            worlds=list(data.rglob('created/world-*/world.json'))
            metas=list(data.rglob('created/world-*/meta.json'))
            assert len(worlds)==len(metas)==1,('unexpected disposable world set',worlds,metas)
            world,meta=worlds[0],metas[0]
            assert world.parent==meta.parent and world.parent.name=='world-0001'
            for path in (world,meta):
                assert path.is_file() and not path.is_symlink() and path.resolve().is_relative_to(data.resolve())
            assert json.loads(meta.read_bytes())=={'version':1,'name':WORLD_NAME,'mode':'survival'}
            original={world:world.read_bytes(),meta:meta.read_bytes()}
            def verify_unchanged():
                assert list(data.rglob('created/world-*/meta.json'))==[meta]
                assert list(data.rglob('created/world-*/world.json'))==[world]
                assert not list(data.rglob('created/world-*/retired-meta.json'))
                assert all(path.read_bytes()==before for path,before in original.items()),'cancel altered the disposable save'
            verify_unchanged()

            panel.open('title','title.singleplayer','solo',language='ru')
            picked=panel.choose_world(WORLD_NAME)
            assert picked.language=='ru' and picked.control('solo.edit').enabled and picked.control('solo.delete').enabled
            panel.open('solo','solo.edit','editworld',language='ru')
            assert panel.semantic('editworld','edit.name').detail==WORLD_NAME
            capture('editworld',('edit.save','edit.cancel'),'solo',field='edit.name')
            # DANGER: never activate edit.save or delete.confirm. Cancel only.
            panel.open('editworld','edit.cancel','solo',language='ru')
            verify_unchanged()

            picked=panel.choose_world(WORLD_NAME)
            assert picked.control('solo.delete').enabled
            panel.open('solo','solo.delete','deleteconfirm',language='ru')
            capture('deleteconfirm',('delete.confirm','delete.cancel'),'solo',
                    prior_caption=observed['edit.save']['caption_glyph_sha256'])
            panel.open('deleteconfirm','delete.cancel','solo',language='ru')
            verify_unchanged()
            panel.open('solo','solo.back','title',language='ru')
            verify_unchanged()
            assert set(observed)==set(EXPECTED)
            assert set(tooltips)==(set(TOOLTIP_IDS) if with_tooltips else set())
            assert all(f['language']=='ru' for f in panel.proofs)
            # The independent locale verifier accepts these observed values,
            # with label and tooltip fields kept strictly distinct. Nothing
            # here substitutes a visible label for tooltip text.
            with (out/'ru-observed.tsv').open('w',encoding='utf8',newline='') as f:
                writer=csv.writer(f,delimiter='\t',lineterminator='\n')
                writer.writerow(('id','field','value'))
                writer.writerows((identifier,'label',row['label']) for identifier,row in observed.items())
                writer.writerows((identifier,'tooltip',row['value']) for identifier,row in tooltips.items())
            report={
                'source':'actual post-present native labels and original window PNGs; caption mask is not OCR',
                'host':'Windows' if WIN else 'Linux','seed':SEED,'name':WORLD_NAME,
                'observed_labels':observed,'screens':screens,
                'disposable_save':{'world_sha256':hashlib.sha256(original[world]).hexdigest(),
                    'metadata_sha256':hashlib.sha256(original[meta]).hexdigest(),
                    'unchanged_after_edit_cancel':True,'unchanged_after_delete_cancel':True,
                    'never_activated_save_edit_or_delete_confirm':True},
                'observed_tooltips':tooltips,'tooltip_proof':with_tooltips,'frames':panel.proofs,
            }
            (out/'ru-label-outcomes.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf8')
            print('Real native RU label observations:',json.dumps(observed,ensure_ascii=True),flush=True)
        except Exception:
            (out/'driver-error.txt').write_text(traceback.format_exc(),encoding='utf8')
            raise
        finally:
            if panel is not None:
                (out/'ru-label-receipts.json').write_text(json.dumps(panel.proofs,ensure_ascii=False,indent=2),encoding='utf8')
            (out/'native-events.log').write_text(lines(),encoding='utf8')
            if WIN:
                if child.poll() is None:subprocess.run(['taskkill','/F','/T','/PID',str(child.pid)],stdout=subprocess.DEVNULL)
            else:
                try:os.killpg(child.pid,signal.SIGTERM)
                except ProcessLookupError:pass
            child.wait(timeout=15)


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe',type=Path)
    parser.add_argument('out',type=Path)
    parser.add_argument('--with-tooltips',action='store_true',
                        help='require the separate real hover helper and four actual popup observations')
    args=parser.parse_args()
    exe=args.exe.resolve()
    assert exe.is_file(),'supply the ordinary compiled native launcher'
    run(exe,args.out.resolve(),args.with_tooltips)
