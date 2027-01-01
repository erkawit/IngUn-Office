#!/usr/bin/env python3
"""Draws the pictures of the setup programs from each app's icon:
the side and header pictures of the Windows setup program's own pages
(src-tauri/windows/sidebar.bmp, header.bmp).

Needs Pillow and the Sarabun font (SIL Open Font License, github.com/google/fonts);
set SARABUN_DIR to the folder that holds Sarabun-Regular.ttf and Sarabun-Bold.ttf.
The disk image backgrounds for macOS come from mac/dmg-background.html.
"""
import os
from PIL import Image, ImageDraw, ImageFilter, ImageFont

from apps import APPS

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
FONTS = os.environ.get('SARABUN_DIR', os.path.expanduser('~/.fonts/sarabun'))


def font(bold, size):
    return ImageFont.truetype(os.path.join(FONTS, 'Sarabun-Bold.ttf' if bold else 'Sarabun-Regular.ttf'), size)


def rgb(h):
    return tuple(int(h[i:i + 2], 16) for i in (1, 3, 5))


def fitted(draw, text, bold, size, width):
    while size > 12 and draw.textlength(text, font=font(bold, size)) > width:
        size -= 1
    return font(bold, size)


def sidebar(app, d, icon):
    s = 2
    w, h = 164 * s, 314 * s
    c, k = rgb(d['color']), rgb(d['dark'])
    im = Image.new('RGB', (w, h))
    draw = ImageDraw.Draw(im)
    for y in range(h):
        t = y / h
        draw.line([(0, y), (w, y)], fill=tuple(int(c[i] + (k[i] - c[i]) * t) for i in range(3)))
    glow = Image.new('L', (w, h), 0)
    ImageDraw.Draw(glow).ellipse((w * 0.35, -h * 0.15, w * 1.5, h * 0.45), fill=60)
    im = Image.composite(Image.new('RGB', (w, h), (255, 255, 255)), im, glow.filter(ImageFilter.GaussianBlur(40)))
    ic = icon.resize((104 * s, 104 * s), Image.LANCZOS)
    shade = Image.new('RGBA', ic.size, (0, 0, 0, 0))
    shade.putalpha(ic.getchannel('A').point(lambda v: int(v * 0.35)))
    im.paste((0, 0, 0), ((w - ic.width) // 2, 58 * s + 8), shade.filter(ImageFilter.GaussianBlur(8)))
    im.paste(ic, ((w - ic.width) // 2, 58 * s), ic)
    draw = ImageDraw.Draw(im)
    for text, bold, size, y, fill in [(d['name'], True, 21 * s, 176 * s, (255, 255, 255)),
                                      (d['th_generic'], False, 11 * s, 206 * s, (235, 240, 255))]:
        f = fitted(draw, text, bold, size, w - 20 * s)
        draw.text(((w - draw.textlength(text, font=f)) / 2, y), text, font=f, fill=fill)
    return im.resize((164, 314), Image.LANCZOS)


def header(icon):
    s = 2
    im = Image.new('RGB', (150 * s, 57 * s), (255, 255, 255))
    ic = icon.resize((44 * s, 44 * s), Image.LANCZOS)
    im.paste(ic, (150 * s - 54 * s, (57 * s - 44 * s) // 2), ic)
    return im.resize((150, 57), Image.LANCZOS)


for app, d in APPS.items():
    tauri = os.path.join(ROOT, 'crates', f'ingun-{app}-app', 'src-tauri')
    icon = Image.open(os.path.join(tauri, 'icons', 'icon.png')).convert('RGBA')
    os.makedirs(os.path.join(tauri, 'windows'), exist_ok=True)
    sidebar(app, d, icon).save(os.path.join(tauri, 'windows', 'sidebar.bmp'))
    header(icon).save(os.path.join(tauri, 'windows', 'header.bmp'))
    print('drew', app)
