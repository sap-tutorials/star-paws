"""Generate vibrant 2048x2048 stylized cartoon-arcade UV texture atlases for Star Paws.

4x4 grid of 512x512 hand-crafted comic/cel-styled game tiles:
  1. hero_holiday_atlas.webp   — Kasimir fur/eyes/SAP-tag, Sleigh-Fighter Star-Paws Wing Livery & Cat-Paw Rondel,
                                 comic-inked hull plates, cartoon gleaming gold, bold snowflake gift wrap & candy stripes
  2. cosmic_krampus_atlas.webp — Krampus jagged war-paint livery, glowing-seam dark armor, hazard stripes,
                                 comic-cracked cratered asteroid stone, glacial ice, lava coal & plasma cores
"""

from __future__ import annotations

import math
import random
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "site" / "static" / "assets" / "textures"
TILE = 512
ATLAS = TILE * 4  # 2048x2048


def clamp8(v: float) -> int:
    return max(0, min(255, int(round(v))))


def draw_rivet_row(
    draw: ImageDraw.ImageDraw,
    x0: float,
    y0: float,
    x1: float,
    y1: float,
    count: int,
    r: int = 4,
    dark: tuple[int, int, int] = (24, 18, 28),
    hi: tuple[int, int, int] = (255, 240, 220),
) -> None:
    if count < 2:
        return
    for i in range(count):
        t = i / (count - 1)
        x = x0 + (x1 - x0) * t
        y = y0 + (y1 - y0) * t
        draw.ellipse((x - r, y - r, x + r, y + r), fill=dark)
        draw.ellipse((x - r + 1, y - r + 1, x + r - 2, y + r - 2), fill=hi)


def draw_comic_panel(
    draw: ImageDraw.ImageDraw,
    box: tuple[int, int, int, int],
    fill: tuple[int, int, int],
    ink: tuple[int, int, int],
    hi: tuple[int, int, int],
    radius: int = 14,
    ink_w: int = 6,
) -> None:
    x0, y0, x1, y1 = box
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=ink, width=ink_w)
    # Cartoon inner cel highlight along top & left
    draw.line([(x0 + radius, y0 + ink_w + 2), (x1 - radius, y0 + ink_w + 2)], fill=hi, width=4)
    draw.line([(x0 + ink_w + 2, y0 + radius), (x0 + ink_w + 2, y1 - radius)], fill=hi, width=3)


def make_fur_tile(
    base_rgb: tuple[int, int, int],
    tip_rgb: tuple[int, int, int],
    dark_rgb: tuple[int, int, int],
    seed: int,
) -> Image.Image:
    rng = random.Random(seed)
    im = Image.new("RGB", (TILE, TILE), base_rgb)
    draw = ImageDraw.Draw(im)
    # Stylized cartoon fur tufts & brushstrokes
    for _ in range(260):
        x = rng.randint(-30, TILE + 30)
        y = rng.randint(-30, TILE + 30)
        rx, ry = rng.randint(14, 34), rng.randint(24, 52)
        c = dark_rgb if rng.random() < 0.45 else tip_rgb
        col = tuple(clamp8(base_rgb[i] * 0.65 + c[i] * 0.35) for i in range(3))
        draw.ellipse((x - rx, y - ry, x + rx, y + ry), fill=col)
    im = im.filter(ImageFilter.GaussianBlur(3))
    draw = ImageDraw.Draw(im)
    for _ in range(5200):
        x = rng.uniform(0, TILE)
        y = rng.uniform(0, TILE)
        dx = rng.uniform(-4.0, 4.0)
        dy = rng.uniform(14.0, 28.0)
        c = tip_rgb if rng.random() > 0.40 else dark_rgb
        blend = rng.uniform(0.45, 0.90)
        col = tuple(clamp8(base_rgb[i] * (1 - blend) + c[i] * blend) for i in range(3))
        draw.line([(x, y), (x + dx, y + dy)], fill=col, width=2)
    return im


def make_iris_tile() -> Image.Image:
    im = Image.new("RGB", (TILE, TILE), (12, 58, 165))
    px = im.load()
    cx, cy = TILE * 0.5, TILE * 0.5
    rad_scale = TILE * 0.48
    for y in range(TILE):
        for x in range(TILE):
            dx, dy = (x - cx) / rad_scale, (y - cy) / rad_scale
            r = math.hypot(dx, dy)
            ang = math.atan2(dy, dx)
            fib = 0.5 + 0.5 * math.sin(ang * 36.0 + math.sin(r * 9.0) * 1.4)
            if r < 0.48:
                col = (6, 8, 16)
            elif r < 0.94:
                t = (r - 0.48) / 0.46
                inner = (82, 224, 255)
                outer = (8, 44, 148)
                cr = inner[0] * (1 - t) + outer[0] * t + fib * 30
                cg = inner[1] * (1 - t) + outer[1] * t + fib * 36
                cb = inner[2] * (1 - t) + outer[2] * t + fib * 18
                limb = 1.0 - max(0.0, (t - 0.68) / 0.32) * 0.65
                col = (clamp8(cr * limb), clamp8(cg * limb), clamp8(cb * limb))
            else:
                col = (244, 248, 255)
            if math.hypot(dx + 0.22, dy + 0.24) < 0.16 or math.hypot(dx - 0.24, dy - 0.20) < 0.08:
                col = (255, 255, 255)
            px[x, y] = col
    return im


def make_sap_badge_tile() -> Image.Image:
    im = Image.new("RGB", (TILE, TILE), (8, 96, 214))
    draw = ImageDraw.Draw(im)
    for y in range(TILE):
        t = y / (TILE - 1)
        col = (clamp8(28 * (1 - t)), clamp8(168 * (1 - t) + 88 * t), clamp8(255 * (1 - t) + 205 * t))
        draw.line([(0, y), (TILE, y)], fill=col)
    draw.rounded_rectangle((18, 18, TILE - 19, TILE - 19), radius=24, outline=(18, 36, 78), width=10)
    draw.rounded_rectangle((28, 28, TILE - 29, TILE - 29), radius=18, outline=(175, 232, 255), width=6)
    try:
        font = ImageFont.truetype("arialbd.ttf", 176)
    except OSError:
        font = ImageFont.load_default()
    bbox = draw.textbbox((0, 0), "SAP", font=font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    tx = (TILE - tw) // 2 - 12
    ty = (TILE - th) // 2 - bbox[1]
    draw.text((tx + 6, ty + 8), "SAP", fill=(4, 34, 92), font=font)
    draw.text((tx, ty), "SAP", fill=(255, 255, 255), font=font)
    return im


def make_sleigh_red_hull_tile() -> Image.Image:
    """Bold comic-styled crimson starfighter fuselage plating with gold racing trim, dark-inked hatches & rivets!"""
    im = Image.new("RGB", (TILE, TILE), (218, 28, 46))
    draw = ImageDraw.Draw(im)
    # Warm cel-shaded gradient bands
    for y in range(TILE):
        wave = math.sin(y * 0.025) * 18.0
        c = (clamp8(222 + wave), clamp8(30 + wave * 0.4), clamp8(48 + wave * 0.4))
        draw.line([(0, y), (TILE, y)], fill=c)

    ink = (42, 8, 16)
    hi = (255, 132, 142)

    # Bold cartoon armored hull plates
    draw_comic_panel(draw, (22, 22, 246, 196), (226, 34, 52), ink, hi)
    draw_comic_panel(draw, (266, 22, 490, 196), (204, 22, 40), ink, hi)
    draw_comic_panel(draw, (22, 316, 326, 490), (214, 28, 46), ink, hi)
    draw_comic_panel(draw, (346, 316, 490, 490), (232, 42, 58), ink, hi)

    # Recessed dark vent Louvers inside top-right hatch
    for vy in range(56, 166, 22):
        draw.rounded_rectangle((302, vy, 454, vy + 11), radius=4, fill=(76, 12, 24), outline=ink, width=2)

    # Bold Gold + Ivory Rogue-Squadron fuselage racing stripe across center!
    draw.rectangle((0, 212, TILE, 298), fill=(252, 204, 56))
    draw.rectangle((0, 238, TILE, 272), fill=(250, 248, 244))
    draw.line([(0, 212), (TILE, 212)], fill=ink, width=7)
    draw.line([(0, 298), (TILE, 298)], fill=ink, width=7)
    draw.line([(0, 220), (TILE, 220)], fill=(255, 246, 180), width=4)

    # Cartoon rivets along plates
    draw_rivet_row(draw, 44, 42, 224, 42, 6, r=5, dark=ink, hi=hi)
    draw_rivet_row(draw, 44, 176, 224, 176, 6, r=5, dark=ink, hi=hi)
    draw_rivet_row(draw, 44, 338, 304, 338, 7, r=5, dark=ink, hi=hi)
    draw_rivet_row(draw, 44, 468, 304, 468, 7, r=5, dark=ink, hi=hi)
    return im


def make_sleigh_wing_livery_tile() -> Image.Image:
    """Custom Star-Paws Wing Livery: ivory armored wing, crimson Rogue-Squadron chevrons,
    dark-inked aileron flaps, rivets, and a bold Golden Cat-Paw Star Rondel in the center!
    """
    im = Image.new("RGB", (TILE, TILE), (242, 244, 250))
    draw = ImageDraw.Draw(im)
    ink = (28, 34, 52)
    crimson = (224, 28, 48)
    gold = (252, 198, 48)
    sap_blue = (18, 128, 242)

    # Outer comic panel frame
    draw_comic_panel(draw, (18, 18, TILE - 19, TILE - 19), (240, 243, 250), ink, (255, 255, 255), radius=20, ink_w=7)

    # Bold swept Rogue-Squadron Crimson & Gold Wing Stripes (top & bottom leading/trailing bands)
    draw.polygon([(26, 42), (TILE - 26, 42), (TILE - 26, 118), (26, 92)], fill=crimson, outline=ink)
    draw.line([(26, 92), (TILE - 26, 118)], fill=ink, width=6)
    draw.line([(26, 42), (TILE - 26, 42)], fill=ink, width=6)

    # Trailing-edge flap division seams & SAP blue accent tabs
    draw.rectangle((34, 404, 238, 476), fill=(216, 224, 238), outline=ink, width=6)
    draw.rectangle((274, 404, 478, 476), fill=(216, 224, 238), outline=ink, width=6)
    draw.rectangle((52, 420, 128, 460), fill=sap_blue, outline=ink, width=4)
    draw.rectangle((384, 420, 460, 460), fill=sap_blue, outline=ink, width=4)

    # Centerpiece: STAR PAWS GOLDEN CAT-PAW SQUADRON RONDEL!
    cx, cy = TILE // 2, 254
    draw.ellipse((cx - 104, cy - 104, cx + 104, cy + 104), fill=sap_blue, outline=ink, width=8)
    draw.ellipse((cx - 86, cy - 86, cx + 86, cy + 86), fill=gold, outline=ink, width=6)
    draw.ellipse((cx - 68, cy - 68, cx + 68, cy + 68), fill=(248, 250, 255), outline=ink, width=4)

    # Cute bold Cat Paw print inside the Squadron Rondel!
    draw.ellipse((cx - 32, cy - 8, cx + 32, cy + 44), fill=crimson, outline=ink, width=5)
    for tx, ty in ((-34, -26), (-12, -40), (12, -40), (34, -26)):
        draw.ellipse((cx + tx - 12, cy + ty - 15, cx + tx + 12, cy + ty + 15), fill=crimson, outline=ink, width=4)

    # Wing rivets
    draw_rivet_row(draw, 48, 138, 464, 156, 9, r=4, dark=ink, hi=(255, 255, 255))
    draw_rivet_row(draw, 48, 386, 464, 386, 9, r=4, dark=ink, hi=(255, 255, 255))
    return im


def make_cartoon_gold_tile() -> Image.Image:
    """Stylized cartoon gleaming gold with bold diagonal cel-sheen bands & filigree border!"""
    im = Image.new("RGB", (TILE, TILE), (242, 188, 42))
    px = im.load()
    for y in range(TILE):
        for x in range(TILE):
            diag = (x * 0.7 + y * 0.5) % 180.0
            if diag < 34:
                col = (255, 242, 158)
            elif diag < 58:
                col = (255, 218, 86)
            elif diag > 140:
                col = (196, 138, 18)
            else:
                col = (242, 188, 42)
            px[x, y] = col
    draw = ImageDraw.Draw(im)
    ink = (88, 52, 6)
    draw.rounded_rectangle((18, 18, TILE - 19, TILE - 19), radius=18, outline=ink, width=7)
    draw.rounded_rectangle((34, 34, TILE - 35, TILE - 35), radius=12, outline=(255, 248, 192), width=5)
    return im


def make_sap_tail_livery_tile() -> Image.Image:
    """Vibrant SAP Cyber-Blue tail-fin & cowling livery with golden chevrons & comic panel seams!"""
    im = Image.new("RGB", (TILE, TILE), (16, 124, 242))
    draw = ImageDraw.Draw(im)
    ink = (8, 32, 78)
    hi = (138, 218, 255)
    draw_comic_panel(draw, (18, 18, TILE - 19, TILE - 19), (18, 128, 245), ink, hi, radius=20, ink_w=7)
    # Bold Golden Double-Chevron Squadron Stripes!
    for y_off in (150, 235):
        pts = [
            (48, y_off + 65),
            (TILE // 2, y_off),
            (TILE - 48, y_off + 65),
            (TILE - 48, y_off + 110),
            (TILE // 2, y_off + 45),
            (48, y_off + 110),
        ]
        draw.polygon(pts, fill=(255, 208, 52), outline=ink)
    draw_rivet_row(draw, 52, 448, TILE - 52, 448, 8, r=5, dark=ink, hi=hi)
    return im


def make_velvet_knit_tile(base: tuple[int, int, int], hi: tuple[int, int, int]) -> Image.Image:
    im = Image.new("RGB", (TILE, TILE), base)
    draw = ImageDraw.Draw(im)
    # Stylized diagonal woven textile ribs
    for i in range(-TILE, TILE * 2, 22):
        draw.line([(i, 0), (i + TILE, TILE)], fill=hi, width=6)
    return im.filter(ImageFilter.GaussianBlur(1.2))


def make_sherpa_tile() -> Image.Image:
    rng = random.Random(103)
    im = Image.new("RGB", (TILE, TILE), (238, 242, 250))
    draw = ImageDraw.Draw(im)
    for _ in range(750):
        x, y = rng.randint(-12, TILE + 12), rng.randint(-12, TILE + 12)
        r = rng.randint(12, 26)
        shade = rng.randint(222, 255)
        draw.ellipse((x - r, y - r, x + r, y + r), fill=(shade, shade, 255), outline=(176, 188, 212), width=3)
    return im


def make_leather_collar_tile() -> Image.Image:
    im = Image.new("RGB", (TILE, TILE), (36, 44, 62))
    draw = ImageDraw.Draw(im)
    draw.rectangle((0, 0, TILE, 52), fill=(22, 28, 42))
    draw.rectangle((0, TILE - 52, TILE, TILE), fill=(22, 28, 42))
    for sy in (68, TILE - 68):
        for sx in range(24, TILE - 24, 38):
            draw.rounded_rectangle((sx, sy - 4, sx + 22, sy + 4), radius=3, fill=(210, 228, 252))
    return im


def make_gift_wrap_tile() -> Image.Image:
    """Bold cartoon emerald holiday wrapping paper with big crisp golden snowflakes & red holly!"""
    im = Image.new("RGB", (TILE, TILE), (18, 164, 76))
    draw = ImageDraw.Draw(im)
    # Diagonal festive emerald stripes
    for i in range(-TILE, TILE * 2, 64):
        draw.line([(i, 0), (i + TILE, TILE)], fill=(26, 188, 92), width=24)

    for gy in range(64, TILE, 128):
        for gx in range(64, TILE, 128):
            ox = gx + (32 if (gy // 128) % 2 else -16)
            for ang_deg in (0, 60, 120):
                rad = math.radians(ang_deg)
                dx, dy = math.cos(rad) * 28, math.sin(rad) * 28
                draw.line([(ox - dx, gy - dy), (ox + dx, gy + dy)], fill=(12, 88, 38), width=8)
                draw.line([(ox - dx, gy - dy), (ox + dx, gy + dy)], fill=(255, 228, 92), width=5)
            draw.ellipse((ox - 8, gy - 8, ox + 8, gy + 8), fill=(242, 36, 58), outline=(255, 255, 255), width=2)
    draw.rounded_rectangle((14, 14, TILE - 15, TILE - 15), radius=16, outline=(10, 82, 36), width=6)
    return im


def make_candy_cane_tile() -> Image.Image:
    im = Image.new("RGB", (TILE, TILE), (252, 250, 255))
    draw = ImageDraw.Draw(im)
    step = 128
    for i in range(-TILE * 2, TILE * 2, step):
        draw.line([(i, 0), (i + TILE, TILE)], fill=(232, 24, 46), width=48)
        draw.line([(i + 56, 0), (i + 56 + TILE, TILE)], fill=(24, 196, 86), width=12)
    return im


def make_krampus_obsidian_tile() -> Image.Image:
    """Dark comic-inked Krampus armor plates with glowing crimson power conduits & rivets!"""
    im = Image.new("RGB", (TILE, TILE), (42, 40, 58))
    draw = ImageDraw.Draw(im)
    ink = (12, 10, 18)
    hi = (98, 96, 132)
    draw_comic_panel(draw, (18, 18, 246, 236), (48, 46, 66), ink, hi, ink_w=7)
    draw_comic_panel(draw, (266, 18, 494, 236), (38, 36, 52), ink, hi, ink_w=7)
    draw_comic_panel(draw, (18, 276, 494, 494), (44, 42, 62), ink, hi, ink_w=7)
    # Glowing crimson energy seam across middle!
    draw.rectangle((0, 244, TILE, 268), fill=(196, 18, 38))
    draw.line([(0, 256), (TILE, 256)], fill=(255, 128, 96), width=5)
    draw_rivet_row(draw, 42, 42, 222, 42, 5, r=5, dark=ink, hi=hi)
    draw_rivet_row(draw, 42, 470, 470, 470, 9, r=5, dark=ink, hi=hi)
    return im


def make_krampus_warpaint_tile() -> Image.Image:
    """Menacing cartoon Krampus crimson war-paint with jagged black shark-teeth chevrons!"""
    im = Image.new("RGB", (TILE, TILE), (186, 22, 40))
    draw = ImageDraw.Draw(im)
    ink = (18, 8, 14)
    hi = (255, 98, 112)
    draw_comic_panel(draw, (18, 18, TILE - 19, TILE - 19), (192, 24, 42), ink, hi, ink_w=8)
    # Jagged black/gold demon-tooth warpaint across wing!
    teeth = []
    for x in range(24, TILE - 20, 60):
        teeth.extend([(x, 150), (x + 30, 290)])
    teeth.extend([(TILE - 24, 150), (TILE - 24, 340), (24, 340)])
    draw.polygon(teeth, fill=(32, 24, 38), outline=ink)
    for x in range(24, TILE - 48, 60):
        draw.line([(x, 150), (x + 30, 290), (x + 60, 150)], fill=(255, 186, 42), width=6)
    return im


def make_krampus_grappler_hazard_tile() -> Image.Image:
    """Industrial purple armor + bold yellow/black cartoon hazard stripes for Gift-Thief Grapplers!"""
    im = Image.new("RGB", (TILE, TILE), (104, 38, 142))
    draw = ImageDraw.Draw(im)
    ink = (24, 8, 38)
    hi = (196, 118, 242)
    draw_comic_panel(draw, (18, 18, TILE - 19, 198), (112, 42, 152), ink, hi, ink_w=7)
    draw_comic_panel(draw, (18, 314, TILE - 19, TILE - 19), (96, 34, 132), ink, hi, ink_w=7)
    # Bold diagonal yellow & black hazard caution band!
    band = Image.new("RGB", (TILE, 96), (250, 196, 38))
    bdraw = ImageDraw.Draw(band)
    for x in range(-120, TILE + 120, 64):
        bdraw.polygon([(x, 0), (x + 32, 0), (x - 16, 96), (x - 48, 96)], fill=(24, 22, 28))
    im.paste(band, (0, 208))
    draw.line([(0, 208), (TILE, 208)], fill=ink, width=7)
    draw.line([(0, 304), (TILE, 304)], fill=ink, width=7)
    return im


def make_horn_bone_tile() -> Image.Image:
    im = Image.new("RGB", (TILE, TILE), (212, 192, 158))
    draw = ImageDraw.Draw(im)
    for y in range(0, TILE, 32):
        t = y / TILE
        r_col = (clamp8(224 - t * 55), clamp8(204 - t * 55), clamp8(168 - t * 50))
        d_col = (clamp8(138 - t * 45), clamp8(118 - t * 42), clamp8(92 - t * 36))
        draw.rectangle((0, y, TILE, y + 22), fill=r_col)
        draw.rectangle((0, y + 22, TILE, y + 32), fill=d_col)
    return im.filter(ImageFilter.GaussianBlur(1.2))


def make_cartoon_asteroid_tile() -> Image.Image:
    """Stylized Borderlands / Wind-Waker comic-illustrated asteroid stone with inked craters & facets!"""
    rng = random.Random(404)
    im = Image.new("RGB", (TILE, TILE), (116, 114, 132))
    draw = ImageDraw.Draw(im)
    # Cel-shaded polygonal rock facets
    for _ in range(95):
        cx, cy = rng.randint(0, TILE), rng.randint(0, TILE)
        r = rng.randint(28, 76)
        pts = [(cx + math.cos(k * 1.047 + rng.uniform(-0.25, 0.25)) * r,
                cy + math.sin(k * 1.047 + rng.uniform(-0.25, 0.25)) * r) for k in range(6)]
        v = rng.choice([92, 108, 128, 144])
        draw.polygon(pts, fill=(v, v - 2, v + 12), outline=(58, 56, 72), width=3)

    # Bold cartoon impact craters with dark pit, inked rim, and bright crescent highlight!
    for _ in range(16):
        cx, cy = rng.randint(48, TILE - 48), rng.randint(48, TILE - 48)
        cr = rng.randint(20, 48)
        draw.ellipse((cx - cr - 5, cy - cr - 5, cx + cr + 5, cy + cr + 5), fill=(158, 160, 178), outline=(42, 40, 54), width=4)
        draw.ellipse((cx - cr + 5, cy - cr + 5, cx + cr - 3, cy + cr - 3), fill=(68, 66, 82))
    return im


def make_frost_ice_tile() -> Image.Image:
    rng = random.Random(909)
    im = Image.new("RGB", (TILE, TILE), (152, 224, 255))
    draw = ImageDraw.Draw(im)
    for _ in range(110):
        cx, cy = rng.randint(0, TILE), rng.randint(0, TILE)
        r = rng.randint(24, 68)
        pts = [(cx + math.cos(k * 1.256) * r, cy + math.sin(k * 1.256) * r) for k in range(5)]
        v = rng.choice([145, 178, 215, 244])
        draw.polygon(pts, fill=(clamp8(v * 0.72), clamp8(v * 0.94), 255), outline=(255, 255, 255), width=3)
    return im


def make_coal_lava_tile() -> Image.Image:
    rng = random.Random(666)
    im = Image.new("RGB", (TILE, TILE), (32, 28, 36))
    draw = ImageDraw.Draw(im)
    for _ in range(120):
        x, y = rng.randint(0, TILE), rng.randint(0, TILE)
        r = rng.randint(16, 40)
        v = rng.choice([22, 34, 46])
        draw.ellipse((x - r, y - r, x + r, y + r), fill=(v + 4, v, v + 6), outline=(14, 12, 18), width=3)
    for _ in range(24):
        x, y = rng.uniform(24, TILE - 24), rng.uniform(24, TILE - 24)
        ang = rng.uniform(0, math.tau)
        for _ in range(7):
            nx, ny = x + math.cos(ang) * 32, y + math.sin(ang) * 32
            draw.line([(x, y), (nx, ny)], fill=(228, 48, 12), width=10)
            draw.line([(x, y), (nx, ny)], fill=(255, 214, 58), width=4)
            x, y = nx, ny
            ang += rng.uniform(-0.8, 0.8)
    return im


def make_glow_tile(inner: tuple[int, int, int], outer: tuple[int, int, int]) -> Image.Image:
    im = Image.new("RGB", (TILE, TILE), outer)
    draw = ImageDraw.Draw(im)
    cx, cy = TILE // 2, TILE // 2
    steps = 36
    for i in range(steps, 0, -1):
        t = i / steps
        r = int(TILE * 0.5 * t)
        k = (1.0 - t) ** 1.5
        col = tuple(clamp8(outer[c] * (1 - k) + inner[c] * k) for c in range(3))
        draw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=col)
    return im


def paste_tile(atlas: Image.Image, col: int, row: int, tile_im: Image.Image) -> None:
    atlas.paste(tile_im.resize((TILE, TILE), Image.Resampling.LANCZOS), (col * TILE, row * TILE))


def build_hero_holiday_atlas() -> Image.Image:
    atlas = Image.new("RGB", (ATLAS, ATLAS), (128, 128, 128))
    paste_tile(atlas, 0, 0, make_fur_tile((102, 112, 128), (156, 168, 186), (54, 60, 74), 11))
    paste_tile(atlas, 1, 0, make_fur_tile((240, 242, 248), (255, 255, 255), (196, 206, 222), 22))
    paste_tile(atlas, 2, 0, make_velvet_knit_tile((238, 124, 144), (255, 186, 200)))
    paste_tile(atlas, 3, 0, make_iris_tile())

    paste_tile(atlas, 0, 1, make_sap_badge_tile())
    paste_tile(atlas, 1, 1, make_velvet_knit_tile((218, 24, 40), (255, 92, 104)))
    paste_tile(atlas, 2, 1, make_sherpa_tile())
    paste_tile(atlas, 3, 1, make_leather_collar_tile())

    paste_tile(atlas, 0, 2, make_sleigh_red_hull_tile())
    paste_tile(atlas, 1, 2, make_sleigh_wing_livery_tile())
    paste_tile(atlas, 2, 2, make_cartoon_gold_tile())
    paste_tile(atlas, 3, 2, make_sap_tail_livery_tile())

    paste_tile(atlas, 0, 3, make_gift_wrap_tile())
    paste_tile(atlas, 1, 3, make_cartoon_gold_tile())
    paste_tile(atlas, 2, 3, make_candy_cane_tile())
    paste_tile(atlas, 3, 3, make_glow_tile((255, 255, 255), (38, 218, 255)))
    return atlas


def build_cosmic_krampus_atlas() -> Image.Image:
    atlas = Image.new("RGB", (ATLAS, ATLAS), (64, 64, 64))
    paste_tile(atlas, 0, 0, make_krampus_obsidian_tile())
    paste_tile(atlas, 1, 0, make_krampus_warpaint_tile())
    paste_tile(atlas, 2, 0, make_horn_bone_tile())
    paste_tile(atlas, 3, 0, make_krampus_grappler_hazard_tile())

    paste_tile(atlas, 0, 1, make_cartoon_asteroid_tile())
    paste_tile(atlas, 1, 1, make_frost_ice_tile())
    paste_tile(atlas, 2, 1, make_coal_lava_tile())
    paste_tile(atlas, 3, 1, make_glow_tile((240, 255, 255), (42, 192, 255)))

    paste_tile(atlas, 0, 2, make_glow_tile((255, 246, 138), (248, 38, 12)))
    paste_tile(atlas, 1, 2, make_glow_tile((230, 255, 200), (32, 236, 82)))
    paste_tile(atlas, 2, 2, make_krampus_obsidian_tile())
    paste_tile(atlas, 3, 2, make_krampus_warpaint_tile())

    paste_tile(atlas, 0, 3, make_velvet_knit_tile((228, 28, 52), (255, 122, 142)))
    paste_tile(atlas, 1, 3, make_glow_tile((255, 255, 220), (255, 48, 68)))
    paste_tile(atlas, 2, 3, make_glow_tile((255, 255, 220), (48, 248, 108)))
    paste_tile(atlas, 3, 3, make_glow_tile((255, 255, 220), (255, 208, 42)))
    return atlas


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    hero_path = OUT_DIR / "hero_holiday_atlas.webp"
    krampus_path = OUT_DIR / "cosmic_krampus_atlas.webp"

    hero = build_hero_holiday_atlas()
    hero.save(hero_path, "WEBP", quality=88, method=6)

    krampus = build_cosmic_krampus_atlas()
    krampus.save(krampus_path, "WEBP", quality=88, method=6)

    print(f"Generated {hero_path.name:28s} ({hero_path.stat().st_size / 1024:6.1f} KB)")
    print(f"Generated {krampus_path.name:28s} ({krampus_path.stat().st_size / 1024:6.1f} KB)")


if __name__ == "__main__":
    main()
