#!/usr/bin/env python3
"""Freeze a context-by-context menu evidence ledger from hash-pinned native archives.

Never runs the game, derives a click from visibility, or claims vanilla runtime parity.
Archive contents are test outputs from named GitHub jobs, not personal saves.
"""
import argparse
from collections import Counter, defaultdict
import csv
import gzip
import hashlib
import io
import json
import math
from pathlib import Path
import re
import sys
import zipfile
import zlib

ROOT = Path(__file__).resolve().parents[2]
DOCS = ROOT / "docs/menus"
HERE = Path(__file__).resolve().parent
INPUTS = ("controls-title-worlds264.tsv", "controls-pause-settings264.tsv")


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def read_tsv(path):
    with path.open(encoding="utf-8", newline="") as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def context(text):
    if text == "*":
        return {}
    pairs = [part.split("=", 1) for part in text.split(";")]
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("duplicate context key: " + text)
    return result


def normalized(values):
    return {k: str(v).lower() if isinstance(v, bool) else str(v) for k, v in values.items()}


def matches(required, actual):
    actual = normalized(actual)
    return all(actual.get(k) == v for k, v in normalized(required).items())


def member(pattern, value):
    # Families have an exact decimal index segment, not an arbitrary wildcard.
    expr = "\\.".join(r"(?:0|[1-9][0-9]*)" if p == "N" else re.escape(p)
                       for p in pattern.split("."))
    return re.fullmatch(expr, value) is not None


def baseline_rows(name, m, current_docs=DOCS, snapshot_dir=HERE / "baseline"):
    """Read the original bytes even in a shallow export or a newer worktree.

    The tracked gzip is a byte-for-byte snapshot of a named Git blob, not a
    replacement for the living contract. Check both independent content hashes.
    A corrupted snapshot always fails, even when the current document matches.
    """
    snapshot = snapshot_dir / (name + ".gz")
    try:
        data = gzip.decompress(snapshot.read_bytes())
    except (OSError, EOFError, zlib.error) as exc:
        raise ValueError(f"corrupt/missing pinned baseline: {name}") from exc
    sha = hashlib.sha256(data).hexdigest()
    blob = hashlib.sha1(b"blob " + str(len(data)).encode("ascii") + b"\0" + data).hexdigest()
    if sha != m["source_tables"][name] or blob != m["source_blobs"][name]:
        raise ValueError(f"pinned baseline hash mismatch: {name}")
    current = current_docs / name
    if not current.is_file() or digest(current) != sha:
        current_hash = digest(current) if current.is_file() else "missing"
        print(f"Historical audit: {name} current SHA256={current_hash}; "
              f"using pinned {m['baseline']} Git blob {blob}, SHA256={sha}. "
              "Current control changes are outside this ledger.", file=sys.stderr)
    return list(csv.DictReader(io.StringIO(data.decode("utf-8"), newline=""), delimiter="\t"))


def read_manifest(current_docs=DOCS, snapshot_dir=HERE / "baseline"):
    m = json.loads((HERE / "manifest.json").read_text())
    rows = []
    for file in INPUTS:
        for n, row in enumerate(baseline_rows(file, m, current_docs, snapshot_dir), 2):
            row.update(source_table=file, source_line=str(n))
            rows.append(row)
    keys = [(r["screen"], r["context"], r["id"]) for r in rows]
    if len(keys) != len(set(keys)):
        raise ValueError("duplicate source identity/context")
    enabled = {r["id"] for r in rows if r["decision"] == "keep" and r["enabled"] != "false"}
    if enabled != set(m["actions"]):
        raise ValueError(f"independent semantic manifest drift: {enabled ^ set(m['actions'])}")
    if {r["screen"] for r in rows} != set(m["screens"]):
        raise ValueError("screen manifest drift")
    bindings = json.loads((ROOT / "atomic-client/data/controls-java-26.4.json").read_text())["bindings"]
    expected = {"bindings." + b["id"].lower() for b in bindings}
    actual = {r["id"] for r in rows if r["id"].startswith("bindings.key.")}
    if expected != actual:
        raise ValueError(f"binding alias drift: {expected ^ actual}")
    return m, rows


def make_frame(tag, source, row, names, screenshot, prefix=""):
    screen = row["screen"]
    if row["language"] not in ("ru", "en") or not isinstance(row["context"], dict):
        raise ValueError(f"malformed frame in {tag}/{source}")
    controls = row["controls"]
    ids = [c["id"] for c in controls]
    if len(ids) != len(set(ids)):
        raise ValueError(f"duplicate controls: {tag}/{source}")
    for c in controls:
        r = c["rect"]
        if len(r) != 4 or not all(isinstance(v, (int, float)) and math.isfinite(v) for v in r) or min(r[2:]) <= 0:
            raise ValueError(f"bad rect: {tag}/{source}/{c['id']}")
        if not isinstance(c["enabled"], bool):
            raise ValueError("non-boolean enabled")
    path = prefix + row["frame"] if screenshot else source
    if path not in names:
        raise ValueError(f"claimed screenshot missing: {tag}/{path}")
    return dict(tag=tag, screen=screen, context=row["context"], lang=row["language"],
                controls=controls, path=path, source=source, screenshot=screenshot)


def archive_data(tag, spec, root):
    path = root / spec["file"]
    if digest(path) != spec["sha256"]:
        raise ValueError(f"native archive hash mismatch: {path.name}")
    frames = []
    reports = {}
    with zipfile.ZipFile(path) as archive:
        names = set(archive.namelist())
        def read_json(name):
            return json.loads(archive.read(name))
        def add(key, data, source, prefix=""):
            for i, frame in enumerate(data.get(key, [])):
                f = make_frame(tag, source, frame, names, True, prefix)
                # Actual archived PNG member, not a filename inferred from telemetry.
                with archive.open(f["path"]) as stream:
                    if stream.read(8) != b"\x89PNG\r\n\x1a\n":
                        raise ValueError(f"not PNG: {tag}/{f['path']}")
                frames.append(f)
        if spec["kind"] == "menu":
            reports["menu"] = read_json("menu-outcomes.json")
            add("frames", reports["menu"], "menu-outcomes.json")
            nested = "creative-view-bobbing/creative-view-bobbing-outcomes.json"
            if nested in names:
                reports["creative"] = read_json(nested)
                add("menu_frames", reports["creative"], nested, "creative-view-bobbing/")
        else:
            reports["extension"] = read_json("outcomes.json")
            add("ordinary_menu_frames", reports["extension"], "outcomes.json")
        for file in ("container-receipts.json", "creative-view-bobbing/container-receipts.json"):
            if file in names:
                container = read_json(file)
                prefix = file[:file.rfind("/") + 1]
                add("frames", container, file, prefix)
                for i, frame in enumerate(container.get("observed_render_receipts", [])):
                    f = make_frame(tag, file, frame, names, False)
                    f["path"] += "#observed_render_receipts[" + str(i) + "]"
                    frames.append(f)
    # Distinct screenshot entries and raw present events stay distinct; raw never becomes screenshot.
    keys = [(f["path"], f["screenshot"]) for f in frames]
    if len(keys) != len(set(keys)):
        raise ValueError(f"duplicate frames in {tag}")
    return dict(frames=frames, reports=reports, names=names, spec=spec)


MISSING = object()


def lookup(obj, path):
    for part in path.split("."):
        if not isinstance(obj, dict) or part not in obj:
            return MISSING
        obj = obj[part]
    return obj


def fact_is(actual, expected):
    if actual is MISSING:
        return False
    if expected == "present":
        return bool(actual)
    if expected == "positive":
        return isinstance(actual, (int, float)) and not isinstance(actual, bool) and actual > 0
    return type(actual) is type(expected) and actual == expected


def proofs_for(row, action, archives):
    result = []
    missing = []
    for proof in action.get("proofs", []):
        # Static context must imply the proof condition, not merely overlap it.
        if not matches(proof["context"], context(row["context"])):
            continue
        for tag in proof["runs"]:
            if tag not in archives:
                missing.append(tag + ":archive")
                continue
            a = archives[tag]
            absent = [f for f in proof["frames"] if f not in a["names"]]
            facts = [k for k,v in proof["facts"].items() if not fact_is(lookup(a["reports"], k), v)]
            if absent or facts:
                missing.append(tag + ":" + ",".join(absent + facts))
            else:
                result.append((tag, proof))
    return result, missing


def source_semantics(row, m):
    screen = m["screens"][row["screen"]]
    decision = row["decision"]
    action = m["actions"].get(row["id"], {}) if decision == "keep" and row["enabled"] != "false" else {}
    if decision != "keep":
        return dict(action="Not exposed in this context; " + row["why"], condition="not rendered",
                    persistence="not applicable", code=screen["code"], tab="N", focus="N",
                    keyboard="N (not rendered)", native_keyboard="not applicable",
                    esc_or_back="no action", esc_native="not applicable"), action
    if row["enabled"] == "false":
        return dict(action="Disabled; no route or side effect; " + row["why"],
                    condition="visible disabled; " + row.get("condition", "-"),
                    persistence="none", code=screen["code"], tab="N", focus="N (action focus)",
                    keyboard="N (disabled; skip navigation)", native_keyboard="not individually tested",
                    esc_or_back=screen["esc_or_back"], esc_native=screen["esc_native"]), action
    if screen["keyboard_mode"] == "row":
        conditional = "; only while enabled" if row["enabled"] == "-" else ""
        tab = "Y" + conditional
        focus = "Y (ordinary row by mouse / keyboard)" + conditional
        keyboard = "Y: Tab / Shift+Tab; directional arrows; Enter/Space" + conditional
        if row["id"] in ("create.name", "create.seed", "solo.search", "edit.name"):
            keyboard += "; actual field editing; Tab/Enter end edit; Ctrl+A; Esc invokes parent Back (not just field cancellation)"
        if row["id"].startswith("bindings.key."):
            keyboard += "; listening captures new key, Delete clears, Esc cancels"
        if row["screen"] == "create":
            keyboard += "; Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+1/2/3 change tab"
        if row["screen"] == "solo":
            keyboard += "; mouse wheel over list; no PageUp/PageDown handler"
        if row["screen"] == "bindings":
            keyboard += "; wheel / PageUp/PageDown list scroll only while not listening"
    elif screen["keyboard_mode"] == "container":
        tab, focus, keyboard = "N", "N (keyboard slot focus); mouse hover Y", "N: no group/slot keyboard clicks; physical mouse transactions; mapped E/Esc closes"
    else:
        tab, focus, keyboard = "N", "Y (selected palette cell); no Tab group focus", "Y: arrow/Enter and wheel/PageUp/PageDown; mapped E/Esc closes"
    if row["screen"] == "bindings" and row["id"].startswith("bindings.key."):
        tab += " (navigation suspended during capture)"
    return dict(action=action["action"], condition=action["condition"], persistence=action["persistence"],
                code=action["code"], tab=tab, focus=focus, keyboard=keyboard,
                native_keyboard=action["native_keyboard"], esc_or_back=screen["esc_or_back"],
                esc_native=screen["esc_native"]), action


def rect_text(rect):
    # Source receipts contain subpixel f32; retain enough to recover actual logical bounds.
    return ",".join(format(float(v), ".3f").rstrip("0").rstrip(".") for v in rect)


def label_observation(row, hits, locale):
    # Telemetry label metadata is not an actual tooltip draw or pixel OCR.
    if locale and locale["field"] == "tooltip":
        return "tooltip_unobserved; baseline telemetry label is not tooltip draw evidence"
    if not hits:
        return "unobserved"
    if any(c.get("kind") == "logical_slot" for f,c in hits):
        return "logical_slot_metadata_only; not localized visible text"
    checked = Counter()
    for f,c in hits:
        want = row["label_" + f["lang"]]
        if want in ("-", ""):
            continue
        checked[(f["lang"], c["label"] == want)] += 1
    if not checked:
        return "dynamic/unspecified label; not compared"
    return "; ".join(f"{lang}:{'match' if ok else 'mismatch'}={n}" for (lang,ok),n in sorted(checked.items()))


def observations(row, all_rows, frames):
    relevant = [f for f in frames if f["screen"] == row["screen"] and matches(context(row["context"]), f["context"])]
    hits = [(f,c) for f in relevant for c in f["controls"] if member(row["id"], c["id"])]
    # Compare relative receipt sequence only with simultaneously active normative kept rows.
    per_frame = []
    active_rows = [r for r in all_rows if r["screen"] == row["screen"] and r["decision"] == "keep" and r["order"].isdigit()]
    for f in relevant:
        ranked = []
        target = []
        for c in f["controls"]:
            rank = [int(r["order"]) for r in active_rows if matches(context(r["context"]), f["context"]) and member(r["id"], c["id"])]
            if len(set(rank)) > 1:
                raise ValueError("ambiguous active order: " + c["id"])
            if rank:
                idx = len(ranked)
                ranked.append(rank[0])
                if member(row["id"], c["id"]):
                    target.append(idx)
        if target:
            per_frame.append(all(all(x <= ranked[i] for x in ranked[:i]) and all(x >= ranked[i] for x in ranked[i + 1:]) for i in target))
    geometry = defaultdict(dict)
    for f,c in hits:
        key = (c["id"], f["context"].get("page", "-"), rect_text(c["rect"]))
        prior = geometry[f["tag"]].get(key)
        # Prefer a paired actual PNG where available; retain raw-only coordinates as such.
        if prior is None or f["screenshot"] and not prior["screenshot"]:
            geometry[f["tag"]][key] = f
    rects = []
    for tag, values in sorted(geometry.items()):
        for (ident,page,rect), f in sorted(values.items(), key=lambda t: str(t[0])):
            label = ident + (f"@page{page}" if page != "-" else "")
            rects.append(f"{tag}:{'PNG' if f['screenshot'] else 'RAW'}:{f['path']}#{label}=[{rect}]")
    evidence = Counter((f["tag"], "PNG" if f["screenshot"] else "RAW") for f in relevant)
    counts = Counter((f["tag"], "PNG" if f["screenshot"] else "RAW") for f in relevant if any(member(row["id"], c["id"]) for c in f["controls"]))
    enabled = Counter((f["tag"], c["enabled"]) for f,c in hits)
    if row["decision"] == "keep":
        status = "present" if hits else "missing_in_observed_context" if relevant else "unobserved_context"
    else:
        status = "unexpected_present" if hits else "absent_in_observed_context" if relevant else "absence_unobserved_context"
    actual_order = ("receipt_order_match" if all(per_frame) else "receipt_order_mismatch") if per_frame else "unobserved/not_ranked"
    lang = {f["lang"] for f,c in hits}
    expected = row["enabled"]
    if not hits:
        enabled_status = "unobserved"
    elif expected not in ("true","false"):
        enabled_status = "dynamic_states_observed; predicate not exhaustively tested"
    else:
        enabled_status = "match" if all(c["enabled"] == (expected == "true") for f,c in hits) else "mismatch"
    return dict(visibility=status, context_counts="; ".join(f"{tag}:{kind}={n}" for (tag,kind),n in sorted(evidence.items())) or "-",
                present_counts="; ".join(f"{tag}:{kind}={n}" for (tag,kind),n in sorted(counts.items())) or "-",
                languages=",".join(sorted(lang)) or "-", actual_order=actual_order,
                actual_enabled="; ".join(f"{tag}:{str(state).lower()}={n}" for (tag,state),n in sorted(enabled.items())) or "-",
                enabled_comparison=enabled_status, actual_rects=" ; ".join(rects) or "-"), hits


def audit(m, rows, archives):
    frames = [f for a in archives.values() for f in a["frames"]]
    locale = {r["id"]:r for r in read_tsv(DOCS/"locale-keys264.tsv")}
    output=[]
    for row in rows:
        semantic, action = source_semantics(row, m)
        obs, hits = observations(row, rows, frames)
        run_proofs, failures = proofs_for(row, action, archives)
        action_proofs=[(tag,p) for tag,p in run_proofs if p["kind"] in ("native_action","sampled_action")]
        hover_proofs=[(tag,p) for tag,p in run_proofs if p["kind"] == "hover_only"]
        if action_proofs and obs["visibility"] != "present":
            raise ValueError(f"action proof lacks actual control receipt: {row['id']} / {row['context']}")
        if action_proofs:
            status = "native_sampled" if any(p["kind"]=="sampled_action" for tag,p in action_proofs) else "native_action"
        elif row["decision"] != "keep":
            status = "not_exposed"
        elif row["enabled"] == "false":
            status = "unsupported_disabled"
        else:
            status = "static_only"
        def describe(proofs):
            return " ; ".join(f"{tag}:{p['via']}:{p['scope'] or 'specific direct driver route'}:{p['route'].replace(m['baseline'], archives[tag]['spec']['commit'])} [facts={json.dumps(p['facts'], ensure_ascii=False, separators=(',',':'))}; files={','.join(p['frames']) or 'outcome report'}]" for tag,p in proofs) or "-"
        key = locale.get(row["id"])
        output.append(dict(screen=row["screen"], context=row["context"], order=row["order"], id=row["id"],
                           decision=row["decision"], source_table=row["source_table"], source_line=row["source_line"],
                           reference_source=row["source"], reference_type=row["confidence"],
                           extra_sources=row.get("source_refs") or "-", screen_audit=m["screens"][row["screen"]]["audit"],
                           donor_layout=m["screens"][row["screen"]]["donor_geometry"]+"; no original Java pixel assertion",
                           expected_label_en=row["label_en"], expected_label_ru=row["label_ru"],
                           locale_field=key["field"] if key else "-", locale_key=key["translation_key"] if key else "-",
                           label_comparison=label_observation(row,hits,key),
                           expected_enabled=row["enabled"], source_condition=row.get("condition", "-"),
                           source_reason=row["why"], alias=m["aliases"].get(row["id"]+"@"+row["context"],m["aliases"].get(row["id"],"-")),
                           **obs, presence_os=",".join(sorted({archives[f["tag"]]["spec"]["os"] for f,c in hits})) or "-",
                           **semantic, action_status=status,
                           native_action_os=",".join(sorted({archives[tag]["spec"]["os"] for tag,p in action_proofs})) or "-",
                           native_action_evidence=describe(action_proofs), native_hover_evidence=describe(hover_proofs),
                           missing_proof_requirements=" ; ".join(failures) or "-"))
    return output, frames


def identity(rows):
    return {(r["screen"],r["id"]) for r in rows}


def summary(m, rows, frames, archives):
    kept = [r for r in rows if r["decision"]=="keep"]
    visible = [r for r in kept if r["visibility"]=="present"]
    eligible = [r for r in kept if r["expected_enabled"]!="false"]
    action = [r for r in eligible if r["action_status"].startswith("native_")]
    png = [f for f in frames if f["screenshot"]]
    raw = [f for f in frames if not f["screenshot"]]
    def dual(sub): return f"{len(sub)} / {len(identity(sub))}"
    lines = [
        "# Atomic 26.4: верификация экранов и элементов",
        "",
        f"Срез модели: `{m['baseline']}`. Сопоставлены две контрольные таблицы, независимая карта действий/условий и хешированные отчёты настоящих Windows/Linux GUI. Это **не** сравнение с запущенной оригинальной Java Edition и не новая сборка. Внешний донор — независимый Rust Horizon, исторические новости — факт функции, RU-локализация — официальные ключи/слова; ни один из этих источников не доказывает исходные пиксели/поведение Java.",
        "",
        "## Покрытие (строки контекста / уникальные пары экран+ID)",
        "",
        f"- Всего: **{dual(rows)}**; экранов {len(m['screens'])}.",
        *[f"- {decision}: **{dual([r for r in rows if r['decision']==decision])}**." for decision in ("keep","omit","remove")],
        f"- Keep с реальным наблюдением геометрии: **{dual(visible)}**; потенциально активные keep: **{dual(eligible)}**; с выполненным ограниченным нативным действием: **{dual(action)}**. Последняя цифра не означает, что все клавиши, варианты действий, элементы семейства и сохранение доказаны.",
        f"- Контекст с реально показанными, но отключёнными keep: **{dual([r for r in visible if r['expected_enabled']=='false'])}**. Disabled не считается реализованной функцией.",
        f"- Архивных PNG с привязанным render receipt: {len(png)}; отдельных post-present контейнерных квитанций без такой PNG-привязки: {len(raw)}. RAW не называется скриншотом. Повторные кадры/один ID в нескольких контекстах не дают новые уникальные функции.",
        "",
        "| Экран | Строк / ID | Keep строк / ID | Реально видны keep | Native action строк / ID |",
        "|---|---:|---:|---:|---:|",
    ]
    for screen in m["screens"]:
        parts=lambda sub:[r for r in sub if r["screen"]==screen]
        lines.append(f"| {screen} | {dual(parts(rows))} | {dual(parts(kept))} | {dual(parts(visible))} | {dual(parts(action))} |")
    lines += ["", "## Границы и конкретные несовпадения", "",
              "- 64 action ID из versioned таблицы назначений имеют прямые project aliases `bindings.key.*`; только 18 видимых/реализованных назначений, не 64 игровых механики. Динамические семейства `.N` — одна identity с измеренными участниками; для Creative индекс переиспользуется на каждой странице (99 показанных кубов на трёх страницах, один выбранный предмет). Перенесённый `create.commands` одновременно имеет keep(Game)/remove(More); суммы категорий по уникальным ID пересекаются.",
              "- Donor layout — относительное расположение/порядок из источника или явное отсутствие информации; actual_rects — координаты Atomic по квитанции после presentation, округление до 0.001 px, не координаты Java. Для каждого уникального сочетания archive+member+page+rect дан реальный PNG либо RAW receipt; одинаковая геометрия не считается новой функцией. Порядок сравнивается по списку реально отрисованных контролов с активными rank из таблиц, а не путём OCR или сопоставления с оригиналом.",
              "- Для обычных рядов Tab/Shift+Tab и клавиатурный фокус помечены как реализация в исходнике; отдельный native_keyboard отмечает действительно вызывавшийся путь. Контейнеры пока не реализуют официальный Java 26.4 keyboard/group focus; мышь/закрытие меню не подменяют его. Сетевые/LAN/Realms/dedicated контексты неподдержаны, отсутствие там не доказано исполнением.",
              "- Baseline pause.friends по фактической геометрии — текстовый компактный ряд, не заявленная иконка; title icon label в receipt не равен нарисованной hover-подсказке. Четыре tooltip ID отдельно остаются unobserved в этом срезе. Последний родительский отдельный официальный RU-аудит 117e Windows: 40/49 ключей без mismatches, пять русских label и четыре tooltip ещё не измерены; это не результат OCR данной таблицы.",
              "- Linux 117e armor: естественный путь (96 физических добыч) → raw copper/плавка → copper boots → chest rejection/feet → B3 [0,1,1,0] → сохранение/повторный вход → снятие/повторный вход. Доказана одна пара ботинок, не четыре набора и не защита от урона. Furnace с четырьмя слитками и Workbench видны в RAW и проверены обычным действием, но отдельно сохранение незавершённой плавки после перезапуска процесса не доказано.",
              "- Две 117e food ветки: настоящие добытые грибы/брёвна, bowl×4 и stew, обычный крафт, сохранение/повторный вход. Контейнерные RAW имеют фактические геометрии, но не связываются автоматически с произвольными PNG.",
              "- Не покрыты все bindings offsets, отдельные Edit Cancel, Reset All, открыть папку resource packs, отдельные title Language и все варианты транзакций/keyboard. В TSV отсутствие маршрута отмечено static_only, а не green. Для unsupported/omit/remove исходное решение не заменено видимостью в другом контексте.",
              "", "### Наблюдаемые несоответствия контрольным таблицам", ""]
    for key in ("visibility","actual_order","enabled_comparison","label_comparison"):
        issue=[r for r in rows if (key=="visibility" and r[key] in ("unexpected_present","missing_in_observed_context")) or
               (key!="visibility" and "mismatch" in r[key])]
        lines.append(f"- {key}: {len(issue)} строк.")
        lines.extend(f"  - {r['screen']} / `{r['id']}` / {r['context']}: {r[key]}" for r in issue[:30])
        if len(issue)>30: lines.append("  - Остальные: фильтр TSV по тому же столбцу.")
    lines+=["", "## Зафиксированные источники настоящих запусков", "",
            "Архивы не входят в git. Хеши проверяются перед чтением, каждый названный PNG проверяется как реальный ZIP member с PNG signature. Отчёты исходных native jobs, не новые запуски и не личные сейвы.", ""]
    for tag,a in archives.items():
        s=a["spec"]; p=sum(f["screenshot"] for f in a["frames"]); r=len(a["frames"])-p
        lines.append(f"- **{tag}** {s['os']}, `{s['commit']}`, [run {s['run']}, artifact {s['artifact']}]({s['url']})"+(f", job {s['job']}" if s.get("job") else "")+f"; PNG {p}, RAW {r}; SHA256 `{s['sha256']}`.")
    for tag,p in m["pending"].items():
        lines.append(f"- {tag}: {p['state']}. Не повышает покрытие.")
    lines += ["", "### Отдельное более позднее наблюдение (не включено в агрегаты выше)", "",
              "На commit `5fd65151064121393c46190b4a75e183f7252c8f` отдельный focused Linux [run 52005027638, artifact 17934034069](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/52005027638/artifacts/17934034069) подтвердил четыре реальные hover-подсказки и пять ранее недостающих RU label/Cancel. Это свидетельство после среза текущей карты, не расширяет её 571 строки, PNG/RAW счётчики и action coverage. Соответствующее focused Windows неоднозначно (пиксельный дефект/измерение border), не считается подтверждённым.",
              "", "## Воспроизводимость", "",
              "Обе исторические входные таблицы сохранены без изменения байтов в `tools/menu-verification264/baseline/*.tsv.gz` из точного commit b83bfde. Распакованный Git blob SHA-1 и SHA-256 проверяются по manifest; изменившиеся текущие `docs/menus/controls-*.tsv` сообщаются явно, но не подменяют baseline. Например, обновлённая строка pause.friends отражает поздний 5fd, а не эту карту. Git-история для воспроизведения не требуется.", "",
              "`python tools/menu-verification264/generate.py --artifacts /path/to/exact-zips --check` проверяет исходные SHA, manifest coverage, чёткие context keys и алиасы, архивные SHA, отчёты и детерминированность TSV/сводки. `--check` не запускает GUI. Пруфы содержат ссылки на драйвер и поля отчёта; тип native_sampled ограничивает вывод конкретными примерами. Источник каждого поля/состояния в исходном TSV оставлен неизменным. Для любых обновлений сначала нужен новый фактический артефакт или явный source audit.", ""]
    return "\n".join(lines)


def generate(artifact_dir):
    m, rows = read_manifest()
    archives={tag:archive_data(tag,s,artifact_dir) for tag,s in m["archives"].items()}
    ledger, frames = audit(m, rows, archives)
    return ledger, summary(m,ledger,frames,archives)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--artifacts", required=True, type=Path)
    p.add_argument("--out", type=Path, default=DOCS)
    p.add_argument("--check", action="store_true")
    args=p.parse_args()
    ledger, report=generate(args.artifacts)
    s=io.StringIO(newline="")
    w=csv.DictWriter(s,fieldnames=list(ledger[0]),delimiter="\t",lineterminator="\n")
    w.writeheader();w.writerows(ledger)
    for file, data in (("verification264.tsv",s.getvalue()),("verification264.md",report)):
        path=args.out/file
        if args.check:
            if path.read_text(encoding="utf-8") != data:
                raise SystemExit(f"generated ledger differs: {path}")
        else:
            path.write_text(data,encoding="utf-8")
    print(f"{len(ledger)} context rows / {len(identity(ledger))} screen identities")

if __name__=="__main__":
    main()
