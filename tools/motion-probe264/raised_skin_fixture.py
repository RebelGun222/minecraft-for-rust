"""Original 64x64 asymmetric diagnostic card; not anyone's avatar art."""
from pathlib import Path
from PIL import Image

PARTS=[
    ("hat",(0,0,8,8,8),(32,0),(247,38,223)),
    ("jacket",(16,16,8,4,12),(16,32),(250,137,22)),
    ("right-sleeve",(40,16,4,4,12),(40,32),(248,24,38)),
    ("left-sleeve",(32,48,4,4,12),(48,48),(20,234,237)),
    ("right-trouser",(0,16,4,4,12),(0,32),(247,236,32)),
    ("left-trouser",(16,48,4,4,12),(0,48),(102,55,250)),
]
BASE=(143,151,162,255)
HEAD_BASE=(151,84,135,255)


def faces(x,y,w,d,h):
    return [(x+d,y,w,d),(x+d+w,y,w,d),(x,y+d,d,h),
        (x+d,y+d,w,h),(x+d+w,y+d,d,h),(x+2*d+w,y+d,w,h)]


def image(layered):
    pic=Image.new("RGBA",(64,64))
    for name,(x,y,w,d,h),(ox,oy),colour in PARTS:
        for xx,yy,fw,fh in faces(x,y,w,d,h):
            for j in range(fh):
                for i in range(fw):
                    pic.putpixel((xx+i,yy+j),HEAD_BASE if name=="hat" else BASE)
        if not layered:
            continue
        for face,(xx,yy,fw,fh) in enumerate(faces(ox,oy,w,d,h)):
            # Every layer has strong independent color around transparent
            # windows. Sleeve ends / trouser ends are left open, preserving
            # the base hand/boot, not turning the character into an opaque shell.
            for j in range(fh):
                for i in range(fw):
                    visible=True
                    if face>=2:
                        if name.endswith("sleeve") or name.endswith("trouser"):
                            visible=j<10 and not (i in (1,2) and j in (4,5))
                        elif name=="hat":
                            visible=not (1<=i<fw-1 and 2<=j<fh-2)
                        else:
                            visible=not (i in (fw//2-1,fw//2) and 2<=j<fh-2)
                    elif face==1:
                        visible=False
                    else:
                        visible=i in (0,fw-1) or j in (0,fh-1)
                    if visible:
                        pic.putpixel((xx+i,yy+j),(*colour,255))
                    elif face>=2:
                        # Exact rejected alpha edge in a different color,
                        # to catch an accidental blend or depth-writing ghost.
                        pic.putpixel((xx+i,yy+j),(13,243,23,127))
    return pic


if __name__=="__main__":
    image(True).save(Path(__file__).with_name("diagnostic-raised-skin.png"),compress_level=9)
