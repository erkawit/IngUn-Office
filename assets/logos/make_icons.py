"""Make every app icon from the four logo masters in this folder.

    python3 assets/logos/make_icons.py          (from the repository root)

Needs only Pillow. The art is never redrawn: the script cuts the picture
part of each master (the shield, without the name under it) and scales it,
because a name that small can't be read in a dock, a taskbar or on a phone.
The full logo, name included, stays in assets/logos/ for large use.
"""
import os
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
APPS = {
    "kean": "ingun-kean",
    "kid": "ingun-kid",
    "kui": "ingun-kui",
    "office": "ingun-office",
}
# Background behind the Android adaptive icon (the launcher crops it to a shape).
ANDROID_BG = "#FFFFFF"


def opaque_box(im, rows=None):
    a = im.split()[3].point(lambda v: 255 if v > 24 else 0)
    if rows:
        a = a.crop((0, rows[0], im.width, rows[1]))
    return a.getbbox()


def shield_only(im):
    """The picture part of a master: everything above the first clear band."""
    a = im.split()[3].point(lambda v: 255 if v > 24 else 0)
    top, bottom = opaque_box(im)[1], opaque_box(im)[3]
    y = top
    while y < bottom:
        if a.crop((0, y, im.width, y + 1)).getbbox() is None:
            start = y
            while y < bottom and a.crop((0, y, im.width, y + 1)).getbbox() is None:
                y += 1
            if y - start >= 6:
                box = a.crop((0, top, im.width, start)).getbbox()
                return im.crop((box[0], top + box[1], box[2], top + box[3]))
        y += 1
    return im.crop(opaque_box(im))


def square(im, pad=0.0):
    w, h = im.size
    s = max(w, h)
    S = int(round(s * (1 + 2 * pad)))
    out = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    out.paste(im, ((S - w) // 2, (S - h) // 2), im)
    return out


def sized(im, n):
    return im.resize((n, n), Image.LANCZOS)


def android_set(icon, res):
    """Launcher icons for res/mipmap-*, plus the adaptive icon for Android 8+."""
    for dpi, n in [("mdpi", 48), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)]:
        d = os.path.join(res, f"mipmap-{dpi}")
        os.makedirs(d, exist_ok=True)
        legacy = sized(square(icon, 0.06), n)
        legacy.save(os.path.join(d, "ic_launcher.png"), optimize=True)
        legacy.save(os.path.join(d, "ic_launcher_round.png"), optimize=True)
        # Adaptive foreground: 108dp canvas, art inside the 66dp safe circle.
        fg_size = n * 108 // 48
        art = sized(square(icon), int(fg_size * 0.60))
        fg = Image.new("RGBA", (fg_size, fg_size), (0, 0, 0, 0))
        fg.paste(art, ((fg_size - art.width) // 2,) * 2, art)
        fg.save(os.path.join(d, "ic_launcher_foreground.png"), optimize=True)
    d = os.path.join(res, "mipmap-anydpi-v26")
    os.makedirs(d, exist_ok=True)
    xml = ('<?xml version="1.0" encoding="utf-8"?>\n'
           '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
           '    <background android:drawable="@color/ingun_launcher_background"/>\n'
           '    <foreground android:drawable="@mipmap/ic_launcher_foreground"/>\n'
           '</adaptive-icon>\n')
    for name in ("ic_launcher.xml", "ic_launcher_round.xml"):
        with open(os.path.join(d, name), "w") as f:
            f.write(xml)
    d = os.path.join(res, "values")
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "ingun_launcher_background.xml"), "w") as f:
        f.write('<?xml version="1.0" encoding="utf-8"?>\n<resources>\n'
                f'    <color name="ingun_launcher_background">{ANDROID_BG}</color>\n</resources>\n')


def main():
    for app, logo in APPS.items():
        master = Image.open(os.path.join(HERE, f"{logo}.png")).convert("RGBA")
        icon = shield_only(master)
        icon_sq = square(icon, 0.04)
        sized(icon_sq, 512).save(os.path.join(HERE, f"{logo}-icon-512.png"), optimize=True)

        t = os.path.join(ROOT, "crates", f"ingun-{app}-app", "src-tauri", "icons")
        os.makedirs(t, exist_ok=True)
        for name, n in [("32x32.png", 32), ("64x64.png", 64), ("128x128.png", 128),
                        ("128x128@2x.png", 256), ("icon.png", 1024)]:
            sized(icon_sq, n).save(os.path.join(t, name), optimize=True)
        for name, n in [("Square30x30Logo.png", 30), ("Square44x44Logo.png", 44), ("Square71x71Logo.png", 71),
                        ("Square89x89Logo.png", 89), ("Square107x107Logo.png", 107), ("Square142x142Logo.png", 142),
                        ("Square150x150Logo.png", 150), ("Square284x284Logo.png", 284),
                        ("Square310x310Logo.png", 310), ("StoreLogo.png", 50)]:
            sized(icon_sq, n).save(os.path.join(t, name), optimize=True)
        sized(icon_sq, 256).save(os.path.join(t, "icon.ico"),
                                 sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
        # macOS icons sit on a transparent canvas with a little room around the art.
        sized(square(icon, 0.10), 1024).save(os.path.join(t, "icon.icns"))
        android_set(icon, os.path.join(t, "android"))

        # Small logos inside the app screens (next to the app's name).
        ui = os.path.join(ROOT, "crates", f"ingun-{app}-app", "ui", "assets")
        if os.path.isdir(ui):
            sized(icon_sq, 256).save(os.path.join(ui, "logo.png"), optimize=True)
            sized(icon_sq, 32).save(os.path.join(ui, "favicon-32x32.png"), optimize=True)
            sized(square(icon, 0.08), 180).save(os.path.join(ui, "apple-touch-icon.png"), optimize=True)
    # IngUn Office's home screen shows the other apps' logos too.
    office_ui = os.path.join(ROOT, "crates", "ingun-office-app", "ui", "assets")
    for app, logo in APPS.items():
        icon = square(shield_only(Image.open(os.path.join(HERE, f"{logo}.png")).convert("RGBA")), 0.04)
        sized(icon, 256).save(os.path.join(office_ui, f"{logo}.png"), optimize=True)
    print("icons written")


if __name__ == "__main__":
    main()
