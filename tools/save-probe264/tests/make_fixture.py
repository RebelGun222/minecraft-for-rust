#!/usr/bin/env python3
"""Create only a new, explicitly synthetic input directory for the inspector.

Not Java-generated and not a playable Minecraft world. Never call this on an
existing directory. The inspection binary never calls this fixture writer.
"""
import gzip
import pathlib
import struct
import sys

def named(tag, name):
    return bytes([tag]) + struct.pack(">H", len(name)) + name

def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: make_fixture.py ABSOLUTE_NEW_SYNTHETIC_DIRECTORY")
    dest = pathlib.Path(sys.argv[1])
    if not dest.is_absolute() or not dest.parent.is_dir():
        raise SystemExit("provide a new absolute directory under an existing test sandbox")
    # Refuse any existing path; do not make parents or replace files.
    dest.mkdir(exist_ok=False)
    region = dest / "dimensions" / "minecraft" / "overworld" / "region"
    region.mkdir(parents=True)
    # Independent, hand-encoded named NBT compound, not the probe's serializer.
    raw = named(10, b"") + named(10, b"Data")
    raw += named(3, b"DataVersion") + struct.pack(">i", 5136)
    raw += named(10, b"Version") + named(8, b"Name") + struct.pack(">H", 4) + b"26.4" + b"\0"
    raw += named(12, b"future_unknown") + struct.pack(">iqq", 2, -7, 42)
    raw += b"\0\0"
    (dest / "level.dat").write_bytes(gzip.compress(raw, mtime=0))
    data = bytearray(12288)
    # Region [-1,-1], local chunk [31,31] => absolute [-1,-1].
    struct.pack_into(">I", data, 4092, 0x0201)
    struct.pack_into(">I", data, 8188, 123456)
    data[8192:] = b"\xc7" * 4096  # invalid chunk sentinel, deliberately NOT NBT
    (region / "r.-1.-1.mca").write_bytes(data)
    (dest / "opaque.dat").write_bytes(b"synthetic unknown data must remain unchanged")
    print(dest)

if __name__ == "__main__":
    main()
