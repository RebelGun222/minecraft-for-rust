#!/usr/bin/env python3
"""Opt-in exact RU menu-label provenance audit. No runtime game dependency."""
from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import re
import ssl
import stat
import sys
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import urlsplit

DEFAULT_MAP = Path(__file__).resolve().parents[2] / "docs/menus/locale-keys264.tsv"
MAX_INPUT = 32 * 1024 * 1024
PREFIX = "Atomic menu frame: "
ID = re.compile(r"[A-Za-z0-9_.-]{1,120}\Z")
FIELDS = frozenset(("label", "tooltip"))


@dataclass(frozen=True)
class Pin:
    filename: str
    url: str
    sha1: str
    size: int


VERSION = Pin("26.4.json",
              "https://piston-meta.mojang.com/v1/packages/939140a66838424aa7b3e2e2457bdfba2577f29c/26.4.json",
              "939140a66838424aa7b3e2e2457bdfba2577f29c", 47942)
INDEX = Pin("36.json",
            "https://piston-meta.mojang.com/v1/packages/0ce67b61b37acccf33b9851b92095c2b8343f9a9/36.json",
            "0ce67b61b37acccf33b9851b92095c2b8343f9a9", 626816)
RU = Pin("ru_ru.json",
         "https://resources.download.minecraft.net/6d/6daa46d0e8f5cbaa19d34002cb291ffc48a2a220",
         "6daa46d0e8f5cbaa19d34002cb291ffc48a2a220", 788847)
PINS = (VERSION, INDEX, RU)


class ValidationError(ValueError):
    pass


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise ValidationError("redirect forbidden for pinned source")


def pinned_json(raw: bytes, pin: Pin) -> dict:
    if len(raw) != pin.size:
        raise ValidationError(f"{pin.filename}: byte size mismatch")
    if hashlib.sha1(raw).hexdigest() != pin.sha1:
        raise ValidationError(f"{pin.filename}: SHA1 mismatch")
    try:
        doc = json.loads(raw)
    except (UnicodeError, json.JSONDecodeError):
        raise ValidationError(f"{pin.filename}: invalid JSON") from None
    if not isinstance(doc, dict):
        raise ValidationError(f"{pin.filename}: expected JSON object")
    return doc


def read_bounded(path: Path, limit: int) -> bytes:
    # No directory scan or symlink follow (for cache and local QA inputs).
    if not stat.S_ISREG(path.lstat().st_mode):
        raise ValidationError("expected a regular input file")
    with path.open("rb") as f:
        raw = f.read(limit + 1)
    if len(raw) > limit:
        raise ValidationError("input exceeds byte limit")
    return raw


def fetch_online(pin: Pin) -> bytes:
    # Only these three immutable public objects are ever requested. A supplied
    # TSV, manifest or JSON cannot expand the fetch allowlist.
    if pin not in PINS:
        raise ValidationError("source not allowlisted")
    url = urlsplit(pin.url)
    if (url.scheme != "https" or url.netloc not in
            ("piston-meta.mojang.com", "resources.download.minecraft.net")
            or url.query or url.fragment):
        raise ValidationError("unexpected pinned source URL")
    opener = urllib.request.build_opener(
        NoRedirect(), urllib.request.HTTPSHandler(context=ssl.create_default_context()))
    req = urllib.request.Request(pin.url, headers={"User-Agent": "Atomic-menu-locale-QA/1",
                                                    "Accept-Encoding": "identity"})
    with opener.open(req, timeout=20) as r:
        if r.geturl() != pin.url or r.status != 200:
            raise ValidationError("unexpected pinned source response")
        # Cap reads even if a server omitted or lied about Content-Length.
        length = r.headers.get("Content-Length")
        if length is not None and length != str(pin.size):
            raise ValidationError(f"{pin.filename}: response length mismatch")
        if r.headers.get("Content-Encoding", "identity").lower() != "identity":
            raise ValidationError(f"{pin.filename}: unexpected content encoding")
        return r.read(pin.size + 1)


def verify_bundle(read, pins=PINS):
    # The dependency pointers are checked as well as every byte digest. Tests
    # can use synthetic objects; only the CLI's fixed online reader does I/O.
    version, index, ru = pins
    meta = pinned_json(read(version), version)
    asset = meta.get("assetIndex")
    if (meta.get("id") != "26.4" or meta.get("type") != "release"
            or not isinstance(asset, dict) or asset.get("id") != "36"
            or asset.get("url") != index.url or asset.get("sha1") != index.sha1
            or asset.get("size") != index.size):
        raise ValidationError("26.4 release metadata does not bind pinned index 36")
    index_doc = pinned_json(read(index), index)
    objects = index_doc.get("objects")
    entry = objects.get("minecraft/lang/ru_ru.json") if isinstance(objects, dict) else None
    if (not isinstance(entry, dict) or entry.get("hash") != ru.sha1
            or entry.get("size") != ru.size):
        raise ValidationError("index 36 does not bind pinned RU object")
    return pinned_json(read(ru), ru)


def rows(path: Path, expected):
    try:
        text = read_bounded(path, MAX_INPUT).decode("utf-8-sig")
        reader = csv.DictReader(io.StringIO(text), delimiter="\t", strict=True)
        if reader.fieldnames != list(expected):
            raise ValidationError("unexpected TSV columns")
        for row in reader:
            if None in row or any(v is None for v in row.values()):
                raise ValidationError("malformed TSV row")
            yield row
    except (UnicodeError, csv.Error):
        raise ValidationError("invalid UTF-8 TSV") from None


def load_map(path: Path):
    result = {}
    for row in rows(path, ("id", "field", "translation_key")):
        k = (row["id"], row["field"])
        key = row["translation_key"]
        if not ID.fullmatch(k[0]) or k[1] not in FIELDS or not ID.fullmatch(key):
            raise ValidationError("invalid mapping id/field/key")
        if k in result:
            raise ValidationError("duplicate mapping id/field")
        result[k] = key
    if not result:
        raise ValidationError("empty mapping")
    return result


def observed_tsv(path: Path, mapping):
    result = {}
    for row in rows(path, ("id", "field", "value")):
        k = (row["id"], row["field"])
        if k in mapping:
            result.setdefault(k, set()).add(row["value"])
    return result


def collect_observed(frames, mapping):
    result = {}
    for frame in frames:
        if not isinstance(frame, dict) or frame.get("language") != "ru":
            continue
        controls = frame.get("controls")
        if not isinstance(controls, list):
            continue
        for control in controls:
            if not isinstance(control, dict) or not isinstance(control.get("id"), str):
                continue
            for field in FIELDS:
                k = (control["id"], field)
                value = control.get(field)
                if k in mapping and isinstance(value, str):
                    result.setdefault(k, set()).add(value)
    return result


def observed_receipts(path: Path, mapping):
    def frames():
        for line in read_bounded(path, MAX_INPUT).decode("utf-8", errors="replace").splitlines():
            if not line.startswith(PREFIX):
                continue
            try:
                yield json.loads(line[len(PREFIX):])
            except json.JSONDecodeError:
                # An incomplete log line is never a proof.
                continue
    return collect_observed(frames(), mapping)


def observed_receipt_json(path: Path, mapping):
    try:
        raw = json.loads(read_bounded(path, MAX_INPUT))
    except (UnicodeError, json.JSONDecodeError):
        raise ValidationError("invalid native receipt JSON") from None
    frames = raw.get("frames") if isinstance(raw, dict) else raw
    if not isinstance(frames, list):
        raise ValidationError("expected native frame list")
    return collect_observed(frames, mapping)


def compare(mapping, language, observed=None):
    # Never return/print the official dictionary or observed payload. A string
    # must match intact: no Unicode ellipsis normalization, casefold or trim.
    report = {"mapped": len(mapping), "matched": 0, "mismatch": 0,
              "unobserved": 0, "missing_source_key": 0, "issues": []}
    for (identifier, field), key in mapping.items():
        expected = language.get(key)
        if not isinstance(expected, str):
            category = "missing_source_key"
        elif observed is None:
            continue
        elif (identifier, field) not in observed:
            category = "unobserved"
        elif observed[(identifier, field)] != {expected}:
            category = "mismatch"
        else:
            report["matched"] += 1
            continue
        report[category] += 1
        if category != "unobserved":
            report["issues"].append({"id": identifier, "field": field,
                                     "translation_key": key, "reason": category})
    report["verified_source_keys"] = report["mapped"] - report["missing_source_key"]
    return report


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--map", type=Path, default=DEFAULT_MAP)
    source = p.add_mutually_exclusive_group()
    source.add_argument("--online", action="store_true", help="explicitly GET three pinned public JSON objects")
    source.add_argument("--offline-dir", type=Path, help="read the three exact filenames from an existing external QA cache; no writes/network")
    source.add_argument("--list-keys", action="store_true", help="show mapped semantic IDs/fields/keys only; no source fetch")
    observation = p.add_mutually_exclusive_group()
    observation.add_argument("--receipts", type=Path, help="actual native log with Atomic menu frame receipts")
    observation.add_argument("--receipt-json", type=Path, help="native menu-outcomes.json or menu-receipts.json frame list")
    observation.add_argument("--observed-tsv", type=Path, help="UTF-8 TSV of actual observed RU label/tooltip values, not expected values")
    p.add_argument("--require-complete", action="store_true", help="fail on missing mapped visible evidence, including tooltips")
    args = p.parse_args(argv)
    try:
        mapping = load_map(args.map)
        if args.list_keys:
            if args.receipts or args.receipt_json or args.observed_tsv or args.require_complete:
                p.error("--list-keys does not compare observations")
            print("id\tfield\ttranslation_key")
            for (identifier, field), key in mapping.items():
                print(f"{identifier}\t{field}\t{key}")
            return 0
        if not args.online and args.offline_dir is None:
            p.error("choose --online, --offline-dir, or --list-keys explicitly")
        if args.require_complete and not (args.receipts or args.receipt_json or args.observed_tsv):
            p.error("--require-complete requires observations")
        read = fetch_online if args.online else (
            lambda pin: read_bounded(args.offline_dir / pin.filename, pin.size))
        lang = verify_bundle(read)
        observed = (observed_receipts(args.receipts, mapping) if args.receipts else
                    observed_receipt_json(args.receipt_json, mapping) if args.receipt_json else
                    observed_tsv(args.observed_tsv, mapping) if args.observed_tsv else None)
        report = compare(mapping, lang, observed)
        report["mode"] = "comparison" if observed is not None else "source-keys-only"
        report["source_objects_verified"] = 3
        print(json.dumps(report, ensure_ascii=True, separators=(",", ":")))
        failed = (report["missing_source_key"] or report["mismatch"]
                  or (observed is not None and not (report["matched"] or report["mismatch"]))
                  or (args.require_complete and report["unobserved"]))
        return int(bool(failed))
    except (ValidationError, OSError, urllib.error.URLError) as error:
        # Avoid dumping remote content or native log text through exceptions.
        print(f"Locale audit failed: {error if isinstance(error, ValidationError) else type(error).__name__}",
              file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
