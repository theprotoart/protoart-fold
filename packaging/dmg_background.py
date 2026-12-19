"""Draws the DMG install window's background in ProtoArt Fold's warm style: dark brushed panel, amber stripe, an amber
arrow from the app to Applications, a line of instructions, and light plates under each icon's name (Finder writes
the names in dark text). Layout fills the 660×460 window; the picture is 1800×1200 so a window made bigger stays dark.
Writes <out>/bg.png and <out>/bg@2x.png. The repository already contains the result (packaging/dmg/), so this only
needs running again to change the artwork.   Usage: python3 dmg_background.py <out dir> [Applications icon .png]"""
import os
import sys

from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H = 660, 460
CW, CH = 1800, 1200
APP_X, APPS_X, ICON_Y = 170, 490, 160   # must match make_dmg.sh
README_X, README_Y = 330, 335
ICON = 96
AMBER = (255, 174, 43)

FONT_CANDIDATES = [
    ("/System/Library/Fonts/Supplemental/DIN Condensed Bold.ttf", None),
    ("/usr/share/fonts/truetype/google-fonts/ofl/roboto/Roboto[wdth,wght].ttf", "Condensed Bold"),
    ("/System/Library/Fonts/Helvetica.ttc", None),
]
BODY_CANDIDATES = ["/System/Library/Fonts/Helvetica.ttc", "/usr/share/fonts/opentype/inter/Inter-Medium.otf"]


def font(size, title=False, word=False):
    # word: the friendly rounded face of the app's wordmark; title: condensed DIN-style labels
    if word:
        cands = [("/System/Library/Fonts/SFNSRounded.ttf", None),
                 ("/usr/share/fonts/truetype/google-fonts/ofl/nunito/Nunito[wght].ttf", "Black"),
                 ("/usr/share/fonts/opentype/inter/Inter-Black.otf", None)]
    elif title:
        cands = FONT_CANDIDATES
    else:
        cands = [(p, None) for p in BODY_CANDIDATES]
    for path, var in cands:
        try:
            f = ImageFont.truetype(path, size)
            if var:
                f.set_variation_by_name(var)
            return f
        except Exception:
            continue
    return ImageFont.load_default()


def spaced(d, xy_center_y, text, f, fill, track, scale, w):
    widths = [d.textlength(c, font=f) for c in text]
    total = sum(widths) + track * scale * (len(text) - 1)
    x = (w - total) / 2
    for c, cw in zip(text, widths):
        d.text((x, xy_center_y), c, font=f, fill=fill)
        x += cw + track * scale


def draw(scale, apps_icon=None):
    """Warm cream window with Protoart's amber stripe, the PROTOART / fold wordmark and a glowing arrow.
    Finder writes the icon names in dark text, which reads well on cream, so no name plates are needed."""
    w, h = W * scale, H * scale
    img = Image.new("RGB", (CW * scale, CH * scale), (239, 231, 214))
    d = ImageDraw.Draw(img)
    for y in range(0, CH * scale, 18 * scale):                    # the references' dotted paper
        for x in range(0, CW * scale, 18 * scale):
            d.ellipse([x, y, x + scale, y + scale], fill=(222, 212, 192))
    for x in range(CW * scale):                                    # amber → orange → red stripe at the top
        t = min(1.0, x / (w * 1.0))
        c = tuple(int(a + (b - a) * t) for a, b in zip((236, 144, 32), (200, 55, 45)))
        d.line([(x, 0), (x, 5 * scale)], fill=c)
    spaced(d, 22 * scale, "PROTOART", font(11 * scale, True), (138, 127, 112), 5, scale, w)
    f = font(48 * scale, True, word=True)
    tw = d.textlength("fold", font=f)
    d.text(((w - tw) / 2, 34 * scale), "fold", font=f, fill=(200, 55, 45))

    y = ICON_Y * scale
    x0, x1 = (APP_X + 70) * scale, (APPS_X - 70) * scale
    glow = Image.new("L", (w, h), 0)
    gd = ImageDraw.Draw(glow)
    gd.line([(x0, y), (x1 - 18 * scale, y)], fill=180, width=14 * scale)
    gd.polygon([(x1, y), (x1 - 30 * scale, y - 20 * scale), (x1 - 30 * scale, y + 20 * scale)], fill=180)
    glow = glow.filter(ImageFilter.GaussianBlur(8 * scale))
    img.paste((255, 170, 60), (0, 0, w, h), mask=glow.point(lambda v: v // 3))
    d.line([(x0, y), (x1 - 18 * scale, y)], fill=(224, 120, 47), width=6 * scale)
    d.polygon([(x1, y), (x1 - 26 * scale, y - 16 * scale), (x1 - 26 * scale, y + 16 * scale)], fill=(224, 120, 47))

    if apps_icon is not None:  # under Finder's own icon, for when Finder leaves it blank
        ic = apps_icon.convert("RGBA").resize((ICON * scale, ICON * scale), Image.LANCZOS)
        img.paste(ic, ((APPS_X - ICON // 2) * scale, (ICON_Y - ICON // 2) * scale), ic)

    f2 = font(15 * scale)
    s = "Drag ProtoArt Fold onto Applications to install"
    d.text(((w - d.textlength(s, font=f2)) / 2, (ICON_Y + ICON / 2 + 40) * scale), s, font=f2, fill=(36, 28, 22))
    f3 = font(11 * scale)
    s2 = 'First time: System Settings > Privacy & Security > Open Anyway  ·  see "Read me first"'
    d.text(((w - d.textlength(s2, font=f3)) / 2, (H - 30) * scale), s2, font=f3, fill=(138, 127, 112))
    return img


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "."
    os.makedirs(out, exist_ok=True)
    icon = Image.open(sys.argv[2]) if len(sys.argv) > 2 else None
    draw(1, icon).save(os.path.join(out, "bg.png"))
    draw(2, icon).save(os.path.join(out, "bg@2x.png"))


if __name__ == "__main__":
    main()
