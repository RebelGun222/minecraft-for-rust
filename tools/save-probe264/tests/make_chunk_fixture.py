#!/usr/bin/env python3
"""Independent stdlib encoder of one synthetic internal Anvil chunk.

Not Java-generated, not a playable world, not a production save writer.
Creates only a brand-new absolute directory under a test sandbox.
"""
import gzip
import pathlib
import struct
import sys
import zlib


def named(tag, name):
    return bytes([tag]) + struct.pack(">H", len(name)) + name


def integer(name, value):
    return named(3, name) + struct.pack(">i", value)


def string(name, value):
    return named(8, name) + struct.pack(">H", len(value)) + value


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: make_chunk_fixture.py ABSOLUTE_NEW_SYNTHETIC_DIRECTORY")
    dest = pathlib.Path(sys.argv[1])
    if not dest.is_absolute() or not dest.parent.is_dir():
        raise SystemExit("provide a new absolute directory under an existing test sandbox")
    dest.mkdir(exist_ok=False)
    region = dest / "dimensions" / "minecraft" / "overworld" / "region"
    region.mkdir(parents=True)
    metadata = named(10, b"") + named(10, b"Data") + integer(b"DataVersion", 5136) + b"\0\0"
    (dest / "level.dat").write_bytes(gzip.compress(metadata, mtime=0))
    nbt = named(10, b"") + integer(b"DataVersion", 5136) + integer(b"xPos", -1) + integer(b"zPos", -1)
    nbt += named(9, b"sections") + b"\x0a" + struct.pack(">i", 2)
    # Section -4: one stateful oak_log entry, data deliberately omitted.
    nbt += named(1, b"Y") + struct.pack(">b", -4)
    nbt += named(10, b"block_states") + named(9, b"palette") + b"\x0a" + struct.pack(">i", 1)
    nbt += string(b"id", b"minecraft:oak_log") + named(10, b"properties") + string(b"axis", b"x")
    nbt += b"\0\0\0\0"
    # Section -3: two entries, alternating 4-bit indices in 256 NBT longs.
    nbt += named(1, b"Y") + struct.pack(">b", -3)
    nbt += named(10, b"block_states") + named(9, b"palette") + b"\x0a" + struct.pack(">i", 2)
    nbt += string(b"id", b"minecraft:stone") + b"\0"
    nbt += string(b"id", b"minecraft:grass_block") + b"\0"  # default snowy=false omitted
    nbt += named(12, b"data") + struct.pack(">i", 256) + struct.pack(">Q", 0x1010101010101010) * 256
    nbt += b"\0\0\0"
    payload = zlib.compress(nbt)
    assert len(payload) + 5 < 4096
    mca = bytearray(16384)
    struct.pack_into(">I", mca, 0, 0x0201)  # unrelated slot 0, invalid sentinel
    mca[8192:12288] = b"\xc7" * 4096
    struct.pack_into(">I", mca, 4092, 0x0301)  # selected slot 1023, sector 3
    struct.pack_into(">I", mca, 8188, 123456)
    struct.pack_into(">I", mca, 12288, len(payload) + 1)
    mca[12292] = 2
    mca[12293:12293 + len(payload)] = payload
    (region / "r.-1.-1.mca").write_bytes(mca)
    (region / "c.-1.-1.mcc").write_bytes(b"opaque external sentinel; never opened")
    print(dest)


if __name__ == "__main__":
    main()
