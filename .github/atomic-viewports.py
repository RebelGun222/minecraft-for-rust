#!/usr/bin/env python3
"""Real Play→world with window-only captures in disposable native Linux profiles.
Compares unmodified history and candidate with identical inputs; no game save injection."""
import argparse,hashlib,importlib.util,json,os,re,shutil,signal,subprocess,tempfile,time
from pathlib import Path
src=Path(__file__).with_name('atomic-linux-window.py')
spec=importlib.util.spec_from_file_location('atomic_ui_driver',src)
gui=importlib.util.module_from_spec(spec);spec.loader.exec_module(gui)
def capture(exe,out,w,h,mode,rev,probe=False,tiles=None):
 with tempfile.TemporaryDirectory() as td:
  home=Path(td);log=home/'events.log'
  env=dict(os.environ,HOME=td,XDG_DATA_HOME=str(home/'data'),XDG_CONFIG_HOME=str(home/'config'),
           XDG_CACHE_HOME=str(home/'cache'),ATOMIC_GUI_PROBE='1',LIBGL_ALWAYS_SOFTWARE='1',LP_NUM_THREADS='3')
  if probe:
   env['ATOMIC_VISUAL_FRAME_SAMPLE']='1'
   if tiles:
    own=home/'data/AtomicIntegration26.4/standalone/resources/textures/block'
    own.mkdir(parents=True)
    for png in tiles.glob('*.png'):shutil.copyfile(png,own/png.name)
  def event(s):gui.wait_for(lambda:s in log.read_text(errors='replace'),s+' not reached',60)
  def resize(win,width,height):
   gui.xdo('windowsize','--sync',win,width,height)
   def geometry():
    g=dict(s.split('=',1) for s in gui.xdo('getwindowgeometry','--shell',win).splitlines());return (int(g['WIDTH']),int(g['HEIGHT']))==(width,height)
   gui.wait_for(geometry,'window resize not confirmed');time.sleep(.65)
  def photo(win,name):
   p=gui.frame(out,win,f'{w}x{h}-{mode}-{name}')
   assert gui.command('identify','-format','%wx%h',p).decode()==f'{w}x{h}'
  with log.open('wb') as fp:
   child=subprocess.Popen([exe],cwd=td,env=env,stdout=fp,stderr=fp,start_new_session=True)
  try:
   launcher=gui.find('^Atomic Preview');gui.click(launcher,314,337);event('Atomic client menu screen: Title')
   win=gui.find('^Atomic Client');resize(win,w,h)
   if mode=='survival':
    photo(win,'01-title');gui.press('o');event('Atomic client menu screen: Settings');photo(win,'02-settings');gui.press('Escape')
   # Stable initial click already used in the production native smoke test.
   resize(win,1000,680);gui.click(win,500,328);event('Atomic client menu screen: Solo')
   gui.xdo('mousemove','--window',win,500,340)
   gui.press('2' if mode=='survival' else '1');event('Atomic client world: '+mode.title())
   if mode=='survival':event('Atomic GUI ordinary frame ready: geology v16')
   resize(win,w,h);time.sleep(.9)
   if probe:
    # Let software GL settle; collect the same trajectory, scene and interval
    # within each size. External captures temporarily stall frames; do them *after* sampling.
    event('Atomic native frame sample: count=64')
    photo(win,'03-close-wall')
    gui.press('s',1.25)
    start=log.read_text(errors='replace').count('Atomic native frame sample: count=64')
    gui.wait_for(lambda: log.read_text(errors='replace').count('Atomic native frame sample: count=64')>=start+3,
                 'three settled native frame timing batches not reached',65)
    matches=re.findall(r'Atomic native frame sample: count=64 p50_us=(\d+) p95_us=(\d+)',log.read_text(errors='replace'))
    size=64 if out.name.endswith('-64') else 32
    assert f'Atomic game texture: block/oak_log.png / {size}x{size} / Own' in log.read_text(errors='replace'), 'comparison override did not reach the actual texture upload'
    photo(win,'04-distance')
    (out/'native-frame-timings.json').write_text(json.dumps({'w':w,'h':h,'blocks':size,'renderer':'Linux Mesa llvmpipe requested via LIBGL_ALWAYS_SOFTWARE', 'batches_64_frames_p50_p95_us':matches[-3:]},indent=2))
    return
   photo(win,'03-spawn')
   # The historic spawn faces a block. Back away normally and capture the environment at playing distance.
   gui.press('s',1.25);time.sleep(.55);photo(win,'04-world')
   gui.press('e');event('Atomic survival inventory: Hands' if mode=='survival' else 'Atomic creative: palette open')
   photo(win,'05-inventory')
   if mode=='creative':
    gui.press('Page_Down');photo(win,'06-palette-next');gui.press('Page_Down');photo(win,'07-palette-masonry')
  finally:
   try:os.killpg(child.pid,signal.SIGTERM)
   except ProcessLookupError:pass
   child.wait(timeout=12)
def main():
 ap=argparse.ArgumentParser();ap.add_argument('exe',type=Path);ap.add_argument('out',type=Path);ap.add_argument('rev');ap.add_argument('--compare64',type=Path);ap.add_argument('--compare32',type=Path);a=ap.parse_args()
 assert os.environ.get('GITHUB_ACTIONS')=='true' and os.environ.get('RUNNER_OS')=='Linux'
 a.exe=a.exe.resolve(strict=True);a.out.mkdir(parents=True,exist_ok=True)
 for w,h in [(1280,720),(1920,1080)]:
  for mode in ('survival','creative'):capture(a.exe,a.out,w,h,mode,a.rev)
 if a.compare64:
  assert a.compare32
  for name,tiles in [('32',a.compare32),('64',a.compare64)]:
   sub=a.out/('surface-probe-'+name);sub.mkdir()
   capture(a.exe,sub,1280,720,'survival',a.rev,True,tiles)
 rows={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(a.out.glob('*.png'))}
 assert len(rows)==20, len(rows)
 (a.out/'provenance.json').write_text(json.dumps({'game_commit':a.rev,'source':'window-capture-x11','executable_sha256':hashlib.sha256(a.exe.read_bytes()).hexdigest(),'frames':rows},indent=2))
if __name__=='__main__':main()
