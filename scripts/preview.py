#!/usr/bin/env python3
"""Draws a JSON draw list to PNG. Approximates the Direct2D renderer for design review."""
import json, sys
from PIL import Image, ImageDraw, ImageFont

SCALE = 2


def font(path, size, bold):
    f = ImageFont.truetype(path, int(size * SCALE))
    try:
        f.set_variation_by_name("SemiBold" if bold else "Regular")
    except (OSError, ValueError):
        pass
    return f


def main(source, target, width, height, face):
    img = Image.new("RGB", (width * SCALE, height * SCALE))
    cmds = json.load(open(source, encoding="utf-8"))
    if cmds and cmds[0][0] == "glass":
        # Stand-in for a blurred desktop behind the window.
        wall = Image.new("RGB", (8, 8))
        for x in range(8):
            for y in range(8):
                wall.putpixel((x, y), (40 + x * 22, 60 + y * 10, 150 + (7 - x) * 12))
        img = wall.resize(img.size, Image.BICUBIC)
    d = ImageDraw.Draw(img)
    box = lambda r: [r[0] * SCALE, r[1] * SCALE, (r[0] + r[2]) * SCALE - 1, (r[1] + r[3]) * SCALE - 1]
    for c in cmds:
        kind, r = c[0], c[1]
        if kind == "line":
            a, b, col, w = c[1:]
            d.line([a[0] * SCALE, a[1] * SCALE, b[0] * SCALE, b[1] * SCALE], fill=tuple(col), width=max(1, round(w * SCALE)))
            continue
        if r[2] <= 0 or r[3] <= 0:
            continue
        radius = min(c[2], r[2] / 2, r[3] / 2) * SCALE if kind in ("fill", "grad", "stroke", "glass") else 0
        if kind == "glass":
            mask = Image.new("L", img.size, 0)
            ImageDraw.Draw(mask).rounded_rectangle(box(r), radius, fill=int(c[4] * 255))
            img.paste(Image.new("RGB", img.size, tuple(c[3])), (0, 0), mask)
            d = ImageDraw.Draw(img)
        elif kind == "fill":
            d.rounded_rectangle(box(r), radius, fill=tuple(c[3]))
        elif kind == "stroke":
            d.rounded_rectangle(box(r), radius, outline=tuple(c[3]), width=max(1, round(c[4] * SCALE)))
        elif kind == "grad":
            x0, y0, x1, y1 = [int(v) for v in box(r)]
            w, h = max(1, x1 - x0), max(1, y1 - y0)
            row = Image.new("RGB", (w, 1))
            for x in range(w):
                t = x / w
                row.putpixel((x, 0), tuple(round(a + (b - a) * t) for a, b in zip(c[3], c[4])))
            mask = Image.new("L", (w, h), 0)
            ImageDraw.Draw(mask).rounded_rectangle([0, 0, w - 1, h - 1], radius, fill=255)
            img.paste(row.resize((w, h)), (x0, y0), mask)
        elif kind == "text":
            text, col, size, bold, align = c[2:7]
            f = font(face, size, bold)
            limit = r[2] * SCALE
            while text and d.textlength(text, font=f) > limit:
                text = text[:-1]
            w = d.textlength(text, font=f)
            x = r[0] * SCALE + {0: 0, 1: (limit - w) / 2, 2: limit - w}[align]
            d.text((x, (r[1] + r[3] / 2) * SCALE), text, font=f, fill=tuple(col), anchor="lm")
    img.save(target)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), sys.argv[5])
