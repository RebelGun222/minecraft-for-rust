"""CI-only Atomic test fixtures: never reads proprietary or user resource files."""
from __future__ import annotations

import argparse
from hashlib import sha256
import json
from pathlib import Path
import struct
import zipfile
import zlib

CANONICAL = "Faithful 32x - 26.3.zip"
DUPLICATE = "Faithful 32x - 26.3 (2).zip"
CONTENTS = {
    "block/oak_planks": (140, 82, 230),
    "block/cobblestone": (20, 200, 190),
    "block/crafting_table_top": (67, 230, 34),
    "block/crafting_table_front": (47, 186, 27),
    "block/crafting_table_side": (36, 166, 48),
    "block/coal_ore": (237, 27, 207),
    "block/iron_ore": (29, 216, 205),
    "item/stick": (252, 216, 8),
    "item/coal": (230, 35, 185),
    "item/raw_iron": (48, 191, 230),
    "item/wooden_pickaxe": (240, 160, 35),
    "item/stone_pickaxe": (236, 177, 69),
}
MINERAL_CONTENTS = {
    "block/coal_block": (215, 54, 70),
    "block/iron_block": (232, 34, 111),
    "block/raw_iron_block": (67, 159, 249),
}
PREFIX = "assets/minecraft/textures/"


def _png_chunk(kind: bytes, content: bytes) -> bytes:
    return struct.pack(">I", len(content)) + kind + content + struct.pack(
        ">I", zlib.crc32(kind + content)
    )


def image(color: tuple[int, int, int]) -> bytes:
    width = height = 32
    # Lossless 2x2 checker part of each synthetic PNG; alpha is deliberately opaque
    # for the world render witness, while Rust decoder tests cover alpha retained.
    rows = bytearray()
    for y in range(height):
        rows.append(0)
        for x in range(width):
            shade = 9 if (x // 2 + y // 2) % 2 else 0
            rows.extend([max(0, v - shade) for v in color] + [255])
    return (
        b"\x89PNG\r\n\x1a\n"
        + _png_chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
        + _png_chunk(b"IDAT", zlib.compress(bytes(rows)))
        + _png_chunk(b"IEND", b"")
    )


def _write(path: Path, partial: bool, alternate: bool, minerals: bool = False, shared: bool = False) -> None:
    with zipfile.ZipFile(path, "w", allowZip64=False) as out:
        def entry(name: str, data: bytes) -> None:
            row = zipfile.ZipInfo(name)
            row.compress_type = zipfile.ZIP_DEFLATED
            out.writestr(row, data)

        entry("pack.mcmeta", json.dumps({"pack": {"description": "Atomic generated test pixels", "pack_format": 1}}).encode())
        for key, color in CONTENTS.items():
            if partial and key == "item/raw_iron":
                continue
            if partial and key == "block/cobblestone":
                entry(PREFIX + key + ".png", b"synthetic invalid image")
            else:
                rgb = (247, 241, 23) if alternate else color
                entry(PREFIX + key + ".png", image(rgb))
        if minerals:
            for key, color in MINERAL_CONTENTS.items():
                entry(PREFIX + key + ".png", image(color))
        if shared:
            entry(PREFIX + "block/black_concrete.png", image((48, 218, 250)))
        # Deliberately unrelated PNG: even if present, it cannot replace the menu.
        entry(PREFIX + "gui/logo.png", image((251, 1, 21)))


def generate(directory: Path, mode: str, minerals: bool = False, shared: bool = False) -> str:
    directory.mkdir(parents=True, exist_ok=True)
    primary = directory / CANONICAL
    _write(primary, partial=mode == "partial", alternate=False, minerals=minerals, shared=shared)
    _write(directory / DUPLICATE, partial=False, alternate=True, shared=shared)
    return sha256(primary.read_bytes()).hexdigest()


def main() -> None:
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("directory", type=Path)
    args.add_argument("mode", choices=("partial", "full"))
    args.add_argument("--minerals", action="store_true", help="add three optional Atomic synthetic block PNGs")
    args.add_argument("--shared", action="store_true", help="add a synthetic Creative block PNG")
    ns = args.parse_args()
    print(generate(ns.directory, ns.mode, ns.minerals, ns.shared))


if __name__ == "__main__":
    main()
