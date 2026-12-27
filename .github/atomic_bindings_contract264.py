"""Current binding editor source contract, separate from the historical v1 audit.
Action IDs come from registered (working) Rust ACTIONS, labels from the pinned
selected 26.4 dictionary table. The supplied receipts still must prove actual
positions, per-action button pairing and exact localized text.
"""
from pathlib import Path
import csv
import json
import re
ROOT=Path(__file__).resolve().parents[1]
CATEGORIES=("movement","misc","gameplay","inventory")
VISIBLE=8
SOURCE="https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client-render/src/options_ui/layout.rs#L260-L358"
FOOTER="https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client-render/src/options_ui/layout.rs#L445-L483"
with (ROOT/'docs/menus/binding-labels-v2-264.tsv').open(encoding='utf8') as f:
    LABELS={r['id']:r for r in csv.DictReader(f,delimiter='\t')}
REGISTERED=[f'key.{name}' for name in re.findall(r'\w+\s*:\s*"([^"]+)"',
    re.search(r'actions!\s*\{(.*?)\}',(ROOT/'atomic-client/src/controls264.rs').read_text(encoding='utf-8'),re.S).group(1))]
DEFAULTS={r['id']:r['default'] for r in json.loads((ROOT/'atomic-client/data/controls-java-26.4.json').read_text(encoding='utf-8'))['bindings']}
assert REGISTERED and len(REGISTERED)==len(set(REGISTERED))
assert all(k in LABELS and LABELS[k]['category'] in CATEGORIES for k in REGISTERED)

def order(lang):
    return sorted(REGISTERED,key=lambda k:(CATEGORIES.index(LABELS[k]['category']),LABELS[k][lang]))

def visible(lang,offset):
    ordered=order(lang)
    assert 0<=offset<=max(0,len(ordered)-VISIBLE)
    return ordered[offset:offset+VISIBLE]

def context(menu):
    ids=[c.id for c in menu.controls if c.id.startswith('bindings.key.')]
    ordered=[f'bindings.{k.lower()}' for k in order(menu.language)]
    assert ids and ids[0] in ordered,('unknown visible key subscription',ids)
    offset=ordered.index(ids[0])
    assert ids==[f'bindings.{k.lower()}' for k in visible(menu.language,offset)],('noncontiguous real key list',ids)
    expected=[x for k in visible(menu.language,offset) for x in (f'bindings.{k.lower()}',f'bindings.reset.{k.lower()}')]+['bindings.reset','bindings.done']
    assert [c.id for c in menu.controls]==expected,('missing per-action reset or unexpected key control',menu.controls)
    return {'offset':offset,'scroll':offset,'binding_start':offset,'binding_layout':'v2'}

def key_label(code,lang):
    if code is None:code='key.keyboard.unknown'
    if code.startswith('key.keyboard.') and len(code.removeprefix('key.keyboard.'))==1:
        return code[-1].upper()
    return LABELS[code][lang]

def expected_controls(lang,offset):
    for k in visible(lang,offset):
        yield f'bindings.{k.lower()}',LABELS[k],True,SOURCE
        yield f'bindings.reset.{k.lower()}',LABELS['controls.reset'],None,SOURCE
    yield 'bindings.reset',LABELS['controls.resetAll'],None,FOOTER
    yield 'bindings.done',LABELS['gui.done'],True,FOOTER

def verify_pairs(controls,lang,offset):
    # Receipts bind each reset to the actual adjacent action row, not an
    # invented full-width label hit box. A root reset is independent.
    expected=list(expected_controls(lang,offset))
    assert [c['id'] for c in controls]==[e[0] for e in expected],('invalid current binding rows',controls)
    for ctrl,(_,labels,enabled,_) in zip(controls,expected):
        assert ctrl['label']==labels[lang],('wrong current localized caption',ctrl,labels[lang])
        if enabled is not None:assert ctrl['enabled']==enabled,('unexpected fixed enabled state',ctrl)
    any_changed=False
    for i,k in enumerate(visible(lang,offset)):
        action,reset=controls[2*i:2*i+2]
        ax,ay,aw,ah=action['rect'];rx,ry,rw,rh=reset['rect']
        assert ax+aw<rx and abs(ay-ry)<.05 and abs(ah-rh)<.05,('reset not adjacent',action,reset)
        if i:assert controls[2*i-2]['rect'][1]+controls[2*i-2]['rect'][3]<=ay+.03
        detail=action.get('detail','').strip()
        if detail not in ('Press a key…','Нажмите клавишу…'):
            value=detail[2:-2] if detail.startswith('[ ') and detail.endswith(' ]') else detail
            supported={key_label(None,lang),*(key_label(code,lang) for code in LABELS if code.startswith(('key.keyboard.','key.mouse.'))),*'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789'}
            assert value in supported,('raw/unknown key label',detail)
            changed=value!=key_label(DEFAULTS[k],lang)
            assert reset['enabled']==changed,('incorrect per-action reset state',k,reset,detail)
            any_changed|=changed
    root,done=controls[-2:]
    x,y,w,h=root['rect'];dx,dy,dw,dh=done['rect']
    assert x+w<dx and abs(y-dy)<.05 and abs(h-dh)<.05
    assert controls[-3]['rect'][1]+controls[-3]['rect'][3]<y
    if any_changed:assert root['enabled'],('root reset disabled with changed visible key',root)
