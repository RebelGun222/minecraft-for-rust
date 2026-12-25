#!/usr/bin/env python3
"""Offline oracle for sixteen MIT ore tiles and thirteen mineral-item sprites (never reads game assets).

Usage: python tools/ore-visual264/reference.py [--items] ORIGINAL_TEXTURE ORIGINAL_BLOCK
The two files must be original bytes of the exact source pin; no network.
Run the unmodified original paint() through a wrapper inside the same Rust
module. Unrelated material-drop/item module is stubbed with a panic, so this
runner cannot accidentally claim bytes from an unsupported donor path.
"""
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HASHES = (
    "d24a6e0fa3e1f33142a82128a6c89317824b305436f62ca6b5bcc954b9ffbd7c",
    "9021898f43c104cd5ef601785229e4083071ab73654aa695625e121012252231",
)
# Explicit names (not inferred from order or tile appearance).
ORES = (
    ("coal_ore", "COAL"),
    ("iron_ore", "IRON"),
    ("copper_ore", "COPPER"),
    ("gold_ore", "GOLD"),
    ("redstone_ore", "REDSTONE"),
    ("lapis_ore", "LAPIS"),
    ("diamond_ore", "DIAMOND"),
    ("emerald_ore", "EMERALD"),
    ("deepslate_coal_ore", "DS_COAL"),
    ("deepslate_iron_ore", "DS_IRON"),
    ("deepslate_copper_ore", "DS_COPPER"),
    ("deepslate_gold_ore", "DS_GOLD"),
    ("deepslate_redstone_ore", "DS_REDSTONE"),
    ("deepslate_lapis_ore", "DS_LAPIS"),
    ("deepslate_diamond_ore", "DS_DIAMOND"),
    ("deepslate_emerald_ore", "DS_EMERALD"),
)


ITEMS = (
    ("iron_ingot", "INGOT_IRON"), ("gold_ingot", "INGOT_GOLD"),
    ("copper_ingot", "INGOT_COPPER"), ("diamond", "GEM_DIAMOND"),
    ("emerald", "GEM_EMERALD"), ("lapis_lazuli", "GEM_LAPIS"),
    ("amethyst_shard", "GEM_AMETHYST"), ("redstone", "DUST_REDSTONE"),
    ("coal", "ITEM_COAL"), ("charcoal", "ITEM_CHARCOAL"),
    ("raw_iron", "RAW_IRON_ITEM"), ("raw_gold", "RAW_GOLD_ITEM"),
    ("raw_copper", "RAW_COPPER_ITEM"),
)


def main():
    argv=sys.argv[1:]
    items=bool(argv and argv[0]=="--items")
    if items: argv=argv[1:]
    if len(argv) != 2:
        raise SystemExit(__doc__)
    cases=ITEMS if items else ORES
    source = []
    for path, digest in zip(argv, HASHES):
        data = Path(path).read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            raise SystemExit(f"Unverified original source: {path}")
        source.append(data.decode("utf-8"))
    tex, block = source
    # Extract the honest original tile namespace, untouched; tile values
    # aren't re-entered as inferred numbers in the oracle.
    tile_module = block[block.index("pub mod tile {"):]
    tile_module = tile_module[:tile_module.index("\n}") + 2]
    oracle = """
#![allow(dead_code)]
mod block { TILE_MODULE }
mod item {
    pub const BEEF: u16 = 0;
    pub fn material_color(_: u16) -> [f32;3] { panic!("unexpected non-ore path") }
}
mod original {
    TEXTURE_SOURCE
    pub fn pixels(tile: u32) -> Vec<u8> {
        (0..TILE_PX).flat_map(|y| (0..TILE_PX).flat_map(move |x| {
            let via_atlas=paint(tile,x,y);
            ITEM_CHECK
            via_atlas
        })).collect()
    }
}
fn main() {
    let path=std::env::args_os().nth(1).unwrap();
    let root=std::path::Path::new(&path);
    CASES
}
""".replace("TILE_MODULE", tile_module).replace("TEXTURE_SOURCE", tex).replace("ITEM_CHECK", "assert_eq!(via_atlas,paint_item(tile,x,y));" if items else "").replace(
        "CASES",
        "\n".join(f'std::fs::write(root.join("{name}.rgba"), original::pixels(block::tile::{tile})).unwrap();' for name,tile in cases))
    with tempfile.TemporaryDirectory() as work:
        root=Path(work)
        source_path=root/"reference.rs"
        source_path.write_text(oracle, encoding="utf-8")
        rustc=shutil.which("rustc") or str(Path.home()/".cargo/bin/rustc")
        executable=root/"reference"
        if sys.platform=="win32":
            executable=executable.with_suffix(".exe")
        subprocess.run([rustc, "--edition=2024", "-O", str(source_path), "-o", str(executable)], check=True)
        subprocess.run([str(executable), str(root)], check=True)
        unique=set()
        for name,_ in cases:
            rgba=(root/f"{name}.rgba").read_bytes()
            assert len(rgba)==16*16*4 and set(rgba[3::4])==({0,255} if items else {255})
            digest=hashlib.sha256(rgba).hexdigest()
            assert digest not in unique
            unique.add(digest)
            if items:
                visible=[i for i in range(256) if rgba[4*i+3]==255]
                assert all(rgba[4*i:4*i+4]==bytes(4) for i in range(256) if i not in visible)
                box=(min(i%16 for i in visible),min(i//16 for i in visible),max(i%16 for i in visible),max(i//16 for i in visible))
                print(f"{name}\t{digest}\t{len(visible)}\t{','.join(map(str,box))}")
            else:
                print(f"{name}\t{digest}")


if __name__ == "__main__":
    main()
