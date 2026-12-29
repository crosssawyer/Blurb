#!/usr/bin/env python3
"""Programmatically generate Blurb v1.0.0's 'Aperture Spark' app icon.

Four precision shutter blades (3 Porcelain + 1 asymmetric Garnet Red blade)
carving a negative-space 4-point neural/idea spark inside a sculpted Obsidian
macOS continuous squircle — zero notch hardware chrome, clean at 16px-1024px.
"""

import math
import os
import struct
import sys
from io import BytesIO
from PIL import Image, ImageDraw, ImageFilter

OBSIDIAN_TOP = (27, 29, 37)
OBSIDIAN_BOT = (11, 12, 16)
GARNET = (206, 69, 89)
GARNET_BRIGHT = (234, 96, 116)
PORCELAIN = (245, 243, 239)


def superellipse_points(cx, cy, rx, ry, n=4.6, steps=360):
    pts = []
    for i in range(steps):
        t = (2.0 * math.pi * i) / steps
        ct, st = math.cos(t), math.sin(t)
        x = cx + rx * (abs(ct) ** (2.0 / n)) * (1 if ct >= 0 else -1)
        y = cy + ry * (abs(st) ** (2.0 / n)) * (1 if st >= 0 else -1)
        pts.append((x, y))
    return pts


def draw_smooth_capsule(draw, p0, p1, radius, fill):
    x0, y0 = p0
    x1, y1 = p1
    dist = math.hypot(x1 - x0, y1 - y0)
    steps = max(1, int(dist / max(1.0, radius * 0.25)))
    for i in range(steps + 1):
        t = i / float(steps)
        x = x0 + (x1 - x0) * t
        y = y0 + (y1 - y0) * t
        draw.ellipse([x - radius, y - radius, x + radius, y + radius], fill=fill)


def render_aperture_spark(size=1024):
    pad = int(size * 0.092)
    box_w = size - 2 * pad

    # 1. Sculpted Obsidian backdrop with centered Garnet Red optical bloom
    sw = size // 2
    bg = Image.new("RGBA", (sw, sw), (0, 0, 0, 0))
    px = bg.load()
    for y in range(sw):
        ny = y / float(sw)
        for x in range(sw):
            nx = x / float(sw)
            r = OBSIDIAN_TOP[0] * (1.0 - ny) + OBSIDIAN_BOT[0] * ny
            g = OBSIDIAN_TOP[1] * (1.0 - ny) + OBSIDIAN_BOT[1] * ny
            b = OBSIDIAN_TOP[2] * (1.0 - ny) + OBSIDIAN_BOT[2] * ny
            d1 = (nx - 0.50) ** 2 * 1.45 + (ny - 0.50) ** 2 * 1.90
            bloom = math.exp(-d1 * 5.2) * 1.15
            r += 66.0 * bloom
            g += 15.0 * bloom
            b += 26.0 * bloom
            px[x, y] = (
                max(0, min(255, int(r))),
                max(0, min(255, int(g))),
                max(0, min(255, int(b))),
                255,
            )
    bg = bg.resize((size, size), Image.Resampling.BICUBIC)

    # 2. Continuous macOS squircle mask + outer drop shadow + subtle optical specular rim
    ms = size * 2
    mask_2x = Image.new("L", (ms, ms), 0)
    pts_2x = superellipse_points(ms / 2.0, ms / 2.0, (box_w * 2) / 2.0, (box_w * 2) / 2.0)
    ImageDraw.Draw(mask_2x).polygon(pts_2x, fill=255)
    mask = mask_2x.resize((size, size), Image.Resampling.LANCZOS)

    canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    sh_layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    sh_layer.paste((0, 0, 0, 145), (0, int(size * 0.022)), mask)
    sh_layer = sh_layer.filter(ImageFilter.GaussianBlur(int(size * 0.026)))
    canvas.alpha_composite(sh_layer)

    tile = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    tile.paste(bg, (0, 0), mask)

    rim_2x = Image.new("RGBA", (ms, ms), (0, 0, 0, 0))
    rd = ImageDraw.Draw(rim_2x)
    pts_in = superellipse_points(ms / 2.0, ms / 2.0, (box_w * 2) / 2.0 - 4, (box_w * 2) / 2.0 - 4)
    rd.polygon(pts_in, outline=(255, 255, 255, 48), width=4)
    pts_top = [p for p in pts_in if p[1] < ms * 0.30]
    if len(pts_top) > 2:
        pts_top.sort(key=lambda p: p[0])
        rd.line(pts_top, fill=(245, 175, 188, 72), width=4)
    tile.alpha_composite(rim_2x.resize((size, size), Image.Resampling.LANCZOS))
    canvas.alpha_composite(tile)

    # 3. Four precision shutter blades carving a radiant negative-space 4-point idea spark
    S = size * 2
    ov = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    cx, cy = S * 0.50, S * 0.50

    glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(glow).ellipse([cx - 340, cy - 340, cx + 340, cy + 340], fill=(*GARNET, 155))
    glow = glow.filter(ImageFilter.GaussianBlur(95))
    ov.alpha_composite(glow)

    r_out = S * 0.285
    r_tip = S * 0.235
    r_mid = S * 0.058

    qm = Image.new("L", (S, S), 0)
    qd = ImageDraw.Draw(qm)
    qd.polygon(superellipse_points(cx, cy, r_out, r_out, n=3.2), fill=255)

    # Carve astroid negative-space 4-point spark out of the center
    star_pts = []
    for i in range(360):
        t = (2.0 * math.pi * i) / 360.0
        ct, st = math.cos(t), math.sin(t)
        x = cx + r_tip * (abs(ct) ** 2.35) * (1 if ct >= 0 else -1)
        y = cy + r_tip * (abs(st) ** 2.35) * (1 if st >= 0 else -1)
        star_pts.append((x, y))
    qd.polygon(star_pts, fill=0)

    # Carve 4 diagonal shutter-blade aperture seams
    seam_w = 24
    for ang_deg in (45, 135, 225, 315):
        a = math.radians(ang_deg)
        p0 = (cx + math.cos(a) * (r_mid * 0.8), cy + math.sin(a) * (r_mid * 0.8))
        p1 = (cx + math.cos(a) * (r_out * 1.15), cy + math.sin(a) * (r_out * 1.15))
        draw_smooth_capsule(qd, p0, p1, seam_w * 0.5, 0)

    sh = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    sh.paste((0, 0, 0, 145), (0, 26), qm)
    sh = sh.filter(ImageFilter.GaussianBlur(34))
    ov.alpha_composite(sh)

    # 3 Porcelain blades + 1 asymmetric Garnet Red active shutter blade
    blades = Image.new("RGBA", (S, S), (*PORCELAIN, 255))
    ImageDraw.Draw(blades).polygon(
        [(cx, cy), (cx + S * 0.4, cy - S * 0.4), (cx + S * 0.4, cy + S * 0.4)],
        fill=(*GARNET_BRIGHT, 255),
    )
    ov.paste(blades, (0, 0), qm)

    # Luminous center optical bead
    d = ImageDraw.Draw(ov)
    d.ellipse([cx - 34, cy - 34, cx + 34, cy + 34], fill=(*GARNET_BRIGHT, 255))
    d.ellipse([cx - 12, cy - 12, cx + 12, cy + 12], fill=(*PORCELAIN, 255))

    fg = ov.resize((size, size), Image.Resampling.LANCZOS)
    clipped = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    clipped.paste(fg, (0, 0), mask)
    canvas.alpha_composite(clipped)
    return canvas


def write_icns(icon_1024: Image.Image, out_icns: str):
    """Write a native macOS Retina .icns container directly from PNG chunks."""
    slots = [
        (b"icp4", 16),
        (b"icp5", 32),
        (b"ic11", 32),
        (b"icp6", 64),
        (b"ic12", 64),
        (b"ic07", 128),
        (b"ic13", 256),
        (b"ic08", 256),
        (b"ic14", 512),
        (b"ic09", 512),
        (b"ic10", 1024),
    ]
    chunks = []
    cache = {}
    for tag, px in slots:
        if px not in cache:
            im = icon_1024 if px == 1024 else icon_1024.resize((px, px), Image.Resampling.LANCZOS)
            buf = BytesIO()
            im.save(buf, format="PNG", optimize=True)
            cache[px] = buf.getvalue()
        data = cache[px]
        chunks.append(tag + struct.pack(">I", 8 + len(data)) + data)
    body = b"".join(chunks)
    os.makedirs(os.path.dirname(os.path.abspath(out_icns)), exist_ok=True)
    with open(out_icns, "wb") as f:
        f.write(b"icns" + struct.pack(">I", 8 + len(body)) + body)


def main():
    repo_root = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
    out_png = os.path.join(repo_root, "docs", "screenshots", "icon.png")
    out_icns = None
    args = sys.argv[1:]
    i = 0
    while i < len(args):
        if args[i] == "--icns" and i + 1 < len(args):
            out_icns = args[i + 1]
            i += 2
        elif args[i] == "--png" and i + 1 < len(args):
            out_png = args[i + 1]
            i += 2
        else:
            out_png = args[i]
            i += 1
    icon = render_aperture_spark(1024)
    if out_png:
        os.makedirs(os.path.dirname(os.path.abspath(out_png)), exist_ok=True)
        icon.save(out_png, optimize=True)
        print(f"gen_icon.py: wrote {out_png} (1024x1024)")
    if out_icns:
        write_icns(icon, out_icns)
        print(f"gen_icon.py: wrote {out_icns}")


if __name__ == "__main__":
    main()
