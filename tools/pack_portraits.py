"""Pack Developer Advocate Co-Pilot portraits, Kasimir UI emblem, and OpenGraph social card.

Outputs compact WebP/PNG/JPEG assets into site/static/assets/.
Configure source art directories via environment variables when regenerating locally:
  STAR_PAWS_PICTURES_DIR  (defaults to ~/OneDrive - SAP SE/Pictures)
  STAR_PAWS_DOCS_DIR      (defaults to ~/OneDrive - SAP SE/Documents)
  STAR_PAWS_DOWNLOADS_DIR (defaults to ~/Downloads)
"""

from __future__ import annotations

import os
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT_COPILOTS = ROOT / "site" / "static" / "assets" / "copilots"
OUT_UI = ROOT / "site" / "static" / "assets" / "ui"
OUT_STATIC_ASSETS = ROOT / "site" / "static" / "assets"

HOME = Path.home()
PICTURES_DIR = Path(os.environ.get("STAR_PAWS_PICTURES_DIR", str(HOME / "OneDrive - SAP SE" / "Pictures")))
SUPERHEROES_DIR = PICTURES_DIR / "ProfilePic" / "Team" / "SuperHeroes"
COMIC_HEROES_DIR = PICTURES_DIR / "Team Stuff" / "Comic Heroes"
DOWNLOADS_DIR = Path(os.environ.get("STAR_PAWS_DOWNLOADS_DIR", str(HOME / "Downloads")))
DOCS_DIR = Path(os.environ.get("STAR_PAWS_DOCS_DIR", str(HOME / "OneDrive - SAP SE" / "Documents")))

# 21 Developer Advocate Co-Pilots + 2 Thomas Grassl retro Easter-egg skins
PORTRAIT_SOURCES: list[tuple[str, Path]] = [
    ("ajay", SUPERHEROES_DIR / "Ajay_Hero_Transparent.png"),
    ("antonio", SUPERHEROES_DIR / "Antonio_Hero_Transparent.png"),
    ("daniel", SUPERHEROES_DIR / "Daniel_Hero1_Transparent.png"),
    ("dj", SUPERHEROES_DIR / "DJ_Hero_Transparent.png"),
    ("eberechukwu", SUPERHEROES_DIR / "Eberechukwu_Nwaobiora_Transparent.png"),
    ("ian", SUPERHEROES_DIR / "Ian_Hero_Transparent.png"),
    ("josh", SUPERHEROES_DIR / "Josh_Hero2_Transparent.png"),
    ("kevin", SUPERHEROES_DIR / "Kevin_Hero1_Transparent.png"),
    ("mamikee", SUPERHEROES_DIR / "Mamikee_Hero1_Transparent.png"),
    ("michelle", SUPERHEROES_DIR / "Michelle_Hero2_Transparent.png"),
    ("nico", SUPERHEROES_DIR / "Nico_Hero1_Transparent.png"),
    ("nora", SUPERHEROES_DIR / "Nora_Hero1_Transparent.png"),
    ("rekha", SUPERHEROES_DIR / "Rekha_Hero_Transparent.png"),
    ("rich", SUPERHEROES_DIR / "Rich_Hero1_Transparent.png"),
    ("riley", COMIC_HEROES_DIR / "Riley1b.png"),
    ("sheena", SUPERHEROES_DIR / "Sheena_Hero_Transparent.png"),
    ("shilpa", SUPERHEROES_DIR / "Shilpa_Hero_Transparent.png"),
    ("shrini", SUPERHEROES_DIR / "Shrini_Hero_Transparent.png"),
    ("thomas_grassl", SUPERHEROES_DIR / "Thomas_Grassl_New_Transparent.png"),
    ("thomas_jung", SUPERHEROES_DIR / "Thomas_Jung_Hero2_Transparent.png"),
    ("vitaliy", SUPERHEROES_DIR / "WItalij_Hero1_Transparent.png"),
    # Retro unlock/toggle variants for Thomas Grassl
    ("thomas_grassl_nes", SUPERHEROES_DIR / "Thomas_Grassl_New_NES.png"),
    ("thomas_grassl_atari", SUPERHEROES_DIR / "Thomas_Grassl_New_Atari_2600.png"),
]


def crop_bust_square(im: Image.Image, size: int = 256) -> Image.Image:
    """Trim empty alpha border and frame an upper-body/head-and-shoulders square portrait."""
    rgba = im.convert("RGBA")
    alpha = rgba.getchannel("A")
    bbox = alpha.getbbox()
    if bbox:
        rgba = rgba.crop(bbox)

    w, h = rgba.size
    # If portrait is tall full-body, focus on top ~72% so face & superhero crest read clearly in HUD
    if h > int(w * 1.28):
        crop_h = int(w * 1.12)
        rgba = rgba.crop((0, 0, w, min(h, crop_h)))
        w, h = rgba.size

    side = max(w, h)
    pad = int(side * 0.04)
    canvas_side = side + pad * 2
    canvas = Image.new("RGBA", (canvas_side, canvas_side), (0, 0, 0, 0))
    ox = (canvas_side - w) // 2
    # Anchor slightly toward top if shorter vertically, otherwise center
    oy = pad if h >= w else (canvas_side - h) // 2
    canvas.alpha_composite(rgba, (ox, oy))
    return canvas.resize((size, size), Image.Resampling.LANCZOS)


def make_kasimir_emblem(src: Path, out_webp: Path, out_favicon: Path) -> None:
    im = Image.open(src).convert("RGBA")
    # Kasimir_Smiles.png has a solid black background outside his sticker outline;
    # flood-clear near-black corner background if opaque so emblem sits cleanly on HUD.
    amin, _ = im.getchannel("A").getextrema()
    if amin == 255:
        px = im.load()
        w, h = im.size
        visited = bytearray(w * h)
        stack = [0, w - 1, (h - 1) * w, (h - 1) * w + (w - 1)]
        for idx in stack:
            visited[idx] = 1
        while stack:
            idx = stack.pop()
            x, y = idx % w, idx // w
            r, g, b, _ = px[x, y]
            if r < 22 and g < 22 and b < 26:
                px[x, y] = (0, 0, 0, 0)
                for nx, ny in ((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)):
                    if 0 <= nx < w and 0 <= ny < h:
                        nidx = ny * w + nx
                        if not visited[nidx]:
                            visited[nidx] = 1
                            stack.append(nidx)

    emblem = crop_bust_square(im, 256)
    emblem.save(out_webp, "WEBP", quality=86, method=6)
    fav = emblem.resize((64, 64), Image.Resampling.LANCZOS)
    fav.save(out_favicon, "PNG", optimize=True)


def make_og_card(src: Path, out_jpg: Path) -> None:
    im = Image.open(src).convert("RGB")
    target_w, target_h = 1200, 630
    src_ratio = im.width / im.height
    dst_ratio = target_w / target_h
    if src_ratio > dst_ratio:
        new_h = target_h
        new_w = round(new_h * src_ratio)
    else:
        new_w = target_w
        new_h = round(new_w / src_ratio)
    resized = im.resize((new_w, new_h), Image.Resampling.LANCZOS)
    left = (new_w - target_w) // 2
    top = max(0, (new_h - target_h) // 3)
    card = resized.crop((left, top, left + target_w, top + target_h))

    # Subtle bottom gradient banner with game title
    overlay = Image.new("RGBA", (target_w, target_h), (0, 0, 0, 0))
    draw = ImageDraw.Draw(overlay)
    for y in range(target_h - 150, target_h):
        t = (y - (target_h - 150)) / 150.0
        alpha = int(205 * (t ** 1.3))
        draw.line([(0, y), (target_w, y)], fill=(6, 12, 28, alpha))

    composited = Image.alpha_composite(card.convert("RGBA"), overlay).convert("RGB")
    draw2 = ImageDraw.Draw(composited)
    try:
        font_big = ImageFont.truetype("arialbd.ttf", 44)
        font_sub = ImageFont.truetype("arial.ttf", 24)
    except OSError:
        font_big = ImageFont.load_default()
        font_sub = ImageFont.load_default()

    draw2.text((42, target_h - 102), "STAR PAWS: KASIMIR'S HOLIDAY RUN", fill=(255, 224, 110), font=font_big)
    draw2.text(
        (44, target_h - 48),
        "3D WebAssembly Arcade Space Shooter  •  Kasimir the Cat & SAP Developer Advocates",
        fill=(210, 236, 255),
        font=font_sub,
    )
    composited.save(out_jpg, "JPEG", quality=84, optimize=True)


def main() -> None:
    OUT_COPILOTS.mkdir(parents=True, exist_ok=True)
    OUT_UI.mkdir(parents=True, exist_ok=True)

    total_bytes = 0
    for slug, src in PORTRAIT_SOURCES:
        if not src.exists():
            raise FileNotFoundError(f"Missing portrait source: {src}")

        out_path = OUT_COPILOTS / f"{slug}.webp"
        with Image.open(src) as im:
            bust = crop_bust_square(im, 256)
            bust.save(out_path, "WEBP", quality=84, method=6)
        sz = out_path.stat().st_size
        total_bytes += sz
        print(f"Packed {out_path.name:28s} ({sz / 1024:5.1f} KB)")

    kasimir_src = DOWNLOADS_DIR / "Kasimir_Smiles.png"
    make_kasimir_emblem(
        kasimir_src,
        OUT_UI / "kasimir_emblem.webp",
        OUT_STATIC_ASSETS / "favicon.png",
    )

    holiday_src = DOCS_DIR / "Kasimir_Happy_Holidays.png"
    if not holiday_src.exists():
        holiday_src = DOWNLOADS_DIR / "Kasimir_Happy_Holidays.png"
    make_og_card(holiday_src, OUT_STATIC_ASSETS / "og-preview.jpg")

    emblem_kb = (OUT_UI / "kasimir_emblem.webp").stat().st_size / 1024
    og_kb = (OUT_STATIC_ASSETS / "og-preview.jpg").stat().st_size / 1024
    print(f"Packed kasimir_emblem.webp       ({emblem_kb:5.1f} KB)")
    print(f"Packed og-preview.jpg            ({og_kb:5.1f} KB)")
    print(f"Total Co-Pilot WebP pack:        {total_bytes / 1024:6.1f} KB across {len(PORTRAIT_SOURCES)} sprites")


if __name__ == "__main__":
    main()
