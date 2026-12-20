"""Additional Java 26.3 facts for the offline catalogue, not runtime gameplay."""
import argparse
from collections import Counter
import hashlib
from io import BytesIO
import json
import math
from pathlib import Path
import re
import sys
import zipfile

from java263_catalog import KEY, RELEASE, CatalogError, dense, names, read_json, require, tag_graph


class Unsupported(ValueError):
    """A known record carries a part the current reference schema cannot describe."""


def checked_keys(value, keys, label):
    require(isinstance(value, dict), f"{label} must be an object")
    if extra := sorted(value.keys() - set(keys)):
        raise Unsupported(f"{label} has unsupported fields: {', '.join(extra)}")


def number(v, label, lo, hi, *, integer=False):
    valid = (type(v) is int) if integer else (type(v) in (int, float))
    require(valid and lo <= v <= hi and math.isfinite(v), f"out of range {label}")
    return v


def boolean(v, label):
    require(type(v) is bool, f"invalid {label} flag")
    return v


def enum(v, values, label):
    require(isinstance(v, str), f"invalid {label}")
    if v not in values:
        raise Unsupported(f"unsupported {label}: {v}")
    return v


def identifier(v, label):
    require(isinstance(v, str) and KEY.fullmatch(v), f"invalid {label} identifier")
    return v


def reference(v, values, label):
    identifier(v, label)
    require(v in values, f"unknown {label}: {v}")
    return v


def selector(v, values, tags, label):
    if isinstance(v, str):
        if v.startswith("#"):
            return {"tag": reference(v[1:], tags, f"{label} tag")}
        return {"values": [reference(v, values, label)]}
    require(isinstance(v, list) and 0 < len(v) <= 4096, f"invalid {label} selector")
    members = [reference(x, values, label) for x in v]
    require(len(set(members)) == len(members), f"duplicate member in {label} selector")
    return {"values": sorted(members)}


def optional(row, name, parse):
    return parse(row[name]) if name in row else None


def strict_array(arr, label, limit):
    require(isinstance(arr, list) and len(arr) <= limit, f"invalid {label} list")
    return arr


def normalize_sound(v, context):
    if not isinstance(v, str):
        raise Unsupported("inline sound definition")
    return reference(v, context["sounds"], "sound")


def decode_effect(row, context):
    require(isinstance(row, dict), "consume effect must be an object")
    effect_type = row.get("type")
    require(isinstance(effect_type, str) and re.fullmatch(r"[a-z0-9_.-]+:[a-z0-9_./-]+", effect_type),
            "invalid consume effect type identifier")
    namespace, kind = effect_type.split(":", 1)
    if namespace != "minecraft":
        raise Unsupported(f"unsupported consume effect type: {effect_type}")
    if kind == "apply_effects":
        checked_keys(row, ("type", "probability", "effects"), kind)
        probability = optional(row, "probability", lambda v: number(v, "probability", 0, 1))
        values = []
        for v in strict_array(row.get("effects"), "effect applications", 256):
            checked_keys(v, ("id", "amplifier", "duration", "ambient", "show_particles", "show_icon"), "effect")
            values.append({
                "effect": reference(v.get("id"), context["effects"], "effect"),
                "amplifier": optional(v, "amplifier", lambda n: number(n, "effect amplifier", 0, 255, integer=True)),
                "duration_ticks": optional(v, "duration", lambda n: number(n, "effect duration", -1, 2**31 - 1, integer=True)),
                "ambient": optional(v, "ambient", lambda x: boolean(x, "effect ambient")),
                "particles": optional(v, "show_particles", lambda x: boolean(x, "effect particles")),
                "icon": optional(v, "show_icon", lambda x: boolean(x, "effect icon")),
            })
        return {"kind": kind, "probability": probability, "values": values}
    if kind == "remove_effects":
        checked_keys(row, ("type", "effects"), kind)
        return {"kind": kind, "selector": selector(row.get("effects"), context["effects"], context["effect_tags"], "removable effect")}
    if kind == "clear_all_effects":
        checked_keys(row, ("type",), kind)
        return {"kind": kind}
    if kind == "teleport_randomly":
        checked_keys(row, ("type", "diameter"), kind)
        return {"kind": kind, "diameter": optional(row, "diameter", lambda v: number(v, "teleport diameter", 0, 4096))}
    if kind == "play_sound":
        checked_keys(row, ("type", "sound"), kind)
        return {"kind": kind, "sound": normalize_sound(row.get("sound"), context)}
    raise Unsupported(f"unsupported consume effect type: {kind}")


def normalize_consumable(row, context):
    checked_keys(row, ("on_consume_effects", "animation", "sound", "has_consume_particles", "consume_seconds"), "consumable")
    return {
        "seconds": optional(row, "consume_seconds", lambda v: number(v, "consumption seconds", 0, 86400)),
        "animation": optional(row, "animation", lambda v: enum(v, ("none", "eat", "drink", "block", "bow", "spear", "crossbow", "spyglass", "toot_horn", "brush", "bundle"), "consumption animation")),
        "sound": optional(row, "sound", lambda v: normalize_sound(v, context)),
        "particles": optional(row, "has_consume_particles", lambda v: boolean(v, "consume particles")),
        "effects": [decode_effect(v, context) for v in strict_array(row["on_consume_effects"], "consume effects", 256)] if "on_consume_effects" in row else None,
    }


EQUIPMENT_SLOTS = ("mainhand", "offhand", "feet", "legs", "chest", "head", "body", "saddle")
MODIFIER_SLOTS = (*EQUIPMENT_SLOTS, "any", "hand", "armor")


def normalize_equippable(row, context):
    flag_keys = ("swappable", "can_be_sheared", "equip_on_interact", "damage_on_hurt", "dispensable")
    checked_keys(row, ("slot", "asset_id", "camera_overlay", "equip_sound", "allowed_entities", "shearing_sound", *flag_keys), "equippable")
    return {
        "slot": enum(row.get("slot"), EQUIPMENT_SLOTS, "equipment slot"),
        "wearers": optional(row, "allowed_entities", lambda v: selector(v, context["entities"], context["entity_tags"], "equipment wearer")),
        "asset_key": optional(row, "asset_id", lambda v: identifier(v, "equipment asset")),
        "camera_overlay_key": optional(row, "camera_overlay", lambda v: identifier(v, "camera overlay")),
        "equip_sound": optional(row, "equip_sound", lambda v: normalize_sound(v, context)),
        "shearing_sound": optional(row, "shearing_sound", lambda v: normalize_sound(v, context)),
        **{name: optional(row, name, lambda v: boolean(v, name)) for name in flag_keys},
    }


def normalize_remainder(row, context):
    checked_keys(row, ("id", "count"), "consumption remainder")
    return {
        "context": "consumption",
        "item": reference(row.get("id"), context["items"], "consumption remainder item"),
        "count": optional(row, "count", lambda v: number(v, "consumption remainder count", 1, 99, integer=True)),
    }


def normalize_modifiers(values, context):
    out = []
    identities = set()
    for v in strict_array(values, "attribute modifiers", 256):
        checked_keys(v, ("id", "type", "amount", "operation", "slot", "display"), "attribute modifier")
        ident = identifier(v.get("id"), "modifier")
        attribute = reference(v.get("type"), context["attributes"], "modifier attribute")
        slot = optional(v, "slot", lambda s: enum(s, MODIFIER_SLOTS, "modifier slot"))
        identity = (ident, attribute, slot)
        require(identity not in identities, "duplicate item attribute modifier")
        identities.add(identity)
        out.append({
            "id": ident,
            "attribute": attribute,
            "amount": number(v.get("amount"), "attribute amount", -1e9, 1e9),
            "operation": enum(v.get("operation"), ("add_value", "add_multiplied_base", "add_multiplied_total"), "attribute operation"),
            "slot": slot,
            "has_uninterpreted_display": "display" in v,
        })
    return out


def normalize_repairable(row, context):
    checked_keys(row, ("items",), "repairable")
    return selector(row.get("items"), context["items"], context["item_tags"], "repair item")


def normalize_resistant(row, context):
    checked_keys(row, ("types",), "damage resistant")
    return selector(row.get("types"), context["damage"], context["damage_tags"], "damage type")


def normalize_enchantable(row, _context):
    checked_keys(row, ("value",), "enchantable")
    return number(row.get("value"), "enchantability", 0, 2**31-1, integer=True)


MEMBERS = {
    "version": "constants.json", "items": "item.json", "effects": "mob_effect.json",
    "attributes": "attribute.json", "entities": "entity_type.json", "damage": "damage_type.json",
    "sounds": "sound_event.json", "item_tags": "tags/item.json", "entity_tags": "tags/entity_type.json",
    "damage_tags": "tags/damage_type.json",
}
PARSERS = {
    "consumable": normalize_consumable, "equippable": normalize_equippable,
    "use_remainder": normalize_remainder, "attribute_modifiers": normalize_modifiers,
    "repairable": normalize_repairable, "damage_resistant": normalize_resistant,
    "enchantable": normalize_enchantable,
}


def registry_group(source, group):
    rows = source[group]
    require(isinstance(rows, dict) and len(rows) <= 64 * 1024, f"invalid {group} registry")
    for item in rows:
        identifier(item, f"{group} key")
    return rows


def build_facts(source):
    ver = source["version"]
    require((ver.get("name"), ver.get("protocol"), ver.get("world")) == RELEASE,
            "item facts require exactly Java 26.3 / 777 / 5023")
    groups = {k: registry_group(source, k) for k in (
        "items", "effects", "attributes", "entities", "damage", "sounds"
    )}
    require(set(names(source["item_keys"], "item")) == set(groups["items"]), "item key comparison disagrees")
    require(set(names(source["effect_keys"], "effect")) == set(groups["effects"]), "effect key comparison disagrees")
    context = {k: set(v) for k, v in groups.items()}
    for tag_group, value_group in (("item_tags", "items"), ("entity_tags", "entities"), ("damage_tags", "damage")):
        context[tag_group] = set(tag_graph(source[tag_group], context[value_group]))
    context["effect_tags"] = set()  # The pinned artefact has no mob-effect tag table.

    item_rows = {}
    counts = {k: Counter({"seen": 0, "normalized": 0, "unsupported": 0}) for k in PARSERS}
    omitted = Counter()
    nonempty_modifiers = 0
    explicit_consume_duration = 0
    consume_effect_records = 0
    for item, row in sorted(groups["items"].items()):
        result = {}
        components = row["components"]
        require(isinstance(components, dict), f"invalid components for {item}")
        for comp, parse in PARSERS.items():
            raw_key = "minecraft:" + comp
            if raw_key not in components:
                continue
            counts[comp]["seen"] += 1
            try:
                value = parse(components[raw_key], context)
            except Unsupported as exc:
                counts[comp]["unsupported"] += 1
                omitted[f"{comp}: {exc}"] += 1
                result[comp] = {"status": "unsupported_component_shape"}
            else:
                counts[comp]["normalized"] += 1
                result[comp] = {"status": "reference_component_not_measured", "value": value}
                if comp == "attribute_modifiers":
                    nonempty_modifiers += bool(value)
                if comp == "consumable":
                    explicit_consume_duration += value["seconds"] is not None
                    consume_effect_records += bool(value["effects"])
        if result:
            item_rows[item] = result

    effects = {k: {
        "wire_id": number(v["id"], "effect wire id", 0, 2**31 - 1, integer=True),
        "instantaneous": boolean(v["instantaneous"], "instantaneous"),
        "status": "reference_registry_fact_not_measured",
    } for k, v in sorted(groups["effects"].items())}
    attributes = {}
    for k, v in sorted(groups["attributes"].items()):
        lo = number(v["minValue"], "attribute minimum", -1e39, 1e39)
        hi = number(v["maxValue"], "attribute maximum", lo, 1e39)
        attributes[k] = {
            "wire_id": number(v["id"], "attribute wire id", 0, 2**31 - 1, integer=True),
            "minimum": lo, "maximum": hi,
            "default": number(v["defaultValue"], "attribute default", lo, hi),
            "client_sync": boolean(v["clientSync"], "attribute sync"),
            "status": "reference_registry_fact_not_measured",
        }
    dense([v["wire_id"] for v in effects.values()], "effect wire IDs")
    dense([v["wire_id"] for v in attributes.values()], "attribute wire IDs")
    return {
        "schema_version": 1,
        "target": {"edition": "java", "version": RELEASE[0], "protocol": RELEASE[1], "data_version": RELEASE[2]},
        "items": item_rows, "effects": effects, "attributes": attributes,
        "unsupported_groups": dict(sorted(omitted.items())),
        "coverage": {
            "items": len(groups["items"]), "components": {k: dict(v) for k, v in counts.items()},
            "explicit_consume_duration": explicit_consume_duration,
            "consume_effect_records": consume_effect_records,
            "nonempty_modifiers": nonempty_modifiers,
            "effects": len(effects), "instantaneous_effects": sum(v["instantaneous"] for v in effects.values()),
            "attributes": len(attributes), "gameplay_measurements": 0,
        },
    }


def read_pinned(root, info):
    name = info["file"]
    require(Path(name).name == name, "manifest input must have a basename")
    path = root / name
    require(path.is_file() and path.stat().st_size <= 16 * 1024 * 1024, f"invalid bounded input for {name}")
    with path.open("rb") as f:
        raw = f.read(16 * 1024 * 1024 + 1)
    require(hashlib.sha256(raw).hexdigest() == info["sha256"], f"pinned hash mismatch for {name}")
    return raw


def exact_source(source_dir, manifest):
    source = {}
    inputs = manifest["inputs"]
    for field in ("item_keys", "effect_keys"):
        source[field] = read_json(read_pinned(source_dir, inputs[field]))
    payload = read_pinned(source_dir, inputs["minestom_data"])
    with zipfile.ZipFile(BytesIO(payload)) as z:
        records = z.namelist()
        require(len(set(records)) == len(records), "duplicate archive names")
        for field, member in MEMBERS.items():
            name = f"net/minestom/data/{member}"
            info = z.getinfo(name)
            require(not info.is_dir() and info.file_size < 24 * 1024 * 1024, f"invalid member length: {member}")
            source[field] = read_json(z.read(info))
    return source


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True, help="new JSON report outside the repository")
    args = parser.parse_args()
    tool_dir = Path(__file__).resolve().parent
    try:
        require(not args.output.resolve().is_relative_to(tool_dir.parent), "fact report cannot be written inside the repository")
        manifest = read_json((tool_dir / "java263_sources.json").read_bytes())
        out = build_facts(exact_source(args.source_dir, manifest))
        out["provenance"] = {
            "policy": "offline factual reference, no runtime, no raw source redistribution",
            "inputs": {k: {field: v for field, v in manifest["inputs"][k].items() if field != "members"}
                       for k in ("minestom_data", "item_keys", "effect_keys")},
            "members": {k: f"net/minestom/data/{v}" for k, v in sorted(MEMBERS.items())},
        }
        with args.output.open("x", encoding="utf-8", newline="\n") as f:
            json.dump(out, f, ensure_ascii=False, sort_keys=True, allow_nan=False, separators=(",", ":"))
            f.write("\n")
        print(json.dumps(out["coverage"], sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError, zipfile.BadZipFile) as exc:
        print(f"item facts rejected: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
