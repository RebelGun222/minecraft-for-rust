"""Opt-in real Linux game input on an isolated CI Xvfb (no synthetic camera/state writes)."""
import importlib.util, hashlib,json,os,sys,tempfile,time,subprocess,signal
from pathlib import Path
root=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('game_driver',root/'.github/atomic-linux-window.py')
ui=importlib.util.module_from_spec(spec);spec.loader.exec_module(ui)
exe=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();out.mkdir(parents=True,exist_ok=True)
with tempfile.TemporaryDirectory() as td:
 home=Path(td);log=home/'events.log'; data=home/'data'/'AtomicIntegration26.4'/'standalone'
 env=dict(os.environ,HOME=td,XDG_DATA_HOME=str(home/'data'),XDG_CONFIG_HOME=str(home/'config'),XDG_CACHE_HOME=str(home/'cache'),ATOMIC_GUI_PROBE='1',LIBGL_ALWAYS_SOFTWARE='1')
 def lines():return log.read_text(errors='replace')
 def event(s,n=1):ui.wait_for(lambda:lines().count(s)>=n,s)
 def worldfiles():
  p=data/'worlds'
  if not p.is_dir():return {}
  return {str(n.relative_to(p)):(n.stat().st_mtime_ns,hashlib.sha256(n.read_bytes()).hexdigest()) for n in p.rglob('*') if n.is_file()}
 with log.open('wb') as f: child=subprocess.Popen([exe],env=env,cwd=home,stdout=f,stderr=f,start_new_session=True)
 try:
  launcher=ui.find('^Atomic Preview');ui.click(launcher,314,337);event('Atomic client menu screen: Title');win=ui.find('^Atomic Client')
  def row(n):
   z=min((1000-12)/480,(680-12)/340)*.865
   ui.click(win,round((1000-480*z)/2+(36+n%2*208+100)*z),round((680-340*z)/2+(77+n//2*35+15)*z));time.sleep(.15)
  def open_world():
   n=lines().count('Atomic client menu screen: Solo');w=lines().count('Atomic client world: Survival')
   ui.click(win,500,328);event('Atomic client menu screen: Solo',n+1)
   # Wait for the completed incoming menu frame; choose its actual Continue/Survival row.
   time.sleep(.35);row(1);event('Atomic client world: Survival',w+1)
  def save_quit():
   n=lines().count('Atomic client menu: returned');ui.press('Escape');ui.press('Return');event('Atomic client menu: returned',n+1)
  open_world();event('Atomic GUI ordinary frame ready:');before=worldfiles()
  for name in ['Follow','Front','Eyes']:
   ui.press('F5');event('Atomic camera: '+name);ui.frame(out,win,'default-'+name)
   assert worldfiles()==before,'F5 changed worlds'
  count=lines().count('Atomic camera:');ui.press('F6');assert lines().count('Atomic camera:')==count and worldfiles()==before
  save_quit();saved=worldfiles();assert saved
  # Remap the actual 18th implemented entry in game, no direct prefs editing.
  ui.press('o');event('Atomic client menu screen: Settings');row(2);event('Atomic client menu screen: Controls');row(0);event('Atomic client controls: opened');row(9);row(9);row(1);ui.press('p')
  event('Atomic client controls: edit key.togglePerspective (applied)')
  assert json.loads((data/'client-bindings.json').read_bytes())['bindings']['key.togglePerspective']=='key.keyboard.p'
  n=lines().count('Atomic client menu screen: Title')
  for _ in range(3):ui.press('Escape')
  event('Atomic client menu screen: Title',n+1)
  open_world();event('Atomic GUI ordinary frame ready:',2)
  count=lines().count('Atomic camera:');before=worldfiles();ui.press('F5');ui.press('F6');assert lines().count('Atomic camera:')==count
  ui.press('p');event('Atomic camera: Follow',2);assert worldfiles()==before
  save_quit();after=worldfiles();assert {k:v[1] for k,v in after.items()}=={k:v[1] for k,v in saved.items()}
  (out/'native-controls.json').write_text(json.dumps({'f5_cycle':['Follow','Front','Eyes'],'f6_alone_no_switch':True,'rebound':'P','f5_did_not_write':True,'save_and_return_reopened':True}))
 finally:
  print('\n'.join(x for x in lines().splitlines() if 'game texture' not in x)[-7000:]);os.killpg(child.pid,signal.SIGTERM);child.wait(timeout=12)
