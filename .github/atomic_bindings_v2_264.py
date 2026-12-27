"""Future native gate: real launcher/title/keyboard settings and two cold restarts.
Only disposable profiles; no direct writes, UI injection, or Java expectation.
Usage: python -B .github/atomic_bindings_v2_264.py EXE EMPTY_OUTPUT_DIRECTORY
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time
import traceback

from atomic_bindings_contract264 import context,order,verify_pairs,key_label,DEFAULTS
from atomic_menu_contract264 import validate_proofs

DRIVER=Path(__file__).with_name('atomic-seeded-window.py')
JUMP='bindings.key.jump'
INV='bindings.key.inventory'
RESET='bindings.reset'
WANT_BOTH={'key.jump':'key.keyboard.j','key.inventory':'key.keyboard.j'}

def run(exe,out):
    spec=importlib.util.spec_from_file_location('physical_seeded_driver',DRIVER)
    native=importlib.util.module_from_spec(spec);spec.loader.exec_module(native)
    gui,WIN,nm,MenuInput=native.gui,native.WIN,native.nm,native.MenuInput
    proofs=[];states={};child=None;panel=None
    with tempfile.TemporaryDirectory(prefix='atomic-bindings-v2-') as td:
        home=Path(td);data=home/'data';data.mkdir()
        env=dict(os.environ,HOME=td,APPDATA=str(data),LOCALAPPDATA=str(data),USERPROFILE=td,
                 XDG_DATA_HOME=str(data),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'cfg'),
                 ATOMIC_GUI_PROBE='1',LIBGL_ALWAYS_SOFTWARE='1')
        for k in ('ATOMIC_TEST_SIGHT','ATOMIC_MOTION_TRACK','ATOMIC_TEST_STREAM'):
            env.pop(k,None)
        win=None
        def persist_progress():
            # Save only recorded states/receipts; a cancelled or timed-out
            # run must keep partial evidence without claiming completion.
            current=proofs+([] if panel is None else panel.proofs)
            for name,value in [('binding-states.json',states),('menu-outcomes.json',{'frames':current})]:
                temp=out/(name+'.tmp')
                temp.write_text(json.dumps(value,indent=2,ensure_ascii=False)+'\n',encoding='utf8')
                temp.replace(out/name)
        def launch(n,language):
            nonlocal child,panel,win
            log=out/f'bindings-native-stage-{n}.log'
            with log.open('wb') as f:
                child=subprocess.Popen([str(exe)],cwd=home,env=env,stdout=f,stderr=f,start_new_session=not WIN)
            launcher=gui.find('^Atomic Preview');gui.click(launcher,314,337)
            win=gui.find('^Atomic Client')
            panel=MenuInput(gui,win,lambda:log.read_text(encoding='utf8',errors='replace'),out)
            panel.wait('title',language=language)
        def stop():
            nonlocal child,panel
            if panel:
                proofs.extend(panel.proofs);panel=None
            if child:
                if child.poll() is None:
                    if WIN:
                        subprocess.run(['taskkill','/F','/T','/PID',str(child.pid)],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=False)
                    else:
                        try:os.killpg(child.pid,signal.SIGTERM)
                        except ProcessLookupError:pass
                    try:child.wait(timeout=10)
                    except subprocess.TimeoutExpired:child.kill();child.wait(timeout=10)
                child=None
        def regular_quit():
            panel.open('bindings','bindings.done','controls')
            panel.open('controls','controls.done','settings')
            panel.open('settings','settings.done','title')
            panel.click('title','title.quit')
            # A normal title Quit is issued before cold profile restart.
            # The independent launcher process is then reaped.
            time.sleep(.6)
            stop()
        def file():
            paths=list(data.rglob('client-bindings.json'))
            assert len(paths)<=1,('ambiguous disposable input file',paths)
            return json.loads(paths[0].read_text(encoding='utf-8')) if paths else None
        def assert_file(label,expect):
            actual=file()
            assert actual=={'version':1,'bindings':expect},(label,actual,expect)
            states[label]=actual;persist_progress()
        def open_bindings(lang):
            panel.open('title','title.settings','settings',language=lang)
            panel.open('settings','settings.controls','controls',language=lang)
            return panel.open('controls','controls.bindings','bindings',language=lang)
        def capture(label):
            m=panel.wait('bindings')
            checked=context(m)
            required=tuple(c.id for c in m.controls)
            shown=nm.capture_menu(panel,data,'bindings',label,required,'title')
            assert context(shown)==checked
            proof=panel.proofs[-1]
            verify_pairs(proof['controls'],shown.language,checked['offset'])
            proof['png_sha256']=hashlib.sha256((out/proof['frame']).read_bytes()).hexdigest()
            persist_progress()
            return shown
        def wheel(m,direction):
            before=context(m)['offset']
            rows=[c for c in m.controls if c.id.startswith('bindings.key.')]
            x,y,w,h=rows[len(rows)//2].rect
            mark=panel.mark();nm.physical_wheel(gui,win,WIN,x+w/2,y+h/2,direction)
            moved=panel.wait('bindings',after=mark,predicate=lambda q:context(q)['offset']!=before)
            after=context(moved)['offset']
            assert (after-before)*direction<0,('wheel moved opposite direction',before,after,direction)
            return moved
        def scroll_to(ident):
            m=panel.wait('bindings')
            target=[f'bindings.{k.lower()}' for k in order(m.language)].index(ident)
            for _ in range(20):
                if m.control(ident):return m
                off=context(m)['offset']
                m=wheel(m,1 if target<off else -1)
            raise AssertionError(('physical wheel never reached',ident))
        def assign(ident,letter,expected):
            m=scroll_to(ident)
            mark=panel.click('bindings',ident)
            prompt=('Нажмите клавишу…' if m.language=='ru' else 'Press a key…')
            panel.wait('bindings',after=mark,predicate=lambda q:q.control(ident).detail==prompt)
            at=panel.mark();gui.press(letter)
            return panel.wait('bindings',after=at,predicate=lambda q:q.control(ident).detail==expected)
        def state(ident,detail,reset):
            m=scroll_to(ident)
            assert m.control(ident).detail==detail,(ident,m.control(ident),detail)
            assert m.control('bindings.reset.'+ident.removeprefix('bindings.')).enabled==reset
            return m
        def cancel():
            initial=scroll_to(JUMP)
            before=file()
            mark=panel.click('bindings',JUMP)
            panel.wait('bindings',after=mark,predicate=lambda q:q.control(JUMP).detail=='Нажмите клавишу…')
            at=panel.mark();gui.press('Escape')
            after=panel.wait('bindings',after=at,predicate=lambda q:q.control(JUMP).detail=='Пробел')
            assert after.screen==initial.screen and file()==before
            assert not after.control(RESET).enabled and not after.control('bindings.reset.key.jump').enabled
        try:
            launch(1,'ru')
            assert file() is None
            top=open_bindings('ru')
            assert context(top)['offset']==0 and not top.control(RESET).enabled
            w100=top.control(JUMP).rect[2]
            capture('ru-default-top')
            # Click the real disabled physical controls at their actual
            # displayed positions. A disabled control cannot use semantic
            # click(), so deliberately use its raw OS-verified center.
            for ident in ('bindings.reset.key.jump',RESET):
                c=panel.wait('bindings').control(ident);assert not c.enabled
                x,y,w,h=c.rect;gui.click(win,round(x+w/2),round(y+h/2))
                time.sleep(.35)
                same=panel.wait('bindings')
                assert not same.control(ident).enabled and file() is None
            down=wheel(top,-1);assert context(down)['offset']==2
            capture('ru-physical-wheel-down')
            up=wheel(down,1);assert context(up)['offset']==0
            capture('ru-physical-wheel-up')
            state('bindings.key.attack','ЛКМ',False)
            state('bindings.key.use','ПКМ',False)
            cancel()
            capture('ru-escape-cancel')
            assign(JUMP,'j','J')
            assert_file('jump-only',{'key.jump':'key.keyboard.j'})
            capture('ru-jump-rebound')
            assign(INV,'j','[ J ]')
            assert_file('two-rebound',WANT_BOTH)
            capture('ru-inventory-conflict')
            state(JUMP,'[ J ]',True)
            capture('ru-jump-conflict')
            # ESC outside capture really navigates to the Controls parent.
            at=panel.mark();gui.press('Escape');panel.wait('controls',after=at)
            panel.open('controls','controls.done','settings')
            panel.open('settings','settings.language','language')
            at=panel.click('language','language.en');panel.wait('language',after=at,language='en')
            panel.open('language','language.done','settings',language='en')
            panel.open('settings','settings.graphics','graphics')
            at=panel.click('graphics','graphics.scale')
            panel.wait('graphics',after=at,predicate=lambda q:q.control('graphics.scale').detail=='115%')
            panel.open('graphics','graphics.done','settings')
            panel.open('settings','settings.done','title')
            en=open_bindings('en')
            assert en.control(JUMP).rect[2]>w100*1.07,('actual scale did not change binding hit region',w100,en.control(JUMP).rect)
            state(JUMP,'[ J ]',True);capture('en-rebound-scaled')
            state('bindings.key.attack','Left Button',False)
            state('bindings.key.use','Right Button',False)
            state(INV,'[ J ]',True);capture('en-inventory-conflict')
            regular_quit()

            launch(2,'en')
            open_bindings('en')
            state(JUMP,'[ J ]',True)
            assert_file('cold-restart-two',WANT_BOTH)
            capture('en-cold-restart-two')
            mark=panel.click('bindings','bindings.reset.key.jump')
            panel.wait('bindings',after=mark,predicate=lambda q:q.control(JUMP).detail=='Space')
            state(JUMP,'Space',False);assert_file('single-reset',{'key.inventory':'key.keyboard.j'})
            assert panel.wait('bindings').control(RESET).enabled
            capture('en-jump-reset-only')
            state(INV,'J',True);capture('en-inventory-survives-one-reset')
            mark=panel.click('bindings',RESET)
            panel.wait('bindings',after=mark,predicate=lambda q:not q.control(RESET).enabled)
            state(INV,'E',False);assert_file('global-reset',{})
            capture('en-global-reset')
            regular_quit()

            launch(3,'en')
            open_bindings('en')
            state(JUMP,'Space',False)
            state(INV,'E',False)
            assert not panel.wait('bindings').control(RESET).enabled
            assert_file('cold-restart-default',{})
            capture('en-cold-restart-default')
            # Cover every and only real action through its own physical
            # mapping and reset controls. K is not a registered default.
            # This proves editor persistence/restore, not gameplay use.
            assert 'key.keyboard.k' not in [DEFAULTS[k] for k in order('en')]
            for key in order('en'):
                ident=f'bindings.{key.lower()}';suffix=key.lower().replace('.','-')
                default=key_label(DEFAULTS[key],'en')
                state(ident,default,False)
                assign(ident,'k','K')
                state(ident,'K',True)
                assert panel.wait('bindings').control(RESET).enabled
                assert_file(f'each-{suffix}-rebound',{key:'key.keyboard.k'})
                capture(f'each-{suffix}-rebound')
                mark=panel.click('bindings','bindings.reset.'+key.lower())
                panel.wait('bindings',after=mark,predicate=lambda q:q.control(ident).detail==default)
                state(ident,default,False)
                assert not panel.wait('bindings').control(RESET).enabled
                assert_file(f'each-{suffix}-reset',{})
                capture(f'each-{suffix}-reset')
            regular_quit()
            root=DRIVER.parents[1]
            report=validate_proofs(proofs,[root/'docs/menus/controls-title-worlds264.tsv',root/'docs/menus/controls-pause-settings264.tsv'],
                required_cases=[('bindings',{'language':'ru','binding_layout':'v2','offset':0}),
                                ('bindings',{'language':'ru','binding_layout':'v2','offset':2}),
                                ('bindings',{'language':'en','binding_layout':'v2','offset':0})])
            (out/'binding-source-report.json').write_text(json.dumps(report,indent=2,ensure_ascii=False)+'\n',encoding='utf8')
            print(f'Native binding editor: RU/EN, physical wheel, Escape, two rebinds and conflicts, individual/global reset, two cold restarts, all {len(order("en"))} registered editor actions individually rebound/reset')
        finally:
            stop()
            persist_progress()

if __name__=='__main__':
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('exe',type=Path);ap.add_argument('out',type=Path)
    args=ap.parse_args();exe=args.exe.resolve();out=args.out.resolve()
    assert exe.is_file();out.mkdir(parents=True,exist_ok=True);assert not any(out.iterdir())
    try:run(exe,out)
    except Exception:
        (out/'failure.txt').write_text(traceback.format_exc(),encoding='utf8');raise
