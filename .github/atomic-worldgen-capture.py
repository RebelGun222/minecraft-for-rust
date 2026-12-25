"""Exercise Create New World in an empty native profile. No data injection, probes only observe."""
import importlib.util, json, os, signal, subprocess, sys, tempfile, time
from pathlib import Path
src=Path(__file__).with_name('atomic-linux-window.py')
spec=importlib.util.spec_from_file_location('atomic_ui_driver',src)
gui=importlib.util.module_from_spec(spec);spec.loader.exec_module(gui)
exe=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();out.mkdir(exist_ok=True,parents=True)
after='--seeded' in sys.argv
def run(seed, mode):
 with tempfile.TemporaryDirectory() as td:
  home=Path(td); log=home/'events.log'
  env=dict(os.environ, HOME=td,XDG_DATA_HOME=str(home/'data'),XDG_CONFIG_HOME=str(home/'config'),XDG_CACHE_HOME=str(home/'cache'),ATOMIC_GUI_PROBE='1',LIBGL_ALWAYS_SOFTWARE='1')
  def event(s):gui.wait_for(lambda:s in log.read_text(errors='replace'),s+' not reached',100)
  with log.open('wb') as fp:child=subprocess.Popen([exe],cwd=td,env=env,stdout=fp,stderr=fp,start_new_session=True)
  try:
   launcher=gui.find('^Atomic Preview');gui.click(launcher,314,337);event('Atomic client menu screen: Title')
   win=gui.find('^Atomic Client');gui.click(win,500,328);event('Atomic client menu screen: Solo')
   def button(i):
    f=min((1000-12)/480,(680-12)/340)*.865
    x,y=36+(i%2)*208+100,77+(i//2)*35+15
    gui.click(win,round((1000-480*f)/2+x*f),round((680-340*f)/2+y*f));time.sleep(.35)
   button(3);event('Atomic client menu screen: Create')
   if after:
    button(3)
    for k in str(seed):gui.press('minus' if k=='-' else k)
    gui.press('Return')
   if mode=='survival':button(1)
   gui.frame(out,win,f'{mode}-{seed}-menu');button(8);event('Atomic client world: '+mode.title())
   if mode=='survival':event('Atomic GUI ordinary frame ready:')
   else:time.sleep(5)
   gui.frame(out,win,f'{mode}-{seed}-spawn')
   gui.press('w',1.8);gui.frame(out,win,f'{mode}-{seed}-walk')
   save=next((home/'data').rglob('created/world-0001/world.json'))
   j=json.loads(save.read_bytes());w=j.get('world',j); g=w.get('terrain',{})
   if after:assert g.get('seed')==seed and g['version']==1, (g,seed)
   elif mode=='creative':assert len(w['blocks'])==1024 and all(b[1]==0 for b in w['blocks'])
   metrics={'seed':seed if after else None,'mode':mode,'outer':j['version'],'inner':w['version'],'num_saved_cells':len(w['blocks']),'base':g,'launch_path':'Atomic Play > Singleplayer > Create New World > Create'}
   if not after and mode=='survival':
    topo={(x,z):max(y for xx,y,zz in verts) for (x,z),verts in __import__('itertools').groupby(sorted(w['blocks'],key=lambda p:(p[0],p[2])), key=lambda p:(p[0],p[2]))}
    metrics['highest_blocks']=dict(__import__('collections').Counter(topo.values()))
   print(metrics,flush=True)
   (out/f'{mode}-{seed}-route.json').write_text(json.dumps(metrics,indent=2))
  finally:
   print(log.read_text(errors='replace')[-3500:],flush=True)
   try:os.killpg(child.pid,signal.SIGTERM)
   except ProcessLookupError:pass
   child.wait(timeout=12)
for seed,mode in ([(42,'survival'),(43,'creative'),(-2026,'survival')] if after else [(0,'creative'),(0,'survival')]):run(seed,mode)
