"""Compare analytic ellipses and full sheets at matching pixel footprints."""
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from pathlib import Path
import csv
import subprocess
import sys

if len(sys.argv)!=3 or sys.argv[2] not in ("exact", "overlap"):
    sys.exit("Usage: compare.py PROJECT exact|overlap")
PROGRAM = Path(sys.argv[1]).resolve()
MODE = sys.argv[2]
SEED = "life-1-17249563759969894636-5"
CASES = [SEED, *("review-ribbon-"+str(i) for i in range(7))]
VIEWS = [(16,15), (116,5), (-64,45), (0,90)]
SIZES = [384, 96, 48, 24, 12]


def render(lineage, az, el):
    r = subprocess.run([PROGRAM,lineage,str(az),str(el),MODE], check=True, capture_output=True)
    shapes = [tuple(map(int, line.split())) for line in r.stderr.splitlines()]
    images = np.frombuffer(r.stdout, dtype=np.float32).reshape(7,512,512,4)
    assert np.isfinite(images).all() and len(shapes) == 3
    return shapes, images


def downsample(images, size):
    block = 384//size
    n = 512//block
    return images.reshape(7,n,block,n,block,4).mean((2,4))


def measure(ref,test):
    a, b = ref[...,3],test[...,3]
    overlap = np.minimum(a,b)
    def ratio(x):
        return float(np.sum(x)/np.sum(a))
    # Difference in colour after removing the coverage change, on shared pixels.
    def rgb(arr):
        return arr[...,:3]/np.maximum(arr[...,3:],1e-8)
    lighting = np.abs(rgb(ref)-rgb(test)).mean(2)
    return dict(iou=float(overlap.sum()/np.maximum(a,b).sum()),
                missed=ratio(a-overlap),extra=ratio(b-overlap),
                sharedRGB=float((lighting*overlap).sum()/overlap.sum()),
                imageRGB=ratio(np.abs(ref[...,:3]-test[...,:3]).mean(2)))


def panel(images, size):
    # Display linear samples on one dark backing, at matched exposure.
    framed = images[...,:3]+np.array([.009,.023,.029])*(1-images[...,3:])
    y = np.clip(framed,0,1)
    srgb = np.where(y <= .0031308, 12.92*y, 1.055*np.power(y,1/2.4)-.055)
    return Image.fromarray(np.rint(srgb*255).astype('uint8')).resize(size,Image.Resampling.NEAREST)


def plate(data):
    paper = '#f4f1eb'
    img = Image.new('RGB',(1180,900),paper)
    draw = ImageDraw.Draw(img)
    fontroot = Path('/usr/share/fonts/TTF')
    def label(x,y,t,n=20,ink='#173338',bold=False):
        file = 'IBMPlexSans-SemiBold.ttf' if bold else 'IBMPlexSans-Regular.ttf'
        font=ImageFont.truetype(str(fontroot/file) if (fontroot/file).exists() else 'DejaVuSans.ttf',n)
        draw.text((x,y),t,fill=ink,font=font)
    label(34,18,'A flowering herb with three ribbon fits',32,bold=True)
    joins = 'Overlapping joins' if MODE=='overlap' else 'Separate joins'
    label(34,68,f'5158 / p3    •    {joins}    •    Stems and pollen stay as triangles',20)
    for j,k in enumerate([0,2,4,6]):
        x=34+280*j
        title = 'Original mesh' if not j else f'{j} ellipse'+('' if j==1 else 's')+' per ribbon'
        label(x,110,title,21,'#11695d',True)
        for i,view in enumerate([VIEWS[0],VIEWS[3]]):
            shapes,images=data[view]
            thumb=panel(downsample(images, 384)[k],(512,512))
            img.paste(thumb.crop((121,48,391,464) if i==0 else (121,133,391,379)),(x,150 if i==0 else 575))
        full,fallback,count=shapes[max(j-1,0)]
        label(x,831, f'{full} triangles' if not j else f'{fallback} triangles + {count} ellipses',18)
    label(34,866,"CPU projection at 384 pixels per 0.8 m. Each ribbon is one blade or petal.",17)
    img.save(MODE+'.png')


rows=[]
examples={}
for lineage in CASES:
    for view in VIEWS:
        shapes, images=render(lineage,*view)
        if lineage == SEED:
            examples[view]=shapes,images
        for size in SIZES:
            projected=downsample(images,size)
            for i,(source,fallback,count) in enumerate(shapes):
                assert np.array_equal(projected[1+2*i,...,3],projected[2+2*i,...,3])
                for gradient in (0,1):
                    rows.append(dict(lineage=lineage,az=view[0],el=view[1],size=size,pieces=i+1,
                                     gradient=gradient,source=source,fallback=fallback,ellipses=count,
                                     **measure(projected[0],projected[1+2*i+gradient])))
with open(MODE+'.csv','w') as f:
    w=csv.DictWriter(f,fieldnames=rows[0])
    w.writeheader()
    w.writerows(rows)
print("height pieces IoU missed extra RGB_mid RGB_endpoints")
for size in SIZES:
    for pieces in (1,2,3):
        group=[r for r in rows if r['size']==size and r['pieces']==pieces]
        assert len(group)==len(CASES)*len(VIEWS)*2
        print(size,pieces,*[round(float(np.median([r[k] for r in group])),4)
              for k in ['iou','missed','extra']],
              *[round(float(np.mean([r['sharedRGB'] for r in group if r['gradient']==g])),5) for g in (0,1)])
plate(examples)
