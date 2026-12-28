"""Private native candidate probe. Only temporary, original two-color fixtures.
Reads rendered menu receipts; never sends internal actions to the game.
"""
from pathlib import Path
import hashlib,io,json,zipfile
from PIL import Image
A='Amber'; B='Cobalt.zip'; COBBLE='assets/minecraft/textures/block/cobblestone.png'
def pixel(v):
    rgba=bytes([v,53,24,255])*32**2
    b=io.BytesIO();Image.frombytes('RGBA',(32,32),rgba).save(b,format='PNG');return b.getvalue(),hashlib.sha256(rgba).hexdigest()
META=json.dumps({'pack':{'description':'Atomic independent QA color','min_format':[104,0],'max_format':[104,0]}}).encode()
class Probe:
    def __init__(self,data,panel,gui,out):
        ds=list(data.rglob('resourcepacks'));assert len(ds)==1 and ds[0].resolve().is_relative_to(data.resolve()),ds
        self.root=ds[0];self.panel=panel;self.gui=gui;self.out=out
        self.doc=self.root.parent/'client-resource-packs.json';assert not self.doc.exists()
        self.a=self.root/A/COBBLE;self.a.parent.mkdir(parents=True)
        a,self.ah=pixel(113);b,self.bh=pixel(29);self.a.write_bytes(a);(self.root/A/'pack.mcmeta').write_bytes(META)
        self.b=self.root/B
        with zipfile.ZipFile(self.b,'x',zipfile.ZIP_DEFLATED)as z:z.writestr('pack.mcmeta',META);z.writestr(COBBLE,b)
        self.before=[hashlib.sha256(p.read_bytes()).hexdigest() for p in (self.a,self.b)]
    def same(self,id,pred):
        p=self.panel;mark=p.click('packs',id);return p.wait('packs',after=mark,predicate=pred)
    def row(self,m,side):
        return [r.label for r in m.controls if r.id.startswith('packs.'+side+'.') and r.id.endswith('.name')]
    def title(self):
        p=self.panel;m=p.wait('packs');assert self.row(m,'available')==[A,B] and self.row(m,'selected')==[]
        # Search is focused on opening; actual OS keystroke filters both lists.
        mark=p.mark();self.gui.press('c');p.wait('packs',after=mark,predicate=lambda m:self.row(m,'available')==[B] and m.control('packs.search').label=='c')
        mark=p.mark();self.gui.press('BackSpace');p.wait('packs',after=mark,predicate=lambda m:self.row(m,'available')==[A,B])
        self.same('packs.available.0.add',lambda m:self.row(m,'selected')==[A])
        self.same('packs.available.1.add',lambda m:self.row(m,'selected')==[B,A])
        self.same('packs.selected.1.up',lambda m:self.row(m,'selected')==[A,B])
        p.picture('packs','chosen-folder-before-zip',required=('packs.selected.0.name','packs.selected.1.name','packs.done'))
        p.open('packs','packs.done','settings');assert json.loads(self.doc.read_bytes())=={'version':1,'topFirst':[A,B]}
    def pause(self):
        p=self.panel;m=p.wait('packs');assert m.control('packs.search').label=='Search...' and self.row(m,'selected')==[A,B],('stale input or committed priority lost on entering Pause',m.control('packs.search').label,self.row(m,'selected'))
        self.same('packs.selected.0.remove',lambda m:self.row(m,'selected')==[B])
        mark=p.mark();self.gui.press('Escape');p.wait('settings',after=mark)
        assert json.loads(self.doc.read_bytes())['topFirst']==[A,B], 'Escape committed a draft'
        p.open('settings','settings.packs','packs')
        self.same('packs.selected.1.up',lambda m:self.row(m,'selected')==[B,A])
        p.picture('packs','chosen-zip-before-folder',required=('packs.selected.0.name','packs.selected.1.name','packs.done'))
        p.open('packs','packs.done','settings');assert json.loads(self.doc.read_bytes())=={'version':1,'topFirst':[B,A]}
    def uploaded(self,logs,priority):
        sha=self.ah if priority==A else self.bh
        assert 'Atomic GUI texture upload: block/cobblestone.png 32x32 rgba='+sha in logs,('selected PNG missed ordinary GPU upload',priority,sha)
        assert 'Atomic game texture: block/cobblestone.png / 32x32 / LocalPack' in logs,'not attributed to pack'
    def finish(self):
        assert self.before==[hashlib.sha256(p.read_bytes()).hexdigest() for p in (self.a,self.b)]
        (self.out/'pack-stack-receipt.json').write_text(json.dumps({'title_top_to_bottom':[A,B],'pause_top_to_bottom':[B,A],
           'actual_gpu_input_rgba':[self.ah,self.bh],'source_bytes_before_and_after':self.before,'search':True,'escape_discards':True,
           'confirmation':'native resource-screen mouse + keyboard and ordinary world close/reopen; GPU input, not a sampled world-space cobblestone block'},indent=2))
