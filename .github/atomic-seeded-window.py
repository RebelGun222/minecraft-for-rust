"""Native launcher -> title -> create -> explore -> save via pause -> reopen. No injected world state or test-only inventory.
CI only: all paths belong to a temporary profile; no EXE or player file is a test artifact.
"""
from pathlib import Path
from collections import Counter
import importlib.util, json, os, re, signal, subprocess, sys, tempfile, time, math, traceback
from PIL import Image, ImageStat, ImageChops
sys.path.insert(0,str(Path(__file__).resolve().parent))
from atomic_menu_receipts import MenuInput, read_menus
from atomic_armor_hover import armor_hover
from atomic_container_receipts264 import Evidence as ContainerEvidence
hud_spec=importlib.util.spec_from_file_location('hud_witness',Path(__file__).with_name('atomic-hud-pixels.py'))
hud_witness=importlib.util.module_from_spec(hud_spec);hud_spec.loader.exec_module(hud_witness)
nav_spec=importlib.util.spec_from_file_location('physical_nav',Path(__file__).with_name('atomic-loop-nav.py'))
nm=importlib.util.module_from_spec(nav_spec);nav_spec.loader.exec_module(nm)
WIN=os.name=='nt'
if not WIN:
    spec=importlib.util.spec_from_file_location('x11',Path(__file__).with_name('atomic-linux-window.py'))
    gui=importlib.util.module_from_spec(spec);spec.loader.exec_module(gui)
else:
    import win32api as api,win32gui as g,win32con as k
    from PIL import ImageGrab
    import ctypes
    ctypes.windll.user32.SetProcessDPIAware()
    class gui:
        @staticmethod
        def wait_for(fn,why,seconds=40):
            stop=time.monotonic()+seconds
            while time.monotonic()<stop:
                if got:=fn():return got
                time.sleep(.08)
            raise RuntimeError(why)
        @staticmethod
        def find(pattern):
            def poll():
                found=[]
                g.EnumWindows(lambda hwnd,_: found.append(hwnd) if g.IsWindowVisible(hwnd) and re.search(pattern,g.GetWindowText(hwnd)) else None,None)
                return found[-1] if found else None
            h=gui.wait_for(poll,'window absent '+pattern);g.ShowWindow(h,k.SW_RESTORE)
            try:g.SetForegroundWindow(h)
            except Exception:pass
            time.sleep(.3);return h
        @staticmethod
        def client_size(hwnd):
            _,_,w,h=g.GetClientRect(hwnd)
            return w,h
        @staticmethod
        def press(key,secs=.12):
            vk={'Return':13,'Escape':27,'minus':0xbd,'space':32,'F5':0x74,'F6':0x75,'F7':0x76,'BackSpace':8,'Tab':9,'Page_Up':0x21,'Page_Down':0x22,'Home':0x24,'End':0x23,'Left':0x25,'Up':0x26,'Right':0x27,'Down':0x28}.get(key)
            if vk is None:vk=ord(key.upper())
            sc=api.MapVirtualKey(vk,0);api.keybd_event(vk,sc,0,0)
            try:time.sleep(secs)
            finally:api.keybd_event(vk,sc,k.KEYEVENTF_KEYUP,0)
            time.sleep(.24)
        @staticmethod
        def click(hwnd,x,y):
            if g.GetForegroundWindow()!=hwnd:raise RuntimeError('unexpected foreground window')
            api.SetCursorPos(g.ClientToScreen(hwnd,(x,y)));time.sleep(.2)
            api.mouse_event(k.MOUSEEVENTF_LEFTDOWN,0,0,0,0);time.sleep(.16)
            api.mouse_event(k.MOUSEEVENTF_LEFTUP,0,0,0,0)
        @staticmethod
        def frame(out,hwnd,label):
            if g.GetForegroundWindow()!=hwnd:raise RuntimeError('unexpected foreground window before capture')
            x,y=g.ClientToScreen(hwnd,(0,0));_,_,w,h=g.GetClientRect(hwnd)
            monitor=api.MonitorFromWindow(hwnd,2);l,t,r,b=api.GetMonitorInfo(monitor)['Work']
            assert l<=x and t<=y and x+w<=r and y+h<=b,('game behind the Windows taskbar', (x,y,w,h),(l,t,r,b))
            img=ImageGrab.grab((x,y,x+w,y+h)).convert('RGB')
            if w<500 or h<300 or len(img.resize((160,100)).getcolors(16000) or [])<18:raise RuntimeError('blank/undersized '+label)
            img.save(out/(label+'.png'))
def run(exe,out,seed,mode,track=None,custom=False,extension=None,menu_only=False,bobbing_only=False):
    with tempfile.TemporaryDirectory() as td:
        home=Path(td); data=home/'data';data.mkdir()
        env=dict(os.environ,HOME=td,APPDATA=str(data),LOCALAPPDATA=str(data),USERPROFILE=td,XDG_DATA_HOME=str(data),XDG_CACHE_HOME=str(home/'cache'),XDG_CONFIG_HOME=str(home/'cfg'),ATOMIC_GUI_PROBE='1',LIBGL_ALWAYS_SOFTWARE='1')
        if track is not None:env['ATOMIC_MOTION_TRACK']=track
        if custom:
            # This fixture is a standalone, asymmetric UV net, not player data.
            profile=(data if WIN else home/'.config')/'AtomicIntegration26.4';profile.mkdir(parents=True)
            if isinstance(custom,Path):
                with Image.open(custom) as supplied:
                    assert supplied.size==(64,64) and supplied.format=="PNG"
                (profile/'skin.png').write_bytes(custom.read_bytes())
            else:
                skin=Image.new('RGBA',(64,64),(0,0,0,0))
                from PIL import ImageDraw
                d=ImageDraw.Draw(skin)
                for x,y,w,depth,h,color in [(0,0,8,8,8,(231,161,79,255)),(16,16,8,4,12,(47,158,81,255)),
                   (40,16,4,4,12,(235,62,74,255)),(32,48,4,4,12,(61,109,237,255)),
                   (0,16,4,4,12,(87,71,131,255)),(16,48,4,4,12,(42,66,166,255))]:
                    d.rectangle((x,y+depth,x+2*(w+depth)-1,y+depth+h-1),fill=color)
                    d.rectangle((x+depth,y,x+depth+w*2-1,y+depth-1),fill=color)
                skin.save(profile/'skin.png')
            (profile/'settings.json').write_text(json.dumps({'Nickname':'AuditSkin','Skin':str(profile/'skin.png')}))
        log=home/'events.log'
        if mode=='survival' and (seed in (2,42) or extension):env['ATOMIC_TEST_SIGHT']='1'
        if mode=='survival' and seed==42 and extension is None:env['ATOMIC_TEST_STREAM']='1'
        if mode=='survival' and seed==2792 and extension is not None:env['ATOMIC_TEST_HOTBAR']='1'
        def lines():return log.read_text(encoding='utf8',errors='replace')
        def event(s,count=1):return gui.wait_for(lambda:lines().count(s)>=count,f'missing #{count} {s}',125)
        with log.open('wb') as fp:child=subprocess.Popen([exe],cwd=td,env=env,stdout=fp,stderr=fp,start_new_session=not WIN)
        label=f'{mode}-{seed}';rec=None;panel=None;container_evidence=None
        capture=out/'natural-oak-to-planks.mp4'
        def finish_clip():
            nonlocal rec
            if rec is None:return
            if rec.poll() is None:rec.stdin.write(b'q');rec.stdin.flush()
            code=rec.wait(timeout=20);rec=None
            assert code==0,'game-window recorder failed'
            media=json.loads(subprocess.check_output(['ffprobe','-v','error','-show_streams','-show_format','-of','json',str(capture)]))
            streams=media['streams']
            assert len(streams)==1 and streams[0]['codec_type']=='video' and streams[0]['codec_name']=='h264'
            assert int(streams[0]['nb_frames'])>=70 and 5<float(media['format']['duration'])<240
            print('Real-time native seed 2 evidence (no audio):',streams[0]['nb_frames'],'frames',flush=True)
        try:
            launch=gui.find('^Atomic Preview');gui.click(launch,314,337)
            win=gui.find('^Atomic Client')
            if not WIN and seed==2 and mode=='survival' and not extension and not menu_only and not bobbing_only:
                # Capture ONLY the disposable native game window. No desktop, music or injected frames.
                rec=subprocess.Popen(['ffmpeg','-y','-hide_banner','-loglevel','error','-f','x11grab','-framerate','16','-window_id',str(win),'-draw_mouse','0','-i',os.environ['DISPLAY'],'-an','-c:v','libx264','-preset','veryfast','-crf','22','-pix_fmt','yuv420p','-movflags','+faststart',str(capture)],stdin=subprocess.PIPE)
                time.sleep(.35)
                if rec.poll() is not None:raise RuntimeError('game-window recorder did not open')
            panel=MenuInput(gui,win,lines,out)
            container_evidence=ContainerEvidence(gui,win,lines,out)
            settings_origin='title';create_origin='title'
            packs_proof=None
            if menu_only and os.environ.get('ATOMIC_EXPECT_PACKS264')=='1':
                from atomic_pack_stack264 import Probe
                packs_proof=Probe(data,panel,gui,out)
            def menu_picture(screen,suffix,required):
                origin=('title' if screen in ('title','solo') else
                        create_origin if screen=='create' else
                        'pause' if screen in ('pause','worldoptions') else
                        'solo' if screen in ('editworld','deleteconfirm') else settings_origin)
                return nm.capture_menu(panel,data,screen,label+'-menu-'+suffix,required,origin)
            def no_intermediate_screen(at,forbidden):
                seen=[m.screen for m in read_menus(lines()[at:])]
                assert not any(screen in forbidden for screen in seen),('unexpected native intermediate screen',seen,forbidden)
            def wheel_over(menu,control,steps):
                assert menu.control(control),('wheel control missing',menu.screen,control)
                x,y,w,h=menu.control(control).rect
                nm.physical_wheel(gui,win,WIN,x+w/2,y+h/2,steps)
            def control_chord(key):
                # Actual keyboard chord while the product's visible field is
                # focused; never write directly to the profile or widget.
                if WIN:
                    assert g.GetForegroundWindow()==win
                    api.keybd_event(k.VK_CONTROL,api.MapVirtualKey(k.VK_CONTROL,0),0,0)
                    try:gui.press(key)
                    finally:api.keybd_event(k.VK_CONTROL,api.MapVirtualKey(k.VK_CONTROL,0),k.KEYEVENTF_KEYUP,0)
                else:
                    assert gui.xdo('getwindowfocus')==str(win)
                    gui.xdo('keydown','Control_L')
                    try:gui.press(key)
                    finally:gui.xdo('keyup','Control_L')
            def options():
                paths=list(data.rglob('client-options.json'))
                assert len(paths)==1,('ordinary settings not written',paths)
                doc=json.loads(paths[0].read_bytes())
                if os.environ.get('ATOMIC_EXPECT_SLIDER264')=='1' and doc['version']==3:
                    assert doc.get('fovControl')=='integerDegrees' and set(doc)=={'version','language','fov','menuScale','viewBobbing','fovControl'},doc
                else: assert doc['version']==2,doc
                assert doc['language'] in ('ru','en') and type(doc['viewBobbing']) is bool
                return doc
            def fov_mouse(value):
                # Physical OS pointer on the actual presented slider. The 200-unit
                # row has a 4-unit handle inset, with 80 integer positions.
                m=panel.wait('settings');c=panel.semantic('settings','settings.fov')
                x,y,w,h=c.rect; vw,vh=panel.bounds()
                assert 0<=x<x+w<=vw+.01 and 0<=y<y+h<=vh+.01
                f=.02+.96*(value-30)/80
                mark=panel.mark();gui.click(win,round(x+w*f),round(y+h*.5))
                expected=({'ru':'Нормально','en':'Normal'}[m.language] if value==70 else
                          {'ru':'Quake-про','en':'Quake Pro'}[m.language] if value==110 else str(value))
                panel.wait('settings',after=mark,predicate=lambda v:v.control('settings.fov').detail==expected)
                gui.wait_for(lambda:options()['fov']==value,'actual slider release not persisted',8)
                return mark
            def same_final_options(initial):
                d=options()
                if os.environ.get('ATOMIC_EXPECT_SLIDER264')=='1' and d['version']==3 and initial['version']==2:
                    return d==dict(initial,version=3,fovControl='integerDegrees')
                return d==initial
            title_flags={'title.singleplayer':True,'title.multiplayer':False,'title.realms':False,
                         'title.friends':False,'title.language':True,'title.accessibility':True,
                         'title.settings':True,'title.quit':True}
            title_ids=tuple(title_flags)
            def title_contract(m):
                assert tuple(c.id for c in m.controls)==title_ids,('unexpected order/controls at actual Title',m.controls)
                assert {c.id:c.enabled for c in m.controls}==title_flags
                expected=(
                    ('Одиночная игра','Сетевая игра','Minecraft Realms','Друзья','Смена языка','Специальные возможности','Настройки...','Выйти из игры')
                    if m.language=='ru' else
                    ('Singleplayer','Multiplayer','Minecraft Realms','Friends','Language...','Accessibility Settings...','Options...','Quit Game'))
                assert tuple(c.label for c in m.controls)==expected,('wrong exact localized Title labels',m.controls)
                # Friends, Language, Accessibility are one three-icon row
                # between the primary entries and the Options/Quit footer.
                friend,lang,access=(m.control(i).rect for i in ('title.friends','title.language','title.accessibility'))
                assert abs(friend[1]-lang[1])<1 and abs(lang[1]-access[1])<1 and friend[0]<lang[0]<access[0]
                assert m.control('title.realms').rect[1]<lang[1]<m.control('title.settings').rect[1]
                return m
            solo_ids=('solo.search','solo.play','solo.create','solo.edit','solo.delete','solo.recreate','solo.back')
            create_game=('create.tab.game','create.tab.world','create.tab.more','create.name','create.mode','create.difficulty','create.commands','create.commit','create.back')
            create_world=('create.tab.game','create.tab.world','create.tab.more','create.worldtype','create.customize','create.seed','create.structures','create.bonus_chest','create.commit','create.back')
            create_more=('create.tab.game','create.tab.world','create.tab.more','create.gamerules','create.experiments','create.datapacks','create.commit','create.back')
            def disabled(m,ids):
                assert all(m.control(id) and not m.control(id).enabled for id in ids),('unimplemented option falsely enabled',m.screen,ids)
            def exact(m,ids):
                assert set(c.id for c in m.controls)==set(ids),('unfamiliar control set',m.screen,[c.id for c in m.controls],ids)
                return m
            def solo_contract(m):
                static=[c.id for c in m.controls if not re.fullmatch(r'solo\.world\.\d+',c.id)]
                assert set(static)==set(solo_ids),('unexpected Select World controls',static)
                assert m.control('solo.search').enabled
                assert not any(c.id in ('solo.prev','solo.next','solo.empty') for c in m.controls)
                return m
            def game_tab(m):
                exact(m,create_game)
                disabled(m,('create.difficulty','create.commands'))
                assert m.control('create.tab.game').selected
                return m
            def world_tab(m):
                exact(m,create_world)
                disabled(m,('create.worldtype','create.customize','create.structures','create.bonus_chest'))
                assert m.control('create.tab.world').selected
                return m
            def more_tab(m):
                exact(m,create_more)
                disabled(m,('create.gamerules','create.experiments','create.datapacks'))
                assert m.control('create.tab.more').selected and not m.control('create.commands')
                return m
            settings_ids=('settings.fov','settings.graphics','settings.controls','settings.language','settings.packs','settings.accessibility','settings.online','settings.done')
            world_options_ids=tuple('worldoptions.'+i for i in ('default_game_mode','personal_game_mode','allow_commands','difficulty','game_rules','restrictions','lan','port','command_access','force_game_mode','done'))
            def settings_contract(m):
                assert all(m.control(i) for i in settings_ids)
                assert m.control('settings.fov').enabled and m.control('settings.online').enabled
                return m
            def pause_contract(m):
                assert not m.control('pause.other_players'),('Other Players exposed in ordinary offline world',m.controls)
                assert all(m.control(i) and m.control(i).enabled for i in ('pause.resume','pause.settings','pause.save_quit','pause.world_options'))
                return m
            def actual_world_options():
                panel.open('pause','pause.world_options','worldoptions')
                m=menu_picture('worldoptions','pause-world-options',world_options_ids)
                exact(m,world_options_ids)
                disabled(m,world_options_ids[:-1])
                assert m.control('worldoptions.done').enabled
                at=panel.mark();gui.press('Escape');panel.wait('pause',after=at)
                # Escape above is retained. Prove a click on Done
                # independently instead of treating "enabled" as completed.
                panel.open('pause','pause.world_options','worldoptions')
                after=panel.open('worldoptions','worldoptions.done','pause')
                assert after.control('pause.resume').enabled
                menu_picture('pause','world-options-done-clicked',('pause.resume','pause.world_options'))
            def actual_online_options(origin):
                panel.open('settings','settings.online','online')
                menu_picture('online',origin+'-online',('online.done',))
                panel.open('online','online.done','settings')
            def set_bobbing(enabled,lang):
                panel.open('settings','settings.accessibility','accessibility',language=lang)
                m=panel.wait('accessibility')
                control=m.control('accessibility.view_bobbing')
                assert control and control.enabled
                assert control.label==('Покачивание камеры' if lang=='ru' else 'View Bobbing')
                expect= ('Вкл.' if enabled else 'Выкл.') if lang=='ru' else ('On' if enabled else 'Off')
                opposite= ('Выкл.' if enabled else 'Вкл.') if lang=='ru' else ('Off' if enabled else 'On')
                assert control.detail==opposite,('not a real option transition',control)
                at=panel.click('accessibility','accessibility.view_bobbing')
                panel.wait('accessibility',after=at,predicate=lambda m:bool(m.control('accessibility.view_bobbing') and m.control('accessibility.view_bobbing').detail==expect))
                assert options()['viewBobbing'] is enabled
                menu_picture('accessibility',f'view-bobbing-{lang}-'+('on' if enabled else 'off'),('accessibility.view_bobbing','accessibility.done'))
                panel.open('accessibility','accessibility.done','settings',language=lang)
            def assert_f7_not_hidden(live_prefix):
                # Real OS F7 in ordinary world, after a changed actual presented
                # pose state. If the discarded prototype toggle still runs,
                # the live post-present receipt must reveal the change.
                at=panel.mark();gui.press('F7',.28);time.sleep(.6)
                assert live_prefix+' view_bobbing=true' not in lines()[at:], 'normal F7 secretly changed view bobbing'
            def binding_file():
                docs=list(data.rglob('client-bindings.json'))
                assert len(docs)==1,('real key binding file not persisted',docs)
                return json.loads(docs[0].read_bytes())
            binding_wheel_proved=False
            binding_top_receipts=set()
            def open_bindings():
                nonlocal binding_wheel_proved
                panel.open('settings','settings.controls','controls')
                if menu_only:menu_picture('controls',settings_origin+'-controls-'+str(len(panel.proofs)),('controls.bindings','controls.done'))
                m=panel.open('controls','controls.bindings','bindings')
                def keys(m):return tuple(c.id for c in m.controls if c.id.startswith('bindings.key.'))
                # The selected inventory row is now near the bottom. A real
                # return from Pause may preserve the scroll position. Show
                # each origin's top physically rather than mislabelling a
                # bottom screenshot as offset=0 or dropping the contract.
                if menu_only and settings_origin not in binding_top_receipts:
                    from atomic_bindings_contract264 import context as binding_context
                    for _ in range(14):
                        off=binding_context(m)['offset']
                        if off==0:break
                        rows=keys(m);at=panel.mark();wheel_over(m,rows[len(rows)//2],1)
                        m=panel.wait('bindings',after=at,predicate=lambda q:binding_context(q)['offset']<off)
                    assert binding_context(m)['offset']==0,(settings_origin,keys(m))
                    menu_picture('bindings',settings_origin+'-bindings-at-top',('bindings.reset','bindings.done'))
                    binding_top_receipts.add(settings_origin)
                for attempt in range(14):
                    assert not m.control('bindings.prev') and not m.control('bindings.next'),('obsolete pagination surfaced',m.controls)
                    assert m.control('bindings.reset') and m.control('bindings.done')
                    if m.control('bindings.key.inventory') and (not menu_only or binding_wheel_proved):
                        return panel.semantic('bindings','bindings.key.inventory')
                    visible=keys(m);assert visible,'real key list absent'
                    at=panel.mark();wheel_over(m,visible[len(visible)//2],-1)
                    m=panel.wait('bindings',after=at,predicate=lambda m:keys(m)!=visible)
                    if menu_only and not binding_wheel_proved:
                        scrolled=keys(m)
                        menu_picture('bindings',settings_origin+'-bindings-wheel-down',('bindings.reset','bindings.done'))
                        at=panel.mark();wheel_over(m,scrolled[len(scrolled)//2],1)
                        m=panel.wait('bindings',after=at,predicate=lambda m:keys(m)==visible)
                        menu_picture('bindings',settings_origin+'-bindings-wheel-up',('bindings.reset','bindings.done'))
                        binding_wheel_proved=True
                raise AssertionError('ordinary inventory binding not found by physical wheel')
            def close_bindings():
                panel.open('bindings','bindings.done','controls')
                panel.open('controls','controls.done','settings')
            def bind_inventory(key):
                at=panel.click('bindings','bindings.key.inventory')
                panel.wait('bindings',after=at,predicate=lambda m:bool(m.control('bindings.key.inventory') and 'press a key' in m.control('bindings.key.inventory').detail.lower()))
                at=panel.mark();gui.press(key)
                panel.wait('bindings',after=at,predicate=lambda m:bool(m.control('bindings.key.inventory') and m.control('bindings.key.inventory').detail.lower()==key))
                want={'key.inventory':'key.keyboard.i'} if key=='i' else {}
                assert binding_file()=={'version':1,'bindings':want},('ordinary key option not saved',binding_file(),want)
            def prove_rebound():
                assert open_bindings().detail.lower()=='e'
                assert binding_wheel_proved
                assert not panel.wait('bindings').control('bindings.reset').enabled
                bind_inventory('i')
                assert panel.wait('bindings').control('bindings.reset').enabled
                menu_picture('bindings','bindings-i',('bindings.key.inventory','bindings.done'))
                close_bindings()
                assert open_bindings().detail.lower()=='i'
                assert binding_file()['bindings']=={'key.inventory':'key.keyboard.i'}
                close_bindings()
            def restore_inventory():
                assert open_bindings().detail.lower()=='i'
                bind_inventory('e')
                assert not panel.wait('bindings').control('bindings.reset').enabled
                menu_picture('bindings','bindings-restored',('bindings.key.inventory','bindings.done'))
                close_bindings()
            if menu_only:
                # Preview the genuine localized path first, without creating a
                # throwaway world or manufacturing DOM/telemetry output.
                title_ru=title_contract(menu_picture('title','title-ru',title_ids))
                assert title_ru.language=='ru',('expected clean-profile Russian menu',title_ru.language)
                at=panel.mark();gui.press('Escape')
                title_contract(panel.current());no_intermediate_screen(at,('solo','create'))
                # This used to be proved as a hover only. Verify the actual
                # icon navigates, changes a persistent preference and returns
                # to the *title*, never to an unrelated Settings screen.
                panel.open('title','title.language','language',language='ru')
                menu_picture('language','title-language-icon-open-ru',('language.ru','language.en','language.done'))
                at=panel.click('language','language.en');panel.wait('language',after=at,language='en')
                assert options()['language']=='en'
                panel.open('language','language.done','title',language='en')
                title_contract(menu_picture('title','title-language-icon-en',title_ids))
                panel.open('title','title.language','language',language='en')
                at=panel.click('language','language.ru');panel.wait('language',after=at,language='ru')
                assert options()['language']=='ru'
                panel.open('language','language.done','title',language='ru')
                title_contract(menu_picture('title','title-language-icon-ru-restored',title_ids))
                panel.open('title','title.accessibility','accessibility',language='ru')
                default_access=menu_picture('accessibility','title-accessibility-ru',('accessibility.view_bobbing','accessibility.done'))
                assert default_access.control('accessibility.view_bobbing').detail=='Вкл.'
                panel.open('accessibility','accessibility.controls','controls')
                menu_picture('controls','title-accessibility-controls-ru',('controls.bindings','controls.done'))
                panel.open('controls','controls.done','accessibility')
                panel.open('accessibility','accessibility.done','title')
                # Exact empty-profile flow: direct Create, no visible dummy
                # Select World screen, both explicit Cancel and Escape.
                at=panel.mark();panel.open('title','title.singleplayer','create',language='ru')
                no_intermediate_screen(at,('solo',))
                create_origin='title'
                game_tab(menu_picture('create','create-game-ru',create_game))
                at=panel.mark();control_chord('Tab')
                panel.wait('create',after=at,predicate=lambda m:bool(m.control('create.seed')))
                world_tab(menu_picture('create','create-world-ru',create_world))
                at=panel.click('create','create.tab.more');panel.wait('create',after=at,predicate=lambda m:bool(m.control('create.experiments')))
                more_tab(menu_picture('create','create-more-ru',create_more))
                at=panel.mark();control_chord('1');game_tab(panel.wait('create',after=at,predicate=lambda m:bool(m.control('create.name'))))
                menu_picture('create','create-keyboard-game-ru',create_game)
                at=panel.mark();panel.open('create','create.back','title');no_intermediate_screen(at,('solo',))
                title_contract(menu_picture('title','empty-create-cancel-title',title_ids))
                assert not list(data.rglob('created/world-*/meta.json'))
                at=panel.mark();panel.open('title','title.singleplayer','create');no_intermediate_screen(at,('solo',))
                game_tab(panel.wait('create'))
                at=panel.mark();gui.press('Escape');panel.wait('title',after=at);no_intermediate_screen(at,('solo',))
                assert not list(data.rglob('created/world-*/meta.json'))
                title_contract(menu_picture('title','empty-create-escape-title',title_ids))
                panel.open('title','title.settings','settings')
                settings_contract(menu_picture('settings','settings-ru',settings_ids))
                actual_online_options('title')
                panel.open('settings','settings.packs','packs')
                menu_picture('packs','title-resource-packs',('packs.folder','packs.done'))
                if packs_proof:packs_proof.title()
                else:panel.open('packs','packs.done','settings')
                panel.open('settings','settings.language','language')
                disabled(menu_picture('language','language-ru',('language.ru','language.en','language.font','language.done')),('language.font',))
                at=panel.click('language','language.en')
                panel.wait('language',after=at,language='en')
                disabled(menu_picture('language','language-en',('language.ru','language.en','language.font','language.done')),('language.font',))
                panel.open('language','language.done','settings',language='en')
                settings_contract(menu_picture('settings','settings-en',settings_ids))
                prove_rebound()
                # Survival additionally demonstrates the remap on actual inventory
                # input after creation; Creative restores immediately to avoid
                # conflating its palette and Survival's ordinary inventory.
                if mode=='creative':restore_inventory()
                panel.open('settings','settings.graphics','graphics')
                menu_picture('graphics','graphics-before',('graphics.scale','graphics.done'))
                assert not panel.wait('graphics').control('graphics.fov'), 'FOV remains misplaced in Graphics'
                old=options();assert old['language']=='en' and old['menuScale']==100 and old['fov']==70,old
                at=panel.click('graphics','graphics.scale')
                panel.wait('graphics',after=at)
                assert options()['menuScale']==115
                menu_picture('graphics','graphics-changed',('graphics.scale','graphics.done'))
                at=panel.mark();gui.press('Escape');panel.wait('settings',after=at)
                panel.open('settings','settings.graphics','graphics')
                assert options()['menuScale']==115 and options()['language']=='en'
                menu_picture('graphics','graphics-reopened',('graphics.scale','graphics.done'))
                for expected in (85,100):
                    at=panel.click('graphics','graphics.scale');panel.wait('graphics',after=at)
                    assert options()['menuScale']==expected
                assert options()==old,('settings roundtrip changed unrelated preference',options(),old)
                panel.open('graphics','graphics.done','settings')
                panel.open('settings','settings.done','title',language='en')
                title_en=title_contract(menu_picture('title','title-en',title_ids))
                assert title_en.control('title.singleplayer').label!=title_ru.control('title.singleplayer').label
                with Image.open(out/(label+'-menu-title-ru.png')) as ru, Image.open(out/(label+'-menu-title-en.png')) as en:
                    # Compare the actual button regions, not changing background
                    # outside the menu. Labels and physical front-buffer pixels
                    # both have to change when switching language.
                    x,y,w,h=title_en.control('title.singleplayer').rect
                    box=(int(x),int(y),int(x+w),int(y+h))
                    delta=ImageStat.Stat(ImageChops.difference(ru.convert('RGB').crop(box),en.convert('RGB').crop(box))).mean
                    assert max(delta)>1,('rendered language did not change',delta)
            text_selection_proofs=[]
            def field(screen,id,value):
                # The ordinary editor's actual post-present detail contains
                # a caret only while the physical click owns text focus.
                # Do not type into a prior frame on a coarse native renderer.
                caret='▏'
                at=panel.click(screen,id)
                focused=panel.wait(screen,after=at,predicate=lambda m:bool(
                    m.control(id) and m.control(id).detail.endswith(caret)))
                original=focused.control(id).detail
                if original!=caret:
                    mark=panel.mark()
                    control_chord('a')
                    # Even if click had already selected the text, only a new
                    # actual post-present select-all event proves this chord.
                    # A previous unchanged menu receipt is NOT sufficient.
                    def select_all_presented():
                        prefix='Atomic text selection presented: '
                        for line in lines()[mark:].splitlines(keepends=True):
                            if line.startswith(prefix) and line.endswith('\n'):
                                proof=json.loads(line[len(prefix):])
                                if proof.get('screen')==screen and proof.get('id')==id:
                                    assert proof=={'screen':screen,'id':id,'language':focused.language,
                                                   'selected':True,'detail':original},('Ctrl+A altered original field',proof,original)
                                    return proof
                    proof=gui.wait_for(select_all_presented,'no fresh actual Ctrl+A presentation: '+id,25)
                    panel.wait(screen,language=focused.language,predicate=lambda m:bool(
                        m.control(id) and m.control(id).selected and m.control(id).detail==original))
                    text_selection_proofs.append(proof)
                typed_at=panel.mark()
                if not value:
                    if original==caret:control_chord('a')
                    gui.press('BackSpace')
                else:
                    for key in value:gui.press({'-':'minus',' ':'space'}.get(key,key))
                active_value=value+caret
                # Ctrl+A/Backspace on an already empty field need not generate
                # a new identical snapshot. Otherwise require new real text.
                panel.wait(screen,after=0 if focused.control(id).detail==active_value else typed_at,
                           language=focused.language,predicate=lambda m:bool(
                               m.control(id) and m.control(id).detail==active_value))
                # Enter must close the editing caret, not start a world.
                # A blank seed shows the genuine localized Random placeholder.
                committed=panel.mark()
                expected=('Случайно' if focused.language=='ru' else 'Random') if id=='create.seed' and not value else value
                gui.press('Return')
                m=panel.wait(screen,after=committed,language=focused.language,predicate=lambda m:bool(
                    m.control(id) and m.control(id).detail==expected))
                assert 'Atomic client world:' not in lines()[at:],('field Enter started a game',screen,id)
                return m
            def create_named(name,mode,seed,*,full=False,capture=True):
                # Current ordinary menu only; no debug entry, generated save
                # fixture or arbitrary bypass. The compact routes keep their
                # untouched default preferences and controls throughout.
                state=panel.current()
                nonlocal create_origin
                active=bool(list(data.rglob('created/world-*/meta.json')))
                if state.screen=='title':
                    title_contract(state)
                    at=panel.mark()
                    if active:
                        solo_contract(panel.open('title','title.singleplayer','solo',language=state.language))
                    else:
                        panel.open('title','title.singleplayer','create',language=state.language)
                        no_intermediate_screen(at,('solo',))
                current=panel.current()
                if active:
                    assert current.screen=='solo',('populated profile must show actual Select World',current.screen)
                    if full:solo_contract(menu_picture('solo','solo-en',solo_ids))
                    create_origin='solo'
                    panel.open('solo','solo.create','create',language=current.language)
                else:
                    assert current.screen=='create',('fresh profile should be direct Create',current.screen)
                    create_origin='title'
                if full:game_tab(menu_picture('create','create-game-en',create_game))
                else:game_tab(panel.wait('create'))
                field('create','create.name',name)
                mode_label={'ru':{'survival':'Выживание','creative':'Творческий'},
                            'en':{'survival':'Survival','creative':'Creative'}}[current.language][mode]
                if mode=='creative':
                    at=panel.click('create','create.mode')
                    panel.wait('create',after=at,predicate=lambda m:bool(m.control('create.mode') and m.control('create.mode').detail==mode_label))
                else:assert panel.semantic('create','create.mode').detail==mode_label
                if full:
                    at=panel.click('create','create.tab.more')
                    panel.wait('create',after=at,predicate=lambda m:bool(m.control('create.experiments')))
                    more_tab(menu_picture('create','create-more-en',create_more))
                at=panel.click('create','create.tab.world')
                panel.wait('create',after=at,predicate=lambda m:bool(m.control('create.seed')))
                world_tab(field('create','create.seed',str(seed)))
                if full:menu_picture('create','create-world-en',create_world)
                if capture:nm.capture_menu(panel,data,'create',label+'-create',create_world,create_origin) # existing evidence consumers
                before=lines().count(f'Atomic seeded first frame: {seed} ')
                at=panel.click('create','create.commit')
                gui.wait_for(lambda:'Atomic client world: '+mode.title() in lines()[at:],'actual named world did not start',125)
                event(f'Atomic seeded first frame: {seed} ',before+1)
            name='native-'+mode+'-'+str(seed)
            if not menu_only:
                # Only the independent --menu job performs the complete
                # localization, binding and scale regression. Long ordinary
                # gameplay routes run with untouched initial preferences.
                initial=title_contract(panel.wait('title'))
                assert initial.language=='ru'
                assert not list(data.rglob('client-options.json')) and not list(data.rglob('client-bindings.json'))
            create_named(name,mode,seed,full=menu_only)
            event('Atomic native tiles uploaded:'); event('Atomic seeded cross-plants drawn:')
            if packs_proof:packs_proof.uploaded(lines(),'Amber')
            meshcounts=[int(l.rsplit(':',1)[1]) for l in lines().splitlines() if l.startswith('Atomic seeded cross-plants drawn:')]
            assert any(n>0 for n in meshcounts),meshcounts
            event('Atomic native HUD: B2/B3')
            gui.frame(out,win,label+'-spawn')
            hud_at_spawn=hud_witness.inspect(out/(label+'-spawn.png'),mode)
            hud_meters=None
            if mode=='survival':
                hud_meters=hud_witness.read_meters(out/(label+'-spawn.png'))
                assert hud_meters=={'heart_normal':20,'food':20},hud_meters
            if menu_only and mode=='survival':
                opened='Atomic survival inventory: Hands';closed='Atomic survival inventory: closed'
                before=lines().count(opened)
                gui.press('e');time.sleep(.45)
                assert lines().count(opened)==before,'old E binding still opens ordinary inventory'
                at=len(lines());gui.press('i');event(opened,before+1)
                container_evidence.capture('inventory',label+'-inventory-remapped-i',at,require_armor=True)
                before=lines().count(closed);gui.press('i');event(closed,before+1)
            nav=nm.Nav(gui,win,lines,out,WIN,data,panel,seed,name,mode,capture_menus=menu_only or bobbing_only)
            nav.launcher_process=child;nav.launcher_window=launch
            nav.log_path=log  # append-only native evidence
            nav.launcher_pid=child.pid  # scope physical input probe to this launcher
            # Existing food/armor routes remain untouched. If their own
            # ordinary frame capture shows an earned workbench or furnace,
            # associate that exact unchanged PNG with the matching receipt.
            native_frame=nav.frame
            def associated_frame(frame_label):
                before=container_evidence.current()
                path=native_frame(frame_label)
                container_evidence.maybe_record(path,before)
                return path
            nav.frame=associated_frame
            if menu_only:
                hover_receipts=[]
                def empty_armor_hover(expected):
                    assert mode=='survival'
                    opened='Atomic survival inventory: Hands';closed='Atomic survival inventory: closed'
                    at=len(lines());before=lines().count(opened);nav.press('e');event(opened,before+1)
                    container_evidence.capture('inventory',label+'-inventory-restored-e-'+expected,at,require_armor=True)
                    receipt=armor_hover(nav,label+'-empty-hover',expected)
                    before=lines().count(closed);nav.press('e');event(closed,before+1)
                    hover_receipts.append(receipt)
                # Capture the ordinary pause/settings/Escape route right after
                # first presentation, before any route-specific world action.
                gui.frame(out,win,label+'-menu-pre-pause')
                nav.open_pause()
                pause_contract(menu_picture('pause','pause',('pause.resume','pause.settings','pause.save_quit','pause.world_options')))
                actual_world_options()
                settings_origin='pause'
                panel.open('pause','pause.settings','settings')
                settings_contract(menu_picture('settings','pause-settings',settings_ids))
                actual_online_options('pause')
                panel.open('settings','settings.packs','packs')
                menu_picture('packs','pause-resource-packs',('packs.folder','packs.done'))
                if packs_proof:packs_proof.pause()
                else:panel.open('packs','packs.done','settings')
                panel.open('settings','settings.graphics','graphics')
                graphics=menu_picture('graphics','pause-video-settings',('graphics.scale','graphics.done'))
                assert not graphics.control('graphics.fov') and graphics.control('graphics.scale').enabled
                assert options()['menuScale']==100
                panel.open('graphics','graphics.done','settings')
                if mode=='survival':restore_inventory()
                set_bobbing(False,'en')
                if os.environ.get('ATOMIC_EXPECT_SLIDER264')=='1':fov_mouse(80)
                else:
                    at=panel.click('settings','settings.fov');panel.wait('settings',after=at)
                assert options()['fov']==80
                menu_picture('settings','pause-fov80',('settings.fov','settings.done'))
                panel.open('settings','settings.language','language')
                menu_picture('language','pause-language-en',('language.ru','language.en','language.font','language.done'))
                at=panel.click('language','language.ru');panel.wait('language',after=at,language='ru')
                menu_picture('language','pause-language-ru',('language.ru','language.en','language.font','language.done'))
                panel.open('language','language.done','settings',language='ru')
                at=panel.mark();gui.press('Escape');panel.wait('pause',after=at,language='ru')
                pause_contract(menu_picture('pause','pause-ru',('pause.resume','pause.settings','pause.save_quit','pause.world_options')))
                at=panel.click('pause','pause.resume')
                live_ru=f'Atomic world view presented: mode={mode} language=ru fov=80 menu_scale=100 view_bobbing=false'
                gui.wait_for(lambda:live_ru in lines()[at:],'live paused FOV/language did not actually present',35)
                gui.frame(out,win,label+'-menu-live-ru-fov80')
                assert_f7_not_hidden(live_ru.rsplit(' view_bobbing=',1)[0])
                if mode=='survival':empty_armor_hover('ru')
                nav.open_pause()
                panel.open('pause','pause.settings','settings',language='ru')
                set_bobbing(True,'ru')
                assert options()['fov']==80
                if os.environ.get('ATOMIC_EXPECT_SLIDER264')=='1':
                    for fov in (90,100,110,30,31,40,45,50,60,73):fov_mouse(fov)
                    # Preserve keyboard-only accessibility after pointer focus:
                    # edit the same real slider, then wait for the real file.
                    for key,fov in [('Right',74),('Left',73)]:
                        mark=panel.mark();gui.press(key)
                        panel.wait('settings',after=mark,predicate=lambda m:m.control('settings.fov').detail==str(fov))
                        gui.wait_for(lambda:options()['fov']==fov,'FOV key not persisted',8)
                    menu_picture('settings','pause-fov73-keyboard',('settings.fov','settings.done'))
                    fov_mouse(70)
                else:
                    for fov in (90,100,110,30,40,45,50,60,70):
                        at=panel.click('settings','settings.fov');panel.wait('settings',after=at)
                        assert options()['fov']==fov
                panel.open('settings','settings.language','language')
                at=panel.click('language','language.en');panel.wait('language',after=at,language='en')
                panel.open('language','language.done','settings',language='en')
                at=panel.mark();gui.press('Escape');panel.wait('pause',after=at,language='en')
                assert same_final_options(old),('pause settings did not restore saved preference',options(),old)
                at=panel.click('pause','pause.resume')
                live_en=f'Atomic world view presented: mode={mode} language=en fov=70 menu_scale=100 view_bobbing=true'
                gui.wait_for(lambda:live_en in lines()[at:],'restored actual world camera/language did not present',35)
                gui.frame(out,win,label+'-menu-live-en-fov70')
                if mode=='survival':
                    empty_armor_hover('en')
                    assert all(a['glyph_sha256']!=b['glyph_sha256'] for a,b in
                               zip(hover_receipts[0]['slots'],hover_receipts[1]['slots'])), 'localized armor hints did not change'
                time.sleep(.35)
            if bobbing_only:
                # A second small native Creative witness, in a different clean
                # profile. No duplicate full menu-management scenario.
                normal=f'Atomic world view presented: mode={mode} language=ru fov=70 menu_scale=100'
                event(normal+' view_bobbing=true')
                # Real ordinary Creative E, each physically wheel-scrollable
                # page, actual visible item selection and E close. No extra
                # world and no programmatic palette actions.
                at=len(lines());nav.press('e')
                first=container_evidence.capture('creative',label+'-palette-page0',at,predicate=lambda f:f['context']['page']==0)
                pages=[first];page_count=first['context']['page_count']
                assert page_count>1
                for page in range(1,page_count):
                    previous=pages[-1]
                    control=previous['controls'][len(previous['controls'])//2]
                    x,y,w,h=control['rect'];at=len(lines())
                    nm.physical_wheel(gui,win,WIN,x+w/2,y+h/2,-1)
                    pages.append(container_evidence.capture('creative',label+f'-palette-page{page}',at,
                        predicate=lambda f,p=page:f['context']['page']==p))
                keys=[c['detail'] for p in pages for c in p['controls']]
                assert len(keys)==len(set(keys))==99,('real supported Creative choices',keys)
                choice=pages[-1]['controls'][len(pages[-1]['controls'])//2]
                x,y,w,h=choice['rect'];at=len(lines());nav.click(x+w/2,y+h/2)
                nav.wait(lambda:any(r.startswith('Atomic creative: selected '+choice['detail']+' in slot ')
                                    for r in lines()[at:].split('\n')[:-1]),
                         'actual selected Creative choice never reached hotbar')
                at=len(lines());nav.press('e')
                nav.wait(lambda:'Atomic container closed' in lines()[at:],'ordinary Creative E did not close actual palette')
                gui.frame(out,win,label+'-palette-selected-hotbar')
                settings_origin='pause'
                nav.open_pause()
                panel.open('pause','pause.settings','settings',language='ru')
                set_bobbing(False,'ru')
                at=panel.mark();gui.press('Escape');panel.wait('pause',after=at)
                at=panel.click('pause','pause.resume')
                gui.wait_for(lambda:normal+' view_bobbing=false' in lines()[at:],'Creative actual view bobbing off was not presented',35)
                gui.frame(out,win,label+'-actual-view-bobbing-off')
                assert_f7_not_hidden(normal)
                nav.open_pause()
                panel.open('pause','pause.settings','settings',language='ru')
                set_bobbing(True,'ru')
                at=panel.mark();gui.press('Escape');panel.wait('pause',after=at)
                at=panel.click('pause','pause.resume')
                gui.wait_for(lambda:normal+' view_bobbing=true' in lines()[at:],'Creative actual view bobbing on was not presented',35)
                gui.frame(out,win,label+'-actual-view-bobbing-on')
                saved=nav.save_and_reopen()
                assert saved['terrain']['seed']==seed and options()['viewBobbing']
                nav.save_and_quit()
                receipt={'source':'normal Creative input, actual camera renderer receipts and saved Accessibility preference',
                         'seed':seed,'view_bobbing':[True,False,True],'f7_hidden_toggle':False,
                         'reopens':nav.reopens,'menu_frames':panel.proofs,'container_frames':container_evidence.proofs,
                         'creative_choices':len(keys),'creative_selected_key':choice['detail']}
                (out/'creative-view-bobbing-outcomes.json').write_text(json.dumps(receipt,indent=2),encoding='utf-8')
                return
            if menu_only:
                pack_mark=panel.mark()
                saved=nav.save_and_reopen()
                if packs_proof:
                    packs_proof.uploaded(lines()[pack_mark:],'Cobalt.zip');packs_proof.finish()
                gui.frame(out,win,label+'-menu-reopened-world')
                assert saved['world']['terrain']['seed']==seed
                assert nav.reopens==1 and binding_file()=={"version":1,"bindings":{}}
                assert same_final_options(old)
                nav.save_and_quit()
                # World management is intentionally confined to this independent
                # --menu TemporaryDirectory. Never retire a real player save.
                import hashlib
                source_files=list(data.rglob('created/world-0001/world.json'))
                assert len(source_files)==1
                source=source_files[0].resolve()
                assert source.is_relative_to(data.resolve()) and source.parent.name=='world-0001'
                meta=source.with_name('meta.json');retired=source.with_name('retired-meta.json')
                source_bytes=source.read_bytes();original_meta=meta.read_bytes()
                assert json.loads(original_meta)=={'version':1,'name':name,'mode':mode}
                assert not retired.exists()
                panel.open('title','title.singleplayer','solo')
                populated=solo_contract(menu_picture('solo','solo-populated',solo_ids))
                if os.environ.get('ATOMIC_EXPECT_WORLD_ROWS264')=='1':
                    from atomic_world_rows264 import check as verify_world_rows
                    verify_world_rows(data,populated,out,'first')
                create_origin='solo'
                panel.open('solo','solo.create','create');game_tab(menu_picture('create','populated-create-cancel',create_game))
                panel.open('create','create.back','solo');solo_contract(panel.wait('solo'))
                panel.open('solo','solo.create','create');game_tab(panel.wait('create'))
                at=panel.mark();gui.press('Escape');panel.wait('solo',after=at)
                assert source.read_bytes()==source_bytes and meta.read_bytes()==original_meta
                assert len(list(data.rglob('created/world-*/meta.json')))==1
                chosen=panel.choose_world(name)
                assert chosen.control('solo.edit').enabled and chosen.control('solo.delete').enabled and chosen.control('solo.recreate').enabled
                panel.open('solo','solo.edit','editworld')
                assert panel.semantic('editworld','edit.name').detail==name
                renamed='native-renamed-'+str(seed)
                field('editworld','edit.name',renamed)
                exact(menu_picture('editworld','edit-rename',('edit.name','edit.save','edit.cancel')),('edit.name','edit.save','edit.cancel'))
                panel.open('editworld','edit.save','solo')
                panel.choose_world(renamed)
                renamed_meta=meta.read_bytes()
                assert json.loads(renamed_meta)=={'version':1,'name':renamed,'mode':mode}
                assert source.read_bytes()==source_bytes and not retired.exists()
                def recreate_preview(prefix):
                    nonlocal create_origin
                    create_origin='recreate'
                    panel.open('solo','solo.recreate','create')
                    m=game_tab(panel.wait('create'))
                    expect=renamed+' - Copy'
                    assert m.control('create.name').detail==expect,('recreate name not prefilled',m.controls)
                    assert m.control('create.mode').detail=='Survival'
                    assert 'Normal' in m.control('create.difficulty').detail
                    menu_picture('create',prefix+'-game',create_game)
                    at=panel.click('create','create.tab.world')
                    m=world_tab(panel.wait('create',after=at,predicate=lambda m:bool(m.control('create.seed'))))
                    assert m.control('create.seed').detail==str(seed),('recreate seed differs',m.controls)
                    assert 'Default' in m.control('create.worldtype').detail
                    menu_picture('create',prefix+'-world',create_world)
                    return expect
                copy_name=recreate_preview('recreate-cancel')
                panel.open('create','create.back','solo')
                assert source.read_bytes()==source_bytes and meta.read_bytes()==renamed_meta
                panel.choose_world(renamed)
                assert recreate_preview('recreate-escape')==copy_name
                at=panel.mark();gui.press('Escape');panel.wait('solo',after=at)
                assert source.read_bytes()==source_bytes and meta.read_bytes()==renamed_meta
                assert not list(data.rglob('created/world-0002/world.json'))
                panel.choose_world(renamed)
                assert recreate_preview('recreate-confirm')==copy_name
                before=lines().count(f'Atomic seeded first frame: {seed} ')
                at=panel.click('create','create.commit')
                gui.wait_for(lambda:'Atomic client world: Survival' in lines()[at:],'recreated world did not play through ordinary UI',125)
                event(f'Atomic seeded first frame: {seed} ',before+1)
                copies=list(data.rglob('created/world-0002/world.json'))
                assert len(copies)==1
                copied=copies[0].resolve()
                assert copied.is_relative_to(data.resolve()) and copied!=source
                copied_meta=copied.with_name('meta.json')
                assert json.loads(copied_meta.read_bytes())=={'version':1,'name':copy_name,'mode':mode}
                clone=json.loads(copied.read_bytes())
                assert clone['version']==17 and clone['world']['terrain']['seed']==seed
                assert not clone['world']['terrain'].get('removed',[]) and not any(clone['slots'])
                assert source.read_bytes()==source_bytes and meta.read_bytes()==renamed_meta
                at=panel.mark();gui.press('Escape');panel.wait('pause',after=at)
                menu_picture('pause','copy-pause',('pause.resume','pause.save_quit'))
                panel.open('pause','pause.save_quit','title')
                copy_world_bytes=copied.read_bytes();copy_meta_bytes=copied_meta.read_bytes()
                panel.open('title','title.singleplayer','solo')
                panel.choose_world(renamed,require_single=False)
                panel.open('solo','solo.delete','deleteconfirm')
                exact(menu_picture('deleteconfirm','delete-cancel',('delete.confirm','delete.cancel')),('delete.confirm','delete.cancel'))
                panel.open('deleteconfirm','delete.cancel','solo')
                assert source.read_bytes()==source_bytes and meta.read_bytes()==renamed_meta and not retired.exists()
                assert copied.read_bytes()==copy_world_bytes and copied_meta.read_bytes()==copy_meta_bytes
                panel.choose_world(renamed,require_single=False)
                panel.open('solo','solo.delete','deleteconfirm')
                exact(menu_picture('deleteconfirm','delete-confirm',('delete.confirm','delete.cancel')),('delete.confirm','delete.cancel'))
                panel.open('deleteconfirm','delete.confirm','solo')
                final_list=panel.wait('solo',predicate=lambda m:[c.label for c in m.controls if c.id.startswith('solo.world.')]==[copy_name])
                assert not meta.exists() and json.loads(retired.read_bytes())==json.loads(renamed_meta)
                assert source.read_bytes()==source_bytes
                assert copied.read_bytes()==copy_world_bytes and copied_meta.read_bytes()==copy_meta_bytes
                menu_picture('solo','retired-original-copy-intact',('solo.create','solo.play'))
                # True overflow: four additional real disposable worlds
                # through ordinary Create, load, Pause, Save and Quit. No
                # seeded metadata fixture or synthetic row is written.
                filler=[]
                for i in range(1,5):
                    fname='zscroll'+str(i);fseed=70+i
                    create_named(fname,'survival',fseed,capture=False)
                    filler.append((fname,fseed))
                    nav.open_pause()
                    panel.open('pause','pause.save_quit','title')
                    panel.open('title','title.singleplayer','solo')
                assert len(list(data.rglob('created/world-*/meta.json')))==5
                def visible_worlds(m):
                    return tuple((c.id,c.label) for c in m.controls if re.fullmatch(r'solo\.world\.\d+',c.id))
                first=solo_contract(panel.wait('solo'))
                initial_rows=visible_worlds(first);assert len(initial_rows)==4
                # Normalize via actual scroll-up within visible world list,
                # then observe one physical down action change stable IDs.
                if initial_rows[0][0]!='solo.world.0':
                    at=panel.mark();wheel_over(first,initial_rows[1][0],1)
                    first=panel.wait('solo',after=at,predicate=lambda m:bool(visible_worlds(m) and visible_worlds(m)[0][0]=='solo.world.0'))
                baseline_rows=visible_worlds(first)
                if os.environ.get('ATOMIC_EXPECT_WORLD_ROWS264')=='1':verify_world_rows(data,first,out,'first-of-five')
                menu_picture('solo','wheel-initial',solo_ids+tuple(i for i,_ in baseline_rows))
                at=panel.mark();wheel_over(first,baseline_rows[1][0],-1)
                scrolled=panel.wait('solo',after=at,predicate=lambda m:visible_worlds(m)!=baseline_rows)
                scrolled_rows=visible_worlds(scrolled)
                if os.environ.get('ATOMIC_EXPECT_WORLD_ROWS264')=='1':verify_world_rows(data,scrolled,out,'scrolled')
                assert len(scrolled_rows)==4 and len(set(scrolled_rows)&set(baseline_rows))==3,(baseline_rows,scrolled_rows)
                assert scrolled_rows[0]==baseline_rows[1],(baseline_rows,scrolled_rows)
                menu_picture('solo','wheel-next',solo_ids+tuple(i for i,_ in scrolled_rows))
                at=panel.mark();wheel_over(scrolled,scrolled_rows[1][0],1)
                restored_list=panel.wait('solo',after=at,predicate=lambda m:visible_worlds(m)==baseline_rows)
                menu_picture('solo','wheel-back',solo_ids+tuple(i for i,_ in baseline_rows))
                # Real text filtering, including no matches
                # (a plain message, never a fake row or enabled Play).
                empty=solo_contract(field('solo','solo.search','zznomatch'))
                assert not visible_worlds(empty)
                disabled(empty,('solo.play','solo.edit','solo.delete','solo.recreate'))
                menu_picture('solo','search-empty',solo_ids)
                matched=solo_contract(field('solo','solo.search','zscroll4'))
                assert len(visible_worlds(matched))==1 and visible_worlds(matched)[0][1]=='zscroll4'
                # Delete actual existing text with Ctrl+A Backspace, then
                # re-enter it through the normal editor and select the save.
                cleared_by_keyboard=solo_contract(field('solo','solo.search',''))
                assert visible_worlds(cleared_by_keyboard)==baseline_rows and cleared_by_keyboard.control('solo.search').detail==''
                disabled(cleared_by_keyboard,('solo.play','solo.edit','solo.delete','solo.recreate'))
                menu_picture('solo','search-cleared-by-keyboard',solo_ids+tuple(i for i,_ in baseline_rows))
                matched=solo_contract(field('solo','solo.search','zscroll4'))
                assert len(visible_worlds(matched))==1 and visible_worlds(matched)[0][1]=='zscroll4'
                selected=panel.choose_world('zscroll4',require_single=False)
                menu_picture('solo','search-filter-selected',solo_ids+tuple(i for i,_ in visible_worlds(selected)))
                before=lines().count('Atomic seeded first frame: 74 ')
                at=panel.click('solo','solo.play')
                gui.wait_for(lambda:'Atomic client world: Survival' in lines()[at:],'selected filtered world did not actually Play',125)
                event('Atomic seeded first frame: 74 ',before+1)
                nav.open_pause();panel.open('pause','pause.save_quit','title')
                panel.open('title','title.singleplayer','solo')
                # Search and list offsets reset when returning to the real
                # title, not by driver editing an internal setting.
                cleared=solo_contract(panel.wait('solo'))
                assert len(visible_worlds(cleared))==4 and cleared.control('solo.search').detail==''
                assert copied.read_bytes()==copy_world_bytes and copied_meta.read_bytes()==copy_meta_bytes
                scroll_proof={'created_real_filler_worlds':filler,'wheel_initial':baseline_rows,
                              'wheel_next':scrolled_rows,'wheel_back':visible_worlds(restored_list),
                              'search_empty_no_selection':True,'filtered_world_played_seed':74}
                world_manage={'renamed':renamed,'source_world_sha256':hashlib.sha256(source_bytes).hexdigest(),
                              'recreated_name':copy_name,'recreated_seed':seed,'recreated_mode':mode,
                              'copy_world_sha256':hashlib.sha256(copy_world_bytes).hexdigest(),
                              'recreate_cancel_preserved':True,'delete_cancel_preserved':True,'retired_only_selected_metadata':True,
                              'empty_create_cancel_and_escape_direct_title':True,'populated_create_cancel_and_escape_back_to_list':True,
                              'physical_search_and_scroll':scroll_proof,'binding_wheel_proved':binding_wheel_proved,
                              'physical_select_all_presentations':text_selection_proofs}
                panel.open('solo','solo.back','title')
                title_contract(menu_picture('title','final-title',title_ids))
                receipt={'source':'ordinary physical native launcher Play, visible rendered controls, no injected game actions',
                         'host':'Windows' if WIN else 'Linux','seed':seed,'name':name,
                         'language_roundtrip':['ru','en','ru','en'],'graphics_scale_roundtrip':[100,115,85,100],
                         'inventory_bind_roundtrip':['e','i','e'],'view_bobbing':[True,False,True],'normal_f7_hidden_toggle':False,
                         'empty_armor_hover_receipts':hover_receipts,'live_world_view_receipts':[live_ru,live_en],'native_reopens':nav.reopens,
                         'saved_world_version':saved['version'],'managed_worlds':world_manage,
                         'additional_normal_actions':{'title.language':'physical RU -> EN -> title -> RU -> title with persisted options',
                         'worldoptions.done':'physical click returns to pause; distinct from Escape'},'frames':panel.proofs,
                         'container_frames':container_evidence.proofs}
                (out/'menu-outcomes.json').write_text(json.dumps(receipt,indent=2),encoding='utf-8')
                print('Native ordinary menu route',json.dumps(receipt,ensure_ascii=True),flush=True)
                return
            if extension is not None:
                nav.wait(nav.pose,'no fresh in-game pose')
                try:receipt=extension.run(gui,win,lines,out,WIN,nav)
                finally:nav.release()
                assert isinstance(receipt,dict) and receipt and nav.reopens>=1,'normal save/reopen required'
                (out/'outcomes.json').write_text(json.dumps({'source':'normal native OS input in a clean disposable launcher profile','seed':seed,'mode':mode,'host':'Windows' if WIN else 'Linux','report':receipt,'native_reopens':nav.reopens,'ordinary_menu_frames':panel.proofs},indent=2))
                # GitHub's Windows redirected stdout can use cp1252, while
                # real route reports include Unicode labels (e.g. U+2192).
                # Emit the identical report as ASCII-escaped JSON, not repr of
                # the dict; do not lose a successfully verified native route.
                print('Survival normal route',seed,json.dumps(receipt,ensure_ascii=True),flush=True)
                return
            fall_receipt=None
            if mode=='survival' and seed==42:
                # Physical frame-coordinate braking at the same real
                # north cliff; do not keep D held into the wet lake.
                from atomic_baseline_fall264 import run as dry_fall, vitals as fall_vitals
                fall_mark=len(lines())
                def observed():return fall_vitals(lines()[fall_mark:])
                # Game log is emitted before present. Record only a real, already-displayed frame.
                def visible_hurt():
                    gui.frame(out,win,'witness-42-after-fall')
                    try:vis=hud_witness.read_meters(out/'witness-42-after-fall.png')
                    except AssertionError:return False
                    return vis if 0<vis['heart_normal']<19 and any(int(math.ceil(v[0]))==vis['heart_normal'] for v in observed()) else False
                hurt,movement_proof,damaged=dry_fall(nav,lines,lambda:gui.wait_for(
                    visible_hurt,'damaged B3 hearts not physically visible',4))
                recovered=gui.wait_for(lambda:next((v for v in observed() if hurt[0]<v[0]<20),None),'no natural recovery',12)
                fall_receipt={'physical_key':'D','hurt':hurt,'rendered':damaged,'later_recovered':recovered,'actual_dry_route':movement_proof}
            if '--skin-abc' in sys.argv[3:] or isinstance(custom,Path):
                source="original diagnostic skin PNG" if isinstance(custom,Path) else "synthetic asymmetric profile PNG" if custom else "fresh profile, no skin override"
                (out/'profile-linked.json').write_text(json.dumps({'source':source,'track':track or 'default'}))
            # Occupancy in a save cannot prove the player sees a landscape. Reject monochrome worlds,
            # using a rectangle that excludes the hand, reticle and HUD; never modify the images.
            with Image.open(out/(label+'-spawn.png')) as pic:
                crop=pic.convert('RGB').crop((75,160,740,565)).resize((160,98))
                pixels=list(crop.getdata())
                buckets=Counter(tuple(c//16 for c in rgb) for rgb in pixels)
                dominant=max(buckets.values())/len(pixels)
                edge=sum(max(abs(a-b) for a,b in zip(p,q))>22 for i,(p,q) in enumerate(zip(pixels[1:],pixels)) if (i+1)%160)/len(pixels)
            print(f'visible scene {label}: dominant colour-bin fraction={dominant:.4f}, visible edge density={edge:.4f}',flush=True)
            assert dominant<.65 and edge>.008, f'obscured start view: {dominant:.2%} of image in same colour bin; edge density {edge:.4f}'
            if seed==2 and mode=='survival':
                def disk_worlds():
                    return {str(p.relative_to(data)):(p.stat().st_mtime_ns,p.read_bytes()) for p in data.rglob('world.json')}
                initial_files=disk_worlds()
                def avatar(view,held):
                    return re.compile(r'^Atomic avatar: \w+ '+view+r' first=(?:true|false) held='+str(held).lower()+r' skin=\S+',re.M)
                def shot_scene(path):
                    with Image.open(path) as img:
                        return img.convert('RGB').crop((240,180,700,450)).resize((60,40))
                def camera_picture(facing,prefix,previous,require_different):
                    n=lines().count('Atomic camera: '+facing);marker=avatar(facing,False);before=len(marker.findall(lines()))
                    gui.press('F5');event('Atomic camera: '+facing,n+1)
                    gui.wait_for(lambda:len(marker.findall(lines()))>before,'missing NEW draw for '+facing,15)
                    # Render event precedes swap: Win32 software GL can queue multiple frames.
                    # Check the actual unmodified front-buffer image, never relabel previous views.
                    time.sleep(1.5 if WIN else .32)
                    name=prefix+facing
                    def presented():
                        gui.frame(out,win,name)
                        curr=shot_scene(out/(name+'.png'))
                        if require_different:
                            delta=ImageStat.Stat(ImageChops.difference(previous,curr)).mean
                            if sum(delta)/3<=9:return None
                        return curr
                    return gui.wait_for(presented,'no visibly different presented '+facing,12)
                previous=shot_scene(out/(label+'-spawn.png'))
                for facing in ('Follow','Front','Eyes'):
                    previous=camera_picture(facing,'witness-2-view-',previous,True)
                    assert initial_files==disk_worlds(),'ordinary F5 rewrote a named world'
                n=lines().count('Atomic camera:');gui.press('F6')
                assert lines().count('Atomic camera:')==n and disk_worlds()==initial_files
                src=Path(__file__).with_name('atomic-natural-mine.py')
                spec=importlib.util.spec_from_file_location('mine',src);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
                m.run(gui,win,lines,out,WIN)
                gui.wait_for(lambda:avatar('Eyes',True).search(lines()),'earned planks not submitted to renderer',12)
                time.sleep(1.6 if WIN else .75)
                gui.frame(out,win,'witness-2-held-planks')
                hud_witness.inspect(out/'witness-2-held-planks.png',mode,planks=True)
                # Return to empty slot and verify a NEW empty-hand draw, not a previous launch marker.
                empty=avatar('Eyes',False);before=len(empty.findall(lines()))
                gui.press('2');gui.wait_for(lambda:len(empty.findall(lines()))>before,'empty hand not drawn',12)
                time.sleep(1.6 if WIN else .75);gui.frame(out,win,'witness-2-empty-again')
                # This is a real natural world, after mining against the original tree, with
                # no test wall injected. It complements (does not replace) camera collision tests.
                for facing in ('Follow','Front','Eyes'):
                    # At close obstacles Follow can intentionally fall back to first person;
                    # don't insist all these particular images must have different projections.
                    camera_picture(facing,'witness-2-after-mining-camera-',None,False)
                gui.press('1');time.sleep(.65)

            for key in ('w','a','d','s'):
                gui.press(key,1.6)
                if f'Atomic seeded walk: {seed} ' in lines():break
            event(f'Atomic seeded walk: {seed} ')
            gui.frame(out,win,label+'-walk')
            nav.save_and_quit()
            paths=list(data.rglob('created/world-0001/world.json'));assert len(paths)==1,paths
            j=json.loads(paths[0].read_bytes());w=j.get('world',j);d=w['terrain']
            # Strict by construction: this route physically creates a *new* V2 world.
            # Historical V1 is gated independently with a reference save from 79e4a7c.
            # Accepting either here would hide the old bounded-island regression.
            assert d['seed']==seed and d['version']==2 and j['version']==(17 if mode=='survival' else 9)
            assert w['version']==(14 if mode=='survival' else 9) and len(w['blocks'])<1024
            saved_pose=d['pose']['feet']
            if seed==2 and mode=='survival':
                assert [5,2,2] in d['removed']
                assert sum(it['count'] for it in j['slots'] if it and it['item']=='atomic:planks')==4,j['slots']
            nav.reopen()
            event(f'Atomic seeded first frame: {seed} ',2)
            gui.frame(out,win,label+'-reopened')
            if mode=='survival':
                v=j['vitals']
                assert 0<v['health']<=20 and 0<=v['food']<=20 and 0<=v['saturation']<=v['food']
                if seed==42:assert fall_receipt and v['saturation']<5,('fall effects not saved',v)
            hud_reopened=hud_witness.inspect(out/(label+'-reopened.png'),mode,planks=(mode=='survival' and seed==2))
            first=[l for l in lines().splitlines() if l.startswith(f'Atomic seeded first frame: {seed} ')][-1]
            reopened=list(map(float,first.split()[-3:]))
            assert math.dist(saved_pose,reopened)<.30,(saved_pose,reopened)
            assert json.loads(paths[0].read_bytes())==j,'reopen mutated world data'

            metrics={'seed':seed,'mode':mode,'saved_feet':saved_pose,'reopened_feet':reopened,'dominant_colour_bin_fraction':dominant,'edge_density':edge,'physical_oak_to_planks':seed==2 and mode=='survival','versions':[j['version'],w['version']],'removed':len(d['removed']),
                     'initial_live_meters':hud_meters,'physical_fall_and_recovery':fall_receipt,'hud_original_pixels':{'spawn':hud_at_spawn,'reopened':hud_reopened},
                     'frame_observations':[l for l in lines().splitlines() if l.startswith(('Atomic seeded','Atomic GUI geology host:'))],
                     'route':'Native Play > Singleplayer > Create Game / World + seed > walk > Pause Save & Quit > select named world > Play','ordinary_menu_frames':panel.proofs}
            metrics['avatar_observations']=[l for l in lines().splitlines() if l.startswith('Atomic avatar:')]
            (out/(label+'-route.json')).write_text(json.dumps(metrics,indent=2))
            finish_clip()
            print(json.dumps(metrics,ensure_ascii=True),flush=True)
        except Exception:
            (out/'driver-error.txt').write_text(traceback.format_exc(),encoding='utf-8')
            raise
        finally:
            if container_evidence is not None:container_evidence.write()
            if panel is not None:
                (out/(label+'-menu-receipts.json')).write_text(json.dumps(panel.proofs,indent=2),encoding='utf-8')
            if rec is not None:
                # Preserve gameplay exceptions; retain a partial recording if possible.
                try: finish_clip()
                except Exception as e:print('Incomplete clip:',e,flush=True)
            if seed==42 and mode=='survival' and extension is None:
                (out/'baseline-42-events.log').write_text(lines(),encoding='utf-8')
            if extension is not None:
                (out/'events-tail.txt').write_text('\n'.join(lines().splitlines()[-1800:]),encoding='utf-8')
            print(lines()[-2500:].encode('ascii','backslashreplace').decode('ascii'),flush=True)
            if child.poll() is not None:pass  # cold-restart route closed its own original launcher already
            elif WIN:subprocess.run(['taskkill','/F','/T','/PID',str(child.pid)],stdout=subprocess.DEVNULL)
            else:
                try:os.killpg(child.pid,signal.SIGTERM)
                except ProcessLookupError:pass
            child.wait(timeout=15)
if __name__=='__main__':
    exe=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();out.mkdir(parents=True,exist_ok=True)
    if '--loop' in sys.argv[3:]:
        name=sys.argv[sys.argv.index('--loop')+1];assert name in ['air','death','food','armor','drop-clock','capture-edge']
        ex=importlib.util.spec_from_file_location('atomic_case_'+name,Path(__file__).with_name('atomic-loop-'+name+'.py'))
        mod=importlib.util.module_from_spec(ex);ex.loader.exec_module(mod);run(exe,out,mod.SEED,'survival',extension=mod)
    elif '--bobbing-creative' in sys.argv[3:]:
        run(exe,out,43,'creative',bobbing_only=True)
    elif '--menu' in sys.argv[3:]:
        run(exe,out,2,'survival',menu_only=True)
        scoped=out/'creative-view-bobbing';scoped.mkdir(exist_ok=True)
        run(exe,scoped,43,'creative',bobbing_only=True)
    elif '--skin-abc' in sys.argv[3:]:
        for n,track,custom in [('A','Integration',False),('B',None,False),('C','Authored',False),('B-profile',None,True)]:
            d=out/n;d.mkdir(exist_ok=True);run(exe,d,2,'survival',track,custom)
    else:
        for seed,mode in [(42,'survival'),(43,'creative'),(-2026,'survival'),(2,'survival')]:run(exe,out,seed,mode)
