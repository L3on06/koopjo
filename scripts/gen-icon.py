#!/usr/bin/env python3
"""Generate Koopjo's app icon: a warm copper clipboard/copy mark.

Run from the repo root: python3 scripts/gen-icon.py
Then regenerate the platform assets: npx tauri icon app-icon.png
"""

from PIL import Image, ImageDraw, ImageFilter
import numpy as np

OUT = "app-icon.png"
SIZE = 1024
SS = 2  # supersample
S = SIZE * SS


def px(v: float) -> int:
    return int(round(v * SS))


def rounded_mask(box, radius):
    m = Image.new("L", (S, S), 0)
    ImageDraw.Draw(m).rounded_rectangle(
        [px(box[0]), px(box[1]), px(box[2]), px(box[3])],
        radius=px(radius),
        fill=255,
    )
    return m


def vertical_gradient(top, bottom, y0, y1):
    """A full-canvas RGBA gradient that runs from `top` to `bottom` over y0..y1."""
    ys = np.arange(S, dtype=np.float64)
    t = np.clip((ys - px(y0)) / max(1.0, px(y1) - px(y0)), 0.0, 1.0)
    t = t[:, None, None]
    a = np.array(top, dtype=np.float64).reshape(1, 1, 4)
    b = np.array(bottom, dtype=np.float64).reshape(1, 1, 4)
    row = (a + (b - a) * t).astype(np.uint8)  # (S, 1, 4)
    return Image.fromarray(np.repeat(row, S, axis=1), "RGBA")


def fill(mask, gradient):
    layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    layer.paste(gradient, (0, 0), mask)
    return layer


# --- background: copper gradient with a soft sheen and a vignette ------------
yy, xx = np.mgrid[0:S, 0:S]
t = (xx * 0.6 + yy * 0.4) / (S - 1)
stops = [0.0, 0.5, 1.0]
colors = np.array(
    [
        [228, 158, 100],  # warm copper highlight
        [178, 91, 36],    # copper
        [112, 44, 12],    # deep burnt amber
    ],
    dtype=np.float64,
)
channels = [np.interp(t, stops, colors[:, i]) for i in range(3)]

# soft radial sheen near the top-left
dist = np.sqrt((xx - 0.26 * S) ** 2 + (yy - 0.14 * S) ** 2) / (0.85 * S)
sheen = np.clip(1.0 - dist, 0.0, 1.0) ** 2.2 * 26.0
# gentle vignette so the corners settle back
vd = np.sqrt((xx - 0.5 * S) ** 2 + (yy - 0.52 * S) ** 2) / (0.78 * S)
vignette = np.clip(vd - 0.35, 0.0, 1.0) ** 1.6 * 34.0
for i in range(3):
    channels[i] = np.clip(channels[i] + sheen - vignette, 0, 255)

gradient = np.dstack([channels[0], channels[1], channels[2]]).astype(np.uint8)
bg = Image.fromarray(gradient, "RGB").convert("RGBA")

mask = rounded_mask((72, 72, 952, 952), 202)
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
img.paste(bg, (0, 0), mask)

# thin inner rim for a crafted, premium edge
rim = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ImageDraw.Draw(rim).rounded_rectangle(
    [px(74), px(74), px(950), px(950)],
    radius=px(200),
    outline=(255, 236, 214, 52),
    width=px(3),
)
img = Image.alpha_composite(img, rim)

# --- glyph: two identical sheets, offset like a copy ------------------------
FRONT = (300, 312, 660, 782)
BACK = (362, 254, 722, 724)
R = 58

# soft shadow under the whole stack
sh = Image.new("RGBA", (S, S), (0, 0, 0, 0))
sd = ImageDraw.Draw(sh)
sd.rounded_rectangle(
    [px(BACK[0] + 10), px(BACK[1] + 16), px(BACK[2] + 10), px(BACK[3] + 16)],
    radius=px(R),
    fill=(52, 18, 3, 120),
)
sd.rounded_rectangle(
    [px(FRONT[0] + 6), px(FRONT[1] + 14), px(FRONT[2] + 6), px(FRONT[3] + 14)],
    radius=px(R),
    fill=(52, 18, 3, 150),
)
sh = sh.filter(ImageFilter.GaussianBlur(px(18)))
shadow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
shadow.paste(sh, (0, px(8)))
g = shadow.copy()

# back sheet, warmer/darker so the two copies read separately
g = Image.alpha_composite(
    g, fill(rounded_mask(BACK, R), vertical_gradient((247, 223, 200, 255), (226, 192, 160, 255), BACK[1], BACK[3]))
)
edge = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ImageDraw.Draw(edge).rounded_rectangle(
    [px(BACK[0]), px(BACK[1]), px(BACK[2]), px(BACK[3])],
    radius=px(R),
    outline=(116, 46, 12, 46),
    width=px(2),
)
g = Image.alpha_composite(g, edge)

# front sheet, bright paper with a soft top-down light falloff
g = Image.alpha_composite(
    g, fill(rounded_mask(FRONT, R), vertical_gradient((255, 253, 249, 255), (246, 231, 214, 255), FRONT[1], FRONT[3]))
)
edge = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ImageDraw.Draw(edge).rounded_rectangle(
    [px(FRONT[0]), px(FRONT[1]), px(FRONT[2]), px(FRONT[3])],
    radius=px(R),
    outline=(116, 46, 12, 40),
    width=px(2),
)
g = Image.alpha_composite(g, edge)

# clipboard clip straddling the front sheet's top edge
clip_mask = rounded_mask((420, 278, 548, 356), 30)
g = Image.alpha_composite(
    g, fill(clip_mask, vertical_gradient((150, 66, 24, 255), (96, 38, 10, 255), 278, 356))
)
inner = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ImageDraw.Draw(inner).rounded_rectangle(
    [px(444), px(296), px(524), px(326)],
    radius=px(15),
    fill=(247, 223, 200, 255),
)
g = Image.alpha_composite(g, inner)

# history lines on the front sheet
lines = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ld = ImageDraw.Draw(lines)
for y, x2 in ((466, 596), (546, 596), (626, 512)):
    ld.rounded_rectangle(
        [px(352), px(y), px(x2), px(y + 32)],
        radius=px(16),
        fill=(190, 104, 52, 240),
    )
g = Image.alpha_composite(g, lines)

# soft specular sheen that fades down the front sheet
sheen_alpha = np.clip(
    (1.0 - (np.arange(S, dtype=np.float64) - px(FRONT[1])) / px(210)), 0.0, 1.0
) ** 2 * 34
sheen_layer = np.zeros((S, S, 4), dtype=np.uint8)
sheen_layer[:, :, 0:3] = 255
sheen_layer[:, :, 3] = sheen_alpha.astype(np.uint8)[:, None]
sheen_img = Image.fromarray(sheen_layer, "RGBA")
sheen_mask = rounded_mask(FRONT, R)
g = Image.alpha_composite(g, fill(sheen_mask, sheen_img))

# scale the whole mark to a comfortable share of the tile, then centre it
GLYPH_HEIGHT = 610  # target glyph height in final output pixels (tile is 880)
box = g.getbbox()
glyph = g.crop(box)
scale = (GLYPH_HEIGHT * SS) / glyph.height
glyph = glyph.resize(
    (int(round(glyph.width * scale)), int(round(glyph.height * scale))),
    Image.LANCZOS,
)
target = (
    px(512) - glyph.width // 2,
    px(512) - glyph.height // 2,
)
img.alpha_composite(glyph, target)

# --- downsample -------------------------------------------------------------
out = img.resize((SIZE, SIZE), Image.LANCZOS)
out.save(OUT)
print(f"wrote {OUT} ({SIZE}x{SIZE})")
