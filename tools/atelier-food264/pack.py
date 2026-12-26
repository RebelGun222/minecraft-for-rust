#!/usr/bin/env python3
"""Rasterize the repository's original SVG into binary-alpha texels (no downloaded art)."""
import argparse
import subprocess
import tempfile
from pathlib import Path
from PIL import Image

parser = argparse.ArgumentParser()
parser.add_argument("output", type=Path, help="New destination PNG; never replaces an existing file")
args = parser.parse_args()
if args.output.exists():
    parser.error("destination exists; preserve existing resources")
with tempfile.TemporaryDirectory() as tmp:
    intermediate = Path(tmp) / "food.png"
    subprocess.run(["inkscape", str(Path(__file__).with_name("food-pair.svg")),
                    "--export-type=png", f"--export-filename={intermediate}"], check=True)
    with Image.open(intermediate) as png:
        sheet = png.convert("RGBA")
    assert sheet.size == (128, 64)
    for y in range(64):
        for x in range(128):
            r, g, b, a = sheet.getpixel((x, y))
            sheet.putpixel((x, y), (r, g, b, 255) if a >= 128 else (0, 0, 0, 0))
    assert sheet.crop((0, 0, 64, 64)).getchannel("A").tobytes() == (
        sheet.crop((64, 0, 128, 64)).getchannel("A").tobytes())
    sheet.save(args.output, optimize=True)
