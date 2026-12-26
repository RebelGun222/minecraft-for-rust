"""Bake background-only defocus from the native cylinder. Preserves original PNG separately."""
from PIL import Image, ImageFilter
from pathlib import Path
import sys
src,dest=map(Path,sys.argv[1:3])
with Image.open(src) as source: raw=source.convert('RGB')
w,h=raw.size
assert (w,h)==(2560,512)
pad=8
wide=Image.new('RGB',(w+pad*2,h))
wide.paste(raw.crop((w-pad,0,w,h)),(0,0));wide.paste(raw,(pad,0));wide.paste(raw.crop((0,0,pad,h)),(w+pad,0))
wide.filter(ImageFilter.GaussianBlur(2.)).crop((pad,0,pad+w,h)).save(dest,optimize=True)
