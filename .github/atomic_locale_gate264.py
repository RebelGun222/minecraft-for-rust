"""Gate RU labels by uniting real drawings from three separate native play paths.

Compare the receipts independently with the exact target build's three pinned
public metadata/locale objects. Never use application strings as the reference.
No version JAR, stock texture, game sound or soundtrack is fetched or retained.
"""
import collections
import importlib.util
import json
import sys
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(_ROOT / "tools/menu-locale264"))
import verify as source


def join(*sets):
    actual = collections.defaultdict(set)
    for observed in sets:
        for key, values in observed.items():
            actual[key].update(values)
    return actual


def run(ordinary, targeted, *, read=source.fetch_online):
    ordinary, targeted = Path(ordinary), Path(targeted)
    mapping = source.load_map(source.DEFAULT_MAP)
    normal = source.observed_receipt_json(ordinary / 'menu-outcomes.json',mapping)
    creative = source.observed_receipt_json(ordinary / 'creative-view-bobbing' / 'creative-43-menu-receipts.json',mapping)
    named = source.observed_tsv(targeted / 'ru-observed.tsv',mapping)
    detail=json.loads(source.read_bounded(targeted/'ru-label-outcomes.json',source.MAX_INPUT))
    label_data,tip_data=detail['observed_labels'],detail['observed_tooltips']
    assert detail['tooltip_proof'] is True and len(label_data)==5 and len(tip_data)==4
    recovered = {(i,'label'):{a['label']} for i,a in label_data.items()}
    recovered.update({(i,'tooltip'):{a['value']} for i,a in tip_data.items()})
    assert len(recovered)==9 and named==recovered, 'mismatching native targeted observations'
    paired = source.compare(mapping,source.verify_bundle(read),join(normal,creative,named))
    print(json.dumps(paired,ensure_ascii=False,sort_keys=True))
    (targeted/'ru-source-audit.json').write_text(json.dumps(paired,ensure_ascii=False,indent=2),encoding='utf-8')
    return paired['mapped']==49 and paired['matched']==49 and not any(paired[k] for k in ('mismatch','unobserved','missing_source_key'))


if __name__=='__main__':
    if len(sys.argv)!=3:
        raise SystemExit('usage: atomic_locale_gate264.py NORMAL_MENU_EVIDENCE TEMPORARY_RU_LABEL_EVIDENCE')
    raise SystemExit(0 if run(sys.argv[1],sys.argv[2]) else 1)
