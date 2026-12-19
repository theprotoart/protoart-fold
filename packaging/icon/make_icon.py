"""ProtoArt Fold's app icon, in the same family as ProtoArt Press: a brushed gunmetal plate with four screws, an
inset dark display, and an engraved name. In the display: a folder with glowing amber artwork (folder_art.png, drawn
by the app's own folder renderer). Writes icon.png (1024×1024).   Usage: python3 make_icon.py <out.png>"""
import math
import sys

import cairocffi as cairo
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

S = 1024
L, T, R, B, RAD = 100, 100, 924, 924, 185       # Apple's icon grid: 824 px rounded square
HERE = __file__.rsplit("/", 1)[0]


def squircle(ctx, l, t, r, b, rad):
    k = rad * 1.28
    h = rad * 0.64
    ctx.move_to(l + k, t)
    ctx.line_to(r - k, t); ctx.curve_to(r - k + h, t, r, t + k - h, r, t + k)
    ctx.line_to(r, b - k); ctx.curve_to(r, b - k + h, r - k + h, b, r - k, b)
    ctx.line_to(l + k, b); ctx.curve_to(l + k - h, b, l, b - k + h, l, b - k)
    ctx.line_to(l, t + k); ctx.curve_to(l, t + k - h, l + k - h, t, l + k, t)
    ctx.close_path()


def rrect(ctx, l, t, r, b, rad):
    ctx.new_sub_path()
    ctx.arc(r - rad, t + rad, rad, -math.pi / 2, 0)
    ctx.arc(r - rad, b - rad, rad, 0, math.pi / 2)
    ctx.arc(l + rad, b - rad, rad, math.pi / 2, math.pi)
    ctx.arc(l + rad, t + rad, rad, math.pi, 3 * math.pi / 2)
    ctx.close_path()


def surface_to_pil(surf):
    buf = np.ndarray((S, S, 4), np.uint8, surf.get_data())
    bgra = buf.copy()
    a = bgra[..., 3:4].astype(np.float32)
    rgb = bgra[..., [2, 1, 0]].astype(np.float32)
    rgb = np.where(a > 0, rgb * 255.0 / np.maximum(a, 1), 0)   # un-premultiply
    return Image.fromarray(np.concatenate([rgb, a], axis=2).clip(0, 255).astype(np.uint8), "RGBA")


def brushed():
    rng = np.random.default_rng(7)
    n = rng.normal(0, 1, (S, S + 200)).astype(np.float32)
    k = np.ones(120, np.float32) / 120                            # smear each row sideways: long, fine streaks
    n = np.array([np.convolve(row, k, mode="valid")[:S] for row in n])
    n = (n - n.mean()) / (n.std() + 1e-6)
    yy, xx = np.mgrid[0:S, 0:S].astype(np.float32) / S
    base = 104 - 40 * yy                                          # gunmetal: lighter top, darker bottom
    sheen = 14 * np.exp(-((xx - yy) ** 2) / 0.02)                  # soft diagonal sheen
    v = (base + sheen + n * 3.6).clip(0, 255)
    rgb = np.stack([v, v + 3, v + 7], axis=2).clip(0, 255).astype(np.uint8)
    return Image.fromarray(rgb, "RGB").convert("RGBA")


def main(out):
    # 1 · plate shape + shadow
    surf = cairo.ImageSurface(cairo.FORMAT_ARGB32, S, S)
    ctx = cairo.Context(surf)
    squircle(ctx, L, T, R, B, 150)
    ctx.set_source_rgba(0, 0, 0, 1)
    ctx.fill()
    mask = surface_to_pil(surf).split()[3]
    shadow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    shadow.putalpha(mask.filter(ImageFilter.GaussianBlur(18)).point(lambda v: v * 0.45))
    shadow = shadow.transform((S, S), Image.AFFINE, (1, 0, 0, 0, 1, -14))
    icon = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    icon.alpha_composite(shadow)
    plate = brushed()
    plate.putalpha(mask)
    icon.alpha_composite(plate)

    # 2 · bevels, display well, screws (vector)
    surf = cairo.ImageSurface(cairo.FORMAT_ARGB32, S, S)
    ctx = cairo.Context(surf)
    squircle(ctx, L + 2, T + 2, R - 2, B - 2, 148)
    g = cairo.LinearGradient(0, T, 0, B)
    g.add_color_stop_rgba(0, 1, 1, 1, .45); g.add_color_stop_rgba(.5, 1, 1, 1, .08); g.add_color_stop_rgba(1, 0, 0, 0, .5)
    ctx.set_source(g); ctx.set_line_width(4); ctx.stroke()

    wl, wt, wr, wb = 238, 222, 786, 648                        # the display window (clear of the screws)
    rrect(ctx, wl - 14, wt - 14, wr + 14, wb + 14, 40)          # machined bezel
    g = cairo.LinearGradient(0, wt - 14, 0, wb + 14)
    g.add_color_stop_rgba(0, 0, 0, 0, .6); g.add_color_stop_rgba(1, 1, 1, 1, .28)
    ctx.set_source(g); ctx.fill()
    rrect(ctx, wl, wt, wr, wb, 30)
    g = cairo.RadialGradient(512, 470, 30, 512, 430, 420)
    g.add_color_stop_rgb(0, .16, .10, .05); g.add_color_stop_rgb(.55, .07, .06, .06); g.add_color_stop_rgb(1, .03, .03, .035)
    ctx.set_source(g); ctx.fill()

    for cx, cy in ((192, 192), (832, 192), (192, 832), (832, 832)):   # Phillips screws, well inside the corners
        ctx.arc(cx, cy + 2, 22, 0, 2 * math.pi); ctx.set_source_rgba(1, 1, 1, .18); ctx.fill()
        ctx.arc(cx, cy, 22, 0, 2 * math.pi)
        g = cairo.RadialGradient(cx - 7, cy - 7, 2, cx, cy, 23)
        g.add_color_stop_rgb(0, .78, .79, .81); g.add_color_stop_rgb(.7, .42, .43, .46); g.add_color_stop_rgb(1, .2, .21, .23)
        ctx.set_source(g); ctx.fill()
        ctx.set_source_rgba(.1, .1, .11, .95); ctx.set_line_width(5); ctx.set_line_cap(cairo.LINE_CAP_ROUND)
        for a in (math.pi / 4, -math.pi / 4):
            ctx.move_to(cx - 11 * math.cos(a), cy - 11 * math.sin(a)); ctx.line_to(cx + 11 * math.cos(a), cy + 11 * math.sin(a))
        ctx.stroke()
    icon.alpha_composite(surface_to_pil(surf))

    # 3 · amber glow + the folder, inside the display
    win = Image.new("L", (S, S), 0)
    ImageDraw.Draw(win).rounded_rectangle([wl, wt, wr, wb], 30, fill=255)
    glow = Image.new("L", (S, S), 0)
    ImageDraw.Draw(glow).ellipse([320, 300, 704, 590], fill=255)
    glow = glow.filter(ImageFilter.GaussianBlur(60))
    amber = Image.new("RGBA", (S, S), (255, 160, 30, 0))
    amber.putalpha(Image.fromarray((np.array(glow, np.float32) * 0.55 * (np.array(win) / 255)).astype(np.uint8)))
    icon.alpha_composite(amber)
    folder = Image.open(f"{HERE}/folder_art.png").convert("RGBA")
    fw = 480
    folder = folder.resize((fw, fw), Image.LANCZOS)
    layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    layer.alpha_composite(folder, (512 - fw // 2, 428 - fw // 2))
    la = np.array(layer.split()[3], np.float32) * (np.array(win) / 255)
    layer.putalpha(Image.fromarray(la.astype(np.uint8)))
    icon.alpha_composite(layer)
    # glass: a soft reflection across the top of the display
    gl = Image.new("L", (S, S), 0)
    ImageDraw.Draw(gl).polygon([(wl, wt), (wr, wt), (wr, wt + 120), (wl, wt + 200)], fill=255)
    gl = Image.fromarray((np.array(gl.filter(ImageFilter.GaussianBlur(30)), np.float32) * 0.07 * (np.array(win) / 255)).astype(np.uint8))
    shine = Image.new("RGBA", (S, S), (255, 255, 255, 0)); shine.putalpha(gl)
    icon.alpha_composite(shine)

    # 4 · engraved name, like PRESS
    txt = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(txt)
    font = None
    for path, var in (("/System/Library/Fonts/Supplemental/DIN Alternate Bold.ttf", None),
                      ("/usr/share/fonts/truetype/google-fonts/ofl/roboto/Roboto[wdth,wght].ttf", "Bold")):
        try:
            font = ImageFont.truetype(path, 104)
            if var: font.set_variation_by_name(var)
            break
        except Exception:
            continue
    word, track = "FOLD", 34
    widths = [d.textlength(c, font=font) for c in word]
    x = (S - (sum(widths) + track * (len(word) - 1))) / 2
    for c, w in zip(word, widths):
        d.text((x, 712 - 3), c, font=font, fill=(0, 0, 0, 200))          # shadow above the cut
        d.text((x, 712), c, font=font, fill=(206, 208, 212, 255))
        x += w + track
    icon.alpha_composite(txt)
    icon.save(out)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "icon.png")
