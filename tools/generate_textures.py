"""Generate vibrant 2048x2048 smooth modern cartoon-arcade UV texture atlases for Star Paws.

4x4 grid of 512x512 2x-supersampled (1024->512 LANCZOS) clean vector/cel-styled game tiles:
  1. hero_holiday_atlas.webp   — Kasimir smooth cartoon fur/eyes/SAP-tag, Sleigh-Fighter Star-Paws Wing Livery & Cat-Paw Rondel,
                                 sleek comic-inked hull plates, silky cartoon gleaming gold, holiday gift wrap & smooth candy stripes
  2. cosmic_krampus_atlas.webp — Krampus war-paint livery, glowing-seam dark armor, hazard stripes,
                                 stylized cartoon cratered asteroid stone, sleek crystal ice, lava coal & plasma cores
"""

from __future__ import annotations

import math
import random
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "site" / "static" / "assets" / "textures"
TILE = 512
SS = 2  # 2x supersampling (1024x1024 -> 512x512 LANCZOS) for razor-smooth anti-aliased cartoon art
ST = TILE * SS
ATLAS = TILE * 4  # 2048x2048

# Exact 16px bleed margin (32px at 2x SS) -> inner 480x480 region matches pad=0.03125 in export_blender.py
PAD_PX = 16
INNER_PX = TILE - 2 * PAD_PX  # 480


def clamp8(v: float) -> int:
    return max(0, min(255, int(round(v))))


def smoothstep(edge0: float, edge1: float, x: float) -> float:
    t = max(0.0, min(1.0, (x - edge0) / max(edge1 - edge0, 1e-6)))
    return t * t * (3.0 - 2.0 * t)


def lerp_rgb(
    a: tuple[float, float, float], b: tuple[float, float, float], t: float
) -> tuple[int, int, int]:
    t = max(0.0, min(1.0, t))
    return (
        clamp8(a[0] + (b[0] - a[0]) * t),
        clamp8(a[1] + (b[1] - a[1]) * t),
        clamp8(a[2] + (b[2] - a[2]) * t),
    )


def finish_ss(im: Image.Image) -> Image.Image:
    if im.size != (TILE, TILE):
        return im.resize((TILE, TILE), Image.Resampling.LANCZOS)
    return im


def draw_rivet_row(
    draw: ImageDraw.ImageDraw,
    x0: float,
    y0: float,
    x1: float,
    y1: float,
    count: int,
    r: int = 8,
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
        draw.ellipse((x - r + 2, y - r + 2, x + r - 3, y + r - 3), fill=hi)


def draw_comic_panel(
    draw: ImageDraw.ImageDraw,
    box: tuple[int, int, int, int],
    fill: tuple[int, int, int],
    ink: tuple[int, int, int],
    hi: tuple[int, int, int],
    radius: int = 28,
    ink_w: int = 10,
) -> None:
    x0, y0, x1, y1 = box
    draw.rounded_rectangle(box, radius=radius, fill=fill, outline=ink, width=ink_w)
    # Clean cartoon inner cel highlight along top & left
    draw.line([(x0 + radius, y0 + ink_w + 4), (x1 - radius, y0 + ink_w + 4)], fill=hi, width=6)
    draw.line([(x0 + ink_w + 4, y0 + radius), (x0 + ink_w + 4, y1 - radius)], fill=hi, width=5)


def make_fur_tile(
    base_rgb: tuple[int, int, int],
    tip_rgb: tuple[int, int, int],
    dark_rgb: tuple[int, int, int],
    seed: int,
) -> Image.Image:
    """Clean, silky modern animated/cartoon fur coat (matches sleek Kasimir emblem, zero grainy noise or blotches)."""
    im = Image.new("RGB", (TILE, TILE), base_rgb)
    px = im.load()
    # Smooth seamless directional cartoon fur waves across INNER_PX (480px)
    p_x = INNER_PX / 12.0  # 40px seamless horizontal tuft period
    p_y = INNER_PX / 4.0   # 120px seamless vertical fur flow period
    phase_off = seed * 0.73
    for y in range(TILE):
        ny = (y - PAD_PX) / p_y
        for x in range(TILE):
            nx = (x - PAD_PX) / p_x
            # Soft flowing directional fur strands (smooth analytic cosine waves, 100% seamless!)
            strand = 0.5 + 0.5 * math.sin(nx * math.tau + 0.45 * math.sin(ny * math.tau + phase_off))
            flow = 0.5 + 0.5 * math.cos(ny * math.tau + 0.35 * math.sin(nx * math.tau * 0.5))
            hi_mix = (strand * 0.65 + flow * 0.35) * 0.22
            sh_mix = ((1.0 - strand) * 0.6 + (1.0 - flow) * 0.4) * 0.16
            r = base_rgb[0] * (1.0 - hi_mix - sh_mix) + tip_rgb[0] * hi_mix + dark_rgb[0] * sh_mix
            g = base_rgb[1] * (1.0 - hi_mix - sh_mix) + tip_rgb[1] * hi_mix + dark_rgb[1] * sh_mix
            b = base_rgb[2] * (1.0 - hi_mix - sh_mix) + tip_rgb[2] * hi_mix + dark_rgb[2] * sh_mix
            px[x, y] = (clamp8(r), clamp8(g), clamp8(b))
    return im


def make_iris_tile() -> Image.Image:
    """Crisp, glossy modern animated-film blue cat iris with anti-aliased pupil & catchlights."""
    im = Image.new("RGB", (ST, ST), (244, 248, 255))
    px = im.load()
    cx, cy = ST * 0.5, ST * 0.5
    rad_scale = ST * 0.48
    for y in range(ST):
        dy = (y - cy) / rad_scale
        for x in range(ST):
            dx = (x - cx) / rad_scale
            r = math.hypot(dx, dy)
            ang = math.atan2(dy, dx)
            fib = 0.5 + 0.5 * math.sin(ang * 28.0 + math.sin(r * 7.0) * 1.1)

            # Smooth radial iris color
            t = max(0.0, min(1.0, (r - 0.45) / 0.48))
            inner = (92, 232, 255)
            outer = (10, 52, 162)
            cr = inner[0] * (1.0 - t) + outer[0] * t + fib * 22.0
            cg = inner[1] * (1.0 - t) + outer[1] * t + fib * 26.0
            cb = inner[2] * (1.0 - t) + outer[2] * t + fib * 14.0
            # Dark limbal ring near outer edge
            limb = 1.0 - smoothstep(0.68, 0.96, t) * 0.72
            iris_col = (cr * limb, cg * limb, cb * limb)

            # Anti-aliased pupil blend
            pupil_mask = smoothstep(0.45, 0.485, r)
            col_f = (
                8.0 * (1.0 - pupil_mask) + iris_col[0] * pupil_mask,
                10.0 * (1.0 - pupil_mask) + iris_col[1] * pupil_mask,
                20.0 * (1.0 - pupil_mask) + iris_col[2] * pupil_mask,
            )

            # Anti-aliased outer sclera blend
            sclera_mask = smoothstep(0.92, 0.955, r)
            col_f = (
                col_f[0] * (1.0 - sclera_mask) + 244.0 * sclera_mask,
                col_f[1] * (1.0 - sclera_mask) + 248.0 * sclera_mask,
                col_f[2] * (1.0 - sclera_mask) + 255.0 * sclera_mask,
            )

            # Softly anti-aliased studio catchlights
            d1 = math.hypot(dx + 0.22, dy + 0.24)
            d2 = math.hypot(dx - 0.24, dy - 0.20)
            glint = max(1.0 - smoothstep(0.145, 0.17, d1), 1.0 - smoothstep(0.068, 0.09, d2))
            if glint > 0.0:
                col_f = (
                    col_f[0] * (1.0 - glint) + 255.0 * glint,
                    col_f[1] * (1.0 - glint) + 255.0 * glint,
                    col_f[2] * (1.0 - glint) + 255.0 * glint,
                )
            px[x, y] = (clamp8(col_f[0]), clamp8(col_f[1]), clamp8(col_f[2]))
    return finish_ss(im)


def make_sap_badge_tile() -> Image.Image:
    im = Image.new("RGB", (ST, ST), (8, 96, 214))
    draw = ImageDraw.Draw(im)
    for y in range(ST):
        t = y / (ST - 1)
        col = (
            clamp8(28 * (1 - t)),
            clamp8(172 * (1 - t) + 88 * t),
            clamp8(255 * (1 - t) + 205 * t),
        )
        draw.line([(0, y), (ST, y)], fill=col)
    draw.rounded_rectangle((36, 36, ST - 37, ST - 37), radius=48, outline=(16, 34, 76), width=18)
    draw.rounded_rectangle((56, 56, ST - 57, ST - 57), radius=36, outline=(175, 232, 255), width=10)
    try:
        font = ImageFont.truetype("arialbd.ttf", 348)
    except OSError:
        font = ImageFont.load_default()
    bbox = draw.textbbox((0, 0), "SAP", font=font)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    tx = (ST - tw) // 2 - 20
    ty = (ST - th) // 2 - bbox[1]
    draw.text((tx + 12, ty + 14), "SAP", fill=(4, 34, 92), font=font)
    draw.text((tx, ty), "SAP", fill=(255, 255, 255), font=font)
    return finish_ss(im)


def make_sleigh_red_hull_tile() -> Image.Image:
    """Sleek modern cartoon crimson starfighter fuselage plating with clean gold racing trim & smooth panels."""
    im = Image.new("RGB", (ST, ST), (218, 28, 46))
    draw = ImageDraw.Draw(im)
    # Smooth warm cel-shaded gradient
    for y in range(ST):
        t = y / (ST - 1)
        wave = math.sin(t * math.tau) * 14.0
        c = (clamp8(222 + wave), clamp8(30 + wave * 0.35), clamp8(48 + wave * 0.35))
        draw.line([(0, y), (ST, y)], fill=c)

    ink = (48, 10, 18)
    hi = (255, 138, 148)

    # Clean cartoon armored hull plates
    draw_comic_panel(draw, (44, 44, 492, 384), (228, 34, 52), ink, hi, radius=28, ink_w=10)
    draw_comic_panel(draw, (532, 44, 980, 384), (206, 22, 40), ink, hi, radius=28, ink_w=10)
    draw_comic_panel(draw, (44, 640, 652, 980), (216, 28, 46), ink, hi, radius=28, ink_w=10)
    draw_comic_panel(draw, (692, 640, 980, 980), (234, 42, 58), ink, hi, radius=28, ink_w=10)

    # Clean recessed vent louvers inside top-right hatch
    for vy in range(112, 332, 44):
        draw.rounded_rectangle((604, vy, 908, vy + 20), radius=8, fill=(84, 14, 26), outline=ink, width=4)

    # Sleek Gold + Ivory Rogue-Squadron fuselage racing stripe across center
    draw.rectangle((0, 424, ST, 596), fill=(252, 206, 58))
    draw.rectangle((0, 476, ST, 544), fill=(252, 250, 246))
    draw.line([(0, 424), (ST, 424)], fill=ink, width=12)
    draw.line([(0, 596), (ST, 596)], fill=ink, width=12)
    draw.line([(0, 440), (ST, 440)], fill=(255, 246, 188), width=7)

    # Smooth cartoon rivets along plates
    draw_rivet_row(draw, 88, 84, 448, 84, 6, r=8, dark=ink, hi=hi)
    draw_rivet_row(draw, 88, 348, 448, 348, 6, r=8, dark=ink, hi=hi)
    draw_rivet_row(draw, 88, 680, 608, 680, 7, r=8, dark=ink, hi=hi)
    draw_rivet_row(draw, 88, 936, 608, 936, 7, r=8, dark=ink, hi=hi)
    return finish_ss(im)


def make_sleigh_wing_livery_tile() -> Image.Image:
    """Custom Star-Paws Wing Livery: clean ivory wing, crimson chevron band, SAP flaps & Golden Cat-Paw Rondel."""
    im = Image.new("RGB", (ST, ST), (242, 245, 252))
    draw = ImageDraw.Draw(im)
    ink = (28, 34, 52)
    crimson = (226, 28, 48)
    gold = (252, 200, 48)
    sap_blue = (18, 128, 242)

    draw_comic_panel(
        draw, (36, 36, ST - 37, ST - 37), (242, 245, 252), ink, (255, 255, 255), radius=40, ink_w=12
    )

    # Swept Rogue-Squadron Crimson Wing Stripe
    draw.polygon([(52, 84), (ST - 52, 84), (ST - 52, 236), (52, 184)], fill=crimson)
    draw.line([(52, 184), (ST - 52, 236)], fill=ink, width=10)
    draw.line([(52, 84), (ST - 52, 84)], fill=ink, width=10)
    draw.line([(52, 98), (ST - 52, 98)], fill=(255, 134, 146), width=6)

    # Trailing-edge flap seams & SAP blue accent tabs
    draw.rounded_rectangle((68, 808, 476, 952), radius=14, fill=(220, 228, 242), outline=ink, width=10)
    draw.rounded_rectangle((548, 808, 956, 952), radius=14, fill=(220, 228, 242), outline=ink, width=10)
    draw.rounded_rectangle((104, 840, 256, 920), radius=10, fill=sap_blue, outline=ink, width=8)
    draw.rounded_rectangle((768, 840, 920, 920), radius=10, fill=sap_blue, outline=ink, width=8)

    # Centerpiece: STAR PAWS GOLDEN CAT-PAW SQUADRON RONDEL
    cx, cy = ST // 2, 508
    draw.ellipse((cx - 208, cy - 208, cx + 208, cy + 208), fill=sap_blue, outline=ink, width=14)
    draw.ellipse((cx - 172, cy - 172, cx + 172, cy + 172), fill=gold, outline=ink, width=10)
    draw.ellipse((cx - 136, cy - 136, cx + 136, cy + 136), fill=(250, 252, 255), outline=ink, width=8)

    # Smooth Cat Paw print inside the Squadron Rondel
    draw.ellipse((cx - 64, cy - 16, cx + 64, cy + 88), fill=crimson, outline=ink, width=9)
    for tx, ty in ((-68, -52), (-24, -80), (24, -80), (68, -52)):
        draw.ellipse((cx + tx - 24, cy + ty - 30, cx + tx + 24, cy + ty + 30), fill=crimson, outline=ink, width=8)

    draw_rivet_row(draw, 96, 276, 928, 312, 9, r=7, dark=ink, hi=(255, 255, 255))
    draw_rivet_row(draw, 96, 772, 928, 772, 9, r=7, dark=ink, hi=(255, 255, 255))
    return finish_ss(im)


def make_cartoon_gold_tile() -> Image.Image:
    """Silky-smooth modern cartoon gleaming gold with seamless anti-aliased cel sheen bands (zero jagged steps!)."""
    im = Image.new("RGB", (TILE, TILE), (246, 194, 46))
    px = im.load()
    # Seamless period across INNER_PX (480px) = 2 exact bands of 240px so curved runners & halos wrap cleanly!
    period = INNER_PX / 2.0
    deep = (206.0, 146.0, 20.0)
    mid = (246.0, 194.0, 46.0)
    bright = (255.0, 224.0, 102.0)
    glint = (255.0, 248.0, 188.0)

    for y in range(TILE):
        for x in range(TILE):
            phase = ((x - PAD_PX) + (y - PAD_PX)) % period
            u = phase / period  # [0, 1)
            # Smooth stylized cartoon specular ribbon
            hi_band = smoothstep(0.10, 0.16, u) * (1.0 - smoothstep(0.28, 0.34, u))
            core_glint = smoothstep(0.15, 0.19, u) * (1.0 - smoothstep(0.22, 0.26, u))
            shadow_band = smoothstep(0.66, 0.74, u) * (1.0 - smoothstep(0.86, 0.94, u))

            r = mid[0] * (1.0 - shadow_band) + deep[0] * shadow_band
            g = mid[1] * (1.0 - shadow_band) + deep[1] * shadow_band
            b = mid[2] * (1.0 - shadow_band) + deep[2] * shadow_band

            r = r * (1.0 - hi_band) + bright[0] * hi_band
            g = g * (1.0 - hi_band) + bright[1] * hi_band
            b = b * (1.0 - hi_band) + bright[2] * hi_band

            r = r * (1.0 - core_glint) + glint[0] * core_glint
            g = g * (1.0 - core_glint) + glint[1] * core_glint
            b = b * (1.0 - core_glint) + glint[2] * core_glint

            px[x, y] = (clamp8(r), clamp8(g), clamp8(b))
    return im


def make_sap_tail_livery_tile() -> Image.Image:
    """Vibrant SAP Cyber-Blue tail-fin & cowling livery with razor-smooth golden chevrons."""
    im = Image.new("RGB", (ST, ST), (16, 124, 242))
    draw = ImageDraw.Draw(im)
    ink = (8, 32, 78)
    hi = (138, 218, 255)
    draw_comic_panel(draw, (36, 36, ST - 37, ST - 37), (18, 128, 245), ink, hi, radius=40, ink_w=12)
    for y_off in (300, 470):
        pts = [
            (96, y_off + 130),
            (ST // 2, y_off),
            (ST - 96, y_off + 130),
            (ST - 96, y_off + 220),
            (ST // 2, y_off + 90),
            (96, y_off + 220),
        ]
        draw.polygon(pts, fill=(255, 210, 54), outline=ink, width=10)
    draw_rivet_row(draw, 104, 896, ST - 104, 896, 8, r=9, dark=ink, hi=hi)
    return finish_ss(im)


def make_velvet_knit_tile(base: tuple[int, int, int], hi: tuple[int, int, int]) -> Image.Image:
    """Smooth modern cartoon plush velvet fabric (soft subtle tonal weave, zero jagged diagonal sticks!)."""
    im = Image.new("RGB", (TILE, TILE), base)
    px = im.load()
    period = INNER_PX / 6.0  # 80px exact seamless period
    for y in range(TILE):
        for x in range(TILE):
            u = ((x - PAD_PX) + (y - PAD_PX)) / period
            v = ((x - PAD_PX) - (y - PAD_PX)) / (period * 1.5)
            wave = 0.5 + 0.5 * math.sin(u * math.tau)
            sheen = 0.5 + 0.5 * math.cos(v * math.tau)
            t = 0.16 * wave + 0.10 * sheen
            px[x, y] = lerp_rgb(base, hi, t)
    return im


def make_sherpa_tile() -> Image.Image:
    """Soft, fluffy modern cartoon sherpa wool (clean cloud-like tufts, no harsh dark polka-dot rings)."""
    rng = random.Random(103)
    im = Image.new("RGB", (ST, ST), (240, 244, 252))
    draw = ImageDraw.Draw(im)
    # Soft cool shadow puffs underneath
    for _ in range(180):
        x, y = rng.randint(-40, ST + 40), rng.randint(-40, ST + 40)
        r = rng.randint(32, 68)
        draw.ellipse((x - r, y - r, x + r, y + r), fill=(214, 224, 242))
    im = im.filter(ImageFilter.GaussianBlur(12))
    draw = ImageDraw.Draw(im)
    # Bright creamy fluffy cloud puffs on top
    for _ in range(220):
        x, y = rng.randint(-30, ST + 30), rng.randint(-30, ST + 30)
        r = rng.randint(24, 54)
        shade = rng.randint(242, 255)
        draw.ellipse((x - r, y - r, x + r, y + r), fill=(shade, shade, 255))
    im = im.filter(ImageFilter.GaussianBlur(5))
    return finish_ss(im)


def make_leather_collar_tile() -> Image.Image:
    im = Image.new("RGB", (ST, ST), (36, 46, 66))
    draw = ImageDraw.Draw(im)
    # Smooth subtle leather sheen band across center
    for y in range(ST):
        t = abs(y / (ST - 1) - 0.5) * 2.0
        glow = max(0.0, 1.0 - t * 1.4)
        c = lerp_rgb((34, 42, 62), (62, 76, 106), glow * 0.65)
        draw.line([(0, y), (ST, y)], fill=c)
    draw.rectangle((0, 0, ST, 104), fill=(20, 26, 40))
    draw.rectangle((0, ST - 104, ST, ST), fill=(20, 26, 40))
    for sy in (136, ST - 136):
        for sx in range(48, ST - 48, 76):
            draw.rounded_rectangle((sx, sy - 7, sx + 44, sy + 7), radius=6, fill=(214, 232, 255))
    return finish_ss(im)


def make_gift_wrap_tile() -> Image.Image:
    """Clean 2x-supersampled modern cartoon emerald holiday wrapping paper with crisp golden snowflakes & holly."""
    im = Image.new("RGB", (ST, ST), (16, 162, 78))
    draw = ImageDraw.Draw(im)
    # Smooth diagonal festive emerald stripes
    for i in range(-ST, ST * 2, 128):
        draw.polygon([(i, 0), (i + 54, 0), (i + 54 + ST, ST), (i + ST, ST)], fill=(28, 192, 96))

    for gy in range(128, ST, 256):
        for gx in range(128, ST, 256):
            ox = gx + (64 if (gy // 256) % 2 else -32)
            for ang_deg in (0, 60, 120):
                rad = math.radians(ang_deg)
                dx, dy = math.cos(rad) * 58, math.sin(rad) * 58
                draw.line([(ox - dx, gy - dy), (ox + dx, gy + dy)], fill=(10, 86, 38), width=18)
                draw.line([(ox - dx, gy - dy), (ox + dx, gy + dy)], fill=(255, 230, 96), width=10)
            draw.ellipse((ox - 18, gy - 18, ox + 18, gy + 18), fill=(242, 36, 58), outline=(255, 255, 255), width=5)
    draw.rounded_rectangle((28, 28, ST - 29, ST - 29), radius=32, outline=(10, 84, 36), width=12)
    return finish_ss(im)


def make_candy_cane_tile() -> Image.Image:
    """Razor-smooth, glossy, modern cartoon peppermint candy cane stripes!

    Evaluated analytically with smoothstep anti-aliasing and exact periodicity across INNER_PX (480px)
    so spiral-mapped candy canes and wingtip peppermint laser pods wrap seamlessly with ZERO pixelation!
    """
    im = Image.new("RGB", (TILE, TILE), (254, 252, 255))
    px = im.load()

    # 3 crisp diagonal stripe cycles across the 480px inner box -> bold, readable, ultra-clean cartoon stripes!
    period = INNER_PX / 3.0  # 160.0 px exact period
    aa = 0.016  # smooth subpixel anti-alias edge width

    cream = (254.0, 252.0, 255.0)
    red_main = (236.0, 26.0, 48.0)
    red_hi = (255.0, 92.0, 108.0)
    mint_green = (24.0, 198.0, 94.0)

    for y in range(TILE):
        for x in range(TILE):
            # Diagonal phase along (u + v) with exact period 160px
            u = (((x - PAD_PX) + (y - PAD_PX)) % period) / period  # [0, 1)

            # Bold red primary ribbon: u in [0.06, 0.42]
            m_red = smoothstep(0.06 - aa, 0.06 + aa, u) * (1.0 - smoothstep(0.42 - aa, 0.42 + aa, u))
            # Subtle glossy highlight streak inside the red ribbon
            m_red_hi = smoothstep(0.14, 0.20, u) * (1.0 - smoothstep(0.24, 0.30, u))

            # Crisp festive emerald-mint pinstripe: u in [0.56, 0.68]
            m_green = smoothstep(0.56 - aa, 0.56 + aa, u) * (1.0 - smoothstep(0.68 - aa, 0.68 + aa, u))

            # Subtle creamy highlight sheen across the white candy glaze
            r, g, b = cream
            if m_red > 0.0:
                rr = red_main[0] * (1.0 - m_red_hi * 0.45) + red_hi[0] * (m_red_hi * 0.45)
                rg = red_main[1] * (1.0 - m_red_hi * 0.45) + red_hi[1] * (m_red_hi * 0.45)
                rb = red_main[2] * (1.0 - m_red_hi * 0.45) + red_hi[2] * (m_red_hi * 0.45)
                r = r * (1.0 - m_red) + rr * m_red
                g = g * (1.0 - m_red) + rg * m_red
                b = b * (1.0 - m_red) + rb * m_red
            if m_green > 0.0:
                r = r * (1.0 - m_green) + mint_green[0] * m_green
                g = g * (1.0 - m_green) + mint_green[1] * m_green
                b = b * (1.0 - m_green) + mint_green[2] * m_green

            px[x, y] = (clamp8(r), clamp8(g), clamp8(b))
    return im


def make_krampus_obsidian_tile() -> Image.Image:
    """Sleek 2x-supersampled dark comic-inked Krampus armor plates with glowing crimson power conduits."""
    im = Image.new("RGB", (ST, ST), (42, 40, 58))
    draw = ImageDraw.Draw(im)
    ink = (12, 10, 18)
    hi = (102, 100, 138)
    draw_comic_panel(draw, (36, 36, 492, 468), (48, 46, 68), ink, hi, radius=28, ink_w=12)
    draw_comic_panel(draw, (532, 36, 988, 468), (38, 36, 54), ink, hi, radius=28, ink_w=12)
    draw_comic_panel(draw, (36, 556, 988, 988), (44, 42, 64), ink, hi, radius=28, ink_w=12)
    # Glowing crimson energy seam across middle
    draw.rectangle((0, 488, ST, 536), fill=(204, 20, 40))
    draw.line([(0, 512), (ST, 512)], fill=(255, 136, 98), width=10)
    draw_rivet_row(draw, 84, 84, 444, 84, 5, r=8, dark=ink, hi=hi)
    draw_rivet_row(draw, 84, 940, 940, 940, 9, r=8, dark=ink, hi=hi)
    return finish_ss(im)


def make_krampus_warpaint_tile() -> Image.Image:
    """Clean 2x-supersampled Krampus crimson war-paint with crisp shark-teeth chevrons neatly inside panel."""
    im = Image.new("RGB", (ST, ST), (186, 22, 40))
    draw = ImageDraw.Draw(im)
    ink = (18, 8, 14)
    hi = (255, 102, 118)
    draw_comic_panel(draw, (36, 36, ST - 37, ST - 37), (194, 24, 44), ink, hi, radius=32, ink_w=14)

    # 8 exact symmetrical shark teeth neatly clipped between x=56 and x=ST-56
    x0, x1 = 56, ST - 56
    n_teeth = 7
    step = (x1 - x0) / n_teeth
    teeth: list[tuple[float, float]] = []
    for i in range(n_teeth):
        xa = x0 + i * step
        xm = xa + step * 0.5
        teeth.extend([(xa, 310.0), (xm, 560.0)])
    teeth.extend([(float(x1), 310.0), (float(x1), 670.0), (float(x0), 670.0)])
    draw.polygon(teeth, fill=(30, 22, 38), outline=ink, width=8)
    for i in range(n_teeth):
        xa = x0 + i * step
        xm = xa + step * 0.5
        xb = xa + step
        draw.line([(xa, 310.0), (xm, 560.0), (xb, 310.0)], fill=(255, 192, 46), width=12)
    return finish_ss(im)


def make_krampus_grappler_hazard_tile() -> Image.Image:
    """2x-supersampled purple industrial armor + razor-clean yellow/black cartoon hazard caution stripes."""
    im = Image.new("RGB", (ST, ST), (104, 38, 142))
    draw = ImageDraw.Draw(im)
    ink = (24, 8, 38)
    hi = (196, 118, 242)
    draw_comic_panel(draw, (36, 36, ST - 37, 396), (112, 42, 154), ink, hi, radius=28, ink_w=12)
    draw_comic_panel(draw, (36, 628, ST - 37, ST - 37), (96, 34, 134), ink, hi, radius=28, ink_w=12)

    band = Image.new("RGB", (ST, 192), (252, 198, 40))
    bdraw = ImageDraw.Draw(band)
    for x in range(-240, ST + 240, 128):
        bdraw.polygon([(x, 0), (x + 64, 0), (x - 32, 192), (x - 96, 192)], fill=(24, 22, 28))
    im.paste(band, (0, 416))
    draw.line([(0, 416), (ST, 416)], fill=ink, width=12)
    draw.line([(0, 608), (ST, 608)], fill=ink, width=12)
    return finish_ss(im)


def make_horn_bone_tile() -> Image.Image:
    """Smooth cartoon banded ivory-bone horn texture (seamless vertical ridges, no harsh steps)."""
    im = Image.new("RGB", (TILE, TILE), (218, 198, 162))
    px = im.load()
    period = INNER_PX / 8.0  # 60px exact seamless ridge period
    for y in range(TILE):
        t_grad = max(0.0, min(1.0, (y - PAD_PX) / INNER_PX))
        ridge = 0.5 + 0.5 * math.sin(((y - PAD_PX) / period) * math.tau)
        ridge_s = smoothstep(0.15, 0.85, ridge)
        base_r = 228.0 - t_grad * 52.0
        base_g = 208.0 - t_grad * 52.0
        base_b = 172.0 - t_grad * 46.0
        shade = 0.72 + 0.28 * ridge_s
        col = (clamp8(base_r * shade), clamp8(base_g * shade), clamp8(base_b * shade))
        for x in range(TILE):
            px[x, y] = col
    return im


def make_cartoon_asteroid_tile() -> Image.Image:
    """Clean, modern cel-shaded cartoon asteroid stone with smooth sculpted craters & soft rock planes."""
    rng = random.Random(404)
    im = Image.new("RGB", (ST, ST), (118, 118, 138))
    draw = ImageDraw.Draw(im)

    # Soft broad cel-shaded rock color planes (no chaotic harsh outlines!)
    for _ in range(55):
        cx, cy = rng.randint(-60, ST + 60), rng.randint(-60, ST + 60)
        r = rng.randint(70, 170)
        pts = [
            (
                cx + math.cos(k * 1.047 + rng.uniform(-0.22, 0.22)) * r,
                cy + math.sin(k * 1.047 + rng.uniform(-0.22, 0.22)) * r,
            )
            for k in range(6)
        ]
        v = rng.choice([98, 112, 128, 144])
        draw.polygon(pts, fill=(v, v, v + 16))
    im = im.filter(ImageFilter.GaussianBlur(8))
    draw = ImageDraw.Draw(im)

    # Clean well-spaced cartoon impact craters with crescent highlight & soft inner pit
    placed: list[tuple[int, int, int]] = []
    for _ in range(40):
        cr = rng.randint(46, 98)
        cx, cy = rng.randint(cr + 24, ST - cr - 24), rng.randint(cr + 24, ST - cr - 24)
        if any(math.hypot(cx - px_, cy - py_) < (cr + pr + 18) for px_, py_, pr in placed):
            continue
        placed.append((cx, cy, cr))
        # Outer raised rim
        draw.ellipse((cx - cr - 10, cy - cr - 10, cx + cr + 10, cy + cr + 10), fill=(158, 160, 182))
        # Shaded crater bowl
        draw.ellipse((cx - cr, cy - cr, cx + cr, cy + cr), fill=(76, 76, 96))
        # Inner crescent floor highlight
        draw.ellipse(
            (cx - cr + 14, cy - cr + 16, cx + cr - 8, cy + cr - 6),
            fill=(94, 94, 116),
        )
        if len(placed) >= 11:
            break
    return finish_ss(im)


def make_frost_ice_tile() -> Image.Image:
    """Sleek modern cartoon glacial crystal ice with luminous cyan-blue cel facets & crisp glints."""
    im = Image.new("RGB", (ST, ST), (138, 224, 255))
    draw = ImageDraw.Draw(im)
    # Smooth luminous glacial gradient
    for y in range(ST):
        t = y / (ST - 1)
        col = lerp_rgb((186, 242, 255), (86, 186, 252), t)
        draw.line([(0, y), (ST, y)], fill=col)

    # Clean diagonal crystal refraction bands (modern Pixar/Nintendo ice style)
    draw.polygon([(0, 140), (360, 0), (540, 0), (0, 320)], fill=(224, 250, 255))
    draw.polygon([(280, ST), (ST, 260), (ST, 460), (480, ST)], fill=(198, 244, 255))
    draw.polygon([(120, 420), (620, 160), (880, 480), (420, 760)], fill=(116, 208, 255))
    draw.polygon([(460, 180), (840, 60), (960, 340), (580, 460)], fill=(166, 232, 255))
    im = im.filter(ImageFilter.GaussianBlur(4))
    draw = ImageDraw.Draw(im)

    # Crisp diagonal ice specular shine streaks
    for x0, y0, x1, y1, w in [
        (80, 340, 380, 40, 14),
        (160, 420, 460, 120, 7),
        (540, 880, 920, 500, 14),
        (640, 940, 960, 620, 7),
    ]:
        draw.line([(x0, y0), (x1, y1)], fill=(246, 254, 255), width=w)
    return finish_ss(im)


def make_coal_lava_tile() -> Image.Image:
    """Stylized dark cartoon volcanic basalt with warm glowing magma fissures."""
    rng = random.Random(666)
    im = Image.new("RGB", (ST, ST), (34, 30, 40))
    draw = ImageDraw.Draw(im)
    for _ in range(70):
        cx, cy = rng.randint(-40, ST + 40), rng.randint(-40, ST + 40)
        r = rng.randint(46, 110)
        v = rng.choice([26, 36, 48])
        draw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=(v + 4, v, v + 8))
    im = im.filter(ImageFilter.GaussianBlur(10))

    # Draw glowing magma cracks on a separate layer for warm orange-red bloom halo
    veins = Image.new("RGB", (ST, ST), (0, 0, 0))
    vdraw = ImageDraw.Draw(veins)
    core = Image.new("RGB", (ST, ST), (0, 0, 0))
    cdraw = ImageDraw.Draw(core)
    for _ in range(18):
        x, y = rng.uniform(60, ST - 60), rng.uniform(60, ST - 60)
        ang = rng.uniform(0, math.tau)
        for _ in range(6):
            nx, ny = x + math.cos(ang) * 72, y + math.sin(ang) * 72
            vdraw.line([(x, y), (nx, ny)], fill=(238, 62, 14), width=26)
            cdraw.line([(x, y), (nx, ny)], fill=(255, 224, 78), width=9)
            x, y = nx, ny
            ang += rng.uniform(-0.7, 0.7)

    veins = veins.filter(ImageFilter.GaussianBlur(10))
    core = core.filter(ImageFilter.GaussianBlur(2))

    # Additive composite magma glow over basalt
    bpx = im.load()
    vpx = veins.load()
    cpx = core.load()
    for y in range(ST):
        for x in range(ST):
            br, bg, bb = bpx[x, y]
            vr, vg, vb = vpx[x, y]
            cr, cg, cb = cpx[x, y]
            bpx[x, y] = (
                clamp8(br + vr * 1.15 + cr),
                clamp8(bg + vg * 1.05 + cg),
                clamp8(bb + vb * 0.90 + cb),
            )
    return finish_ss(im)


def make_glow_tile(inner: tuple[int, int, int], outer: tuple[int, int, int]) -> Image.Image:
    """Silky-smooth analytic radial emissive glow (zero concentric step banding)."""
    im = Image.new("RGB", (TILE, TILE), outer)
    px = im.load()
    cx, cy = TILE * 0.5, TILE * 0.5
    inv_r = 1.0 / (TILE * 0.5)
    for y in range(TILE):
        dy = (y - cy) * inv_r
        for x in range(TILE):
            dx = (x - cx) * inv_r
            t = min(1.0, math.hypot(dx, dy))
            k = (1.0 - t) ** 1.65
            px[x, y] = lerp_rgb(outer, inner, k)
    return im


def paste_tile(atlas: Image.Image, col: int, row: int, tile_im: Image.Image) -> None:
    atlas.paste(tile_im.resize((TILE, TILE), Image.Resampling.LANCZOS), (col * TILE, row * TILE))


def build_hero_holiday_atlas() -> Image.Image:
    atlas = Image.new("RGB", (ATLAS, ATLAS), (128, 128, 128))
    paste_tile(atlas, 0, 0, make_fur_tile((104, 116, 134), (156, 170, 190), (62, 70, 86), 11))
    paste_tile(atlas, 1, 0, make_fur_tile((244, 246, 252), (255, 255, 255), (212, 222, 238), 22))
    paste_tile(atlas, 2, 0, make_velvet_knit_tile((244, 140, 158), (255, 192, 204)))
    paste_tile(atlas, 3, 0, make_iris_tile())

    paste_tile(atlas, 0, 1, make_sap_badge_tile())
    paste_tile(atlas, 1, 1, make_velvet_knit_tile((222, 26, 44), (255, 92, 106)))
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

    paste_tile(atlas, 0, 3, make_velvet_knit_tile((228, 28, 52), (255, 118, 138)))
    paste_tile(atlas, 1, 3, make_glow_tile((255, 255, 220), (255, 48, 68)))
    paste_tile(atlas, 2, 3, make_glow_tile((255, 255, 220), (48, 248, 108)))
    paste_tile(atlas, 3, 3, make_glow_tile((255, 255, 220), (255, 208, 42)))
    return atlas


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    hero_path = OUT_DIR / "hero_holiday_atlas.webp"
    krampus_path = OUT_DIR / "cosmic_krampus_atlas.webp"

    hero = build_hero_holiday_atlas()
    hero.save(hero_path, "WEBP", quality=92, method=6)

    krampus = build_cosmic_krampus_atlas()
    krampus.save(krampus_path, "WEBP", quality=92, method=6)

    print(f"Generated {hero_path.name:28s} ({hero_path.stat().st_size / 1024:6.1f} KB)")
    print(f"Generated {krampus_path.name:28s} ({krampus_path.stat().st_size / 1024:6.1f} KB)")


if __name__ == "__main__":
    main()
