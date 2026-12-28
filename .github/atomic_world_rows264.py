"""Cross-check actual presented rows against only the fresh CI profile's own saves."""
from pathlib import Path
import json,re,time
def check(data,menu,out,label):
    root=data.resolve()
    rows=[]
    for p in root.rglob('created/world-*/meta.json'):
        src=p.with_name('world.json')
        assert src.resolve().is_relative_to(root) and not src.is_symlink() and not p.is_symlink()
        meta=json.loads(p.read_bytes());schema=json.loads(src.read_bytes())['version']
        s=src.stat()
        rows.append((s.st_mtime_ns,str(src),meta['name'],src.parent.name,time.strftime('%d/%m/%Y, %H:%M',time.localtime(s.st_mtime)),schema,meta['mode']))
    rows.sort(key=lambda r:(-r[0],r[1]))
    result=[]
    for r in menu.controls:
        m=re.fullmatch(r'solo\.world\.(\d+)',r.id)
        if not m:continue
        n=int(m[1]);stamp,_,name,folder,when,schema,kind=rows[n]
        lang=menu.language
        mode={'survival':('Выживание','Survival'),'creative':('Творческий','Creative')}[kind][lang=='en']
        want=f'{folder} ({when})\n{mode} · Atomic v{schema}'
        assert r.enabled and r.label==name and r.detail==want,(r.id,r.label,r.detail,want,name)
        result.append({'row':n,'name':r.label,'detail':r.detail,'mtime_ns':stamp,'schema':schema})
    assert result and len(result)==min(4,len(rows))
    (out/('world-row-'+label+'.json')).write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
