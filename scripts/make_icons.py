"""Draws the Glint icon (a four-point spark) and the installer artwork into app/icons, and the
Store package's logos into packaging/msix/Assets. Needs Pillow."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "app" / "icons"
STORE = ROOT / "packaging" / "msix" / "Assets"
SCALE = 4
NIGHT = (29, 31, 44)
GOLD = (255, 205, 96)


def spark(d: ImageDraw.ImageDraw, cx: float, cy: float, outer: float, fill) -> None:
    inner = outer * 0.07 / 0.38
    d.polygon([
        (cx, cy - outer), (cx + inner, cy - inner),
        (cx + outer, cy), (cx + inner, cy + inner),
        (cx, cy + outer), (cx - inner, cy + inner),
        (cx - outer, cy), (cx - inner, cy - inner),
    ], fill=fill)


def draw(size: int) -> Image.Image:
    s = size * SCALE
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, s - 1, s - 1], radius=s * 0.22, fill=NIGHT + (255,))
    spark(d, s / 2, s / 2, s * 0.38, GOLD + (255,))
    return img.resize((size, size), Image.LANCZOS)


def installer_sidebar(w: int, h: int) -> Image.Image:
    """The tall picture on the welcome and finish pages."""
    sw, sh = w * SCALE, h * SCALE
    cx, cy = sw / 2, sh * 0.4
    glow = Image.new("L", (sw, sh), 0)
    r = sw * 0.3
    ImageDraw.Draw(glow).ellipse([cx - r, cy - r, cx + r, cy + r], fill=70)
    glow = glow.filter(ImageFilter.GaussianBlur(sw * 0.16))
    img = Image.composite(Image.new("RGB", (sw, sh), GOLD), Image.new("RGB", (sw, sh), NIGHT), glow)
    d = ImageDraw.Draw(img)
    spark(d, cx, cy, sw * 0.34, GOLD)
    spark(d, sw * 0.76, sh * 0.64, sw * 0.09, GOLD)
    spark(d, sw * 0.27, sh * 0.72, sw * 0.05, GOLD)
    return img.resize((w, h), Image.LANCZOS)


def installer_header(w: int, h: int) -> Image.Image:
    """The strip at the top right of the other pages, white like the area around it."""
    img = Image.new("RGB", (w, h), "white")
    size = round(h * 0.72)
    pad = (h - size) // 2
    icon = draw(size)
    img.paste(icon, (w - size - pad, pad), icon)
    return img


OUT.mkdir(parents=True, exist_ok=True)
for size, name in [(32, "32x32.png"), (128, "128x128.png"), (256, "128x128@2x.png"), (512, "icon.png")]:
    draw(size).save(OUT / name)
draw(256).save(OUT / "icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
# NSIS only takes BMP. Its slots are 164x314 and 150x57; twice that stays sharp on scaled displays.
installer_sidebar(328, 628).save(OUT / "installer-sidebar.bmp")
installer_header(300, 114).save(OUT / "installer-header.bmp")

# Windows picks the file that fits the display scale or icon size from these name suffixes.
STORE.mkdir(parents=True, exist_ok=True)
for scale in (100, 200, 400):
    draw(50 * scale // 100).save(STORE / f"StoreLogo.scale-{scale}.png")
    draw(44 * scale // 100).save(STORE / f"Square44x44Logo.scale-{scale}.png")
    # The tile has a margin around the icon.
    tile = Image.new("RGBA", (150 * scale // 100,) * 2, (0, 0, 0, 0))
    icon = draw(96 * scale // 100)
    tile.paste(icon, ((tile.width - icon.width) // 2,) * 2)
    tile.save(STORE / f"Square150x150Logo.scale-{scale}.png")
# "Unplated" stops Windows drawing its own square behind the icon in the taskbar and Start.
for size in (16, 24, 32, 48, 256):
    for form in ("unplated", "lightunplated"):
        draw(size).save(STORE / f"Square44x44Logo.targetsize-{size}_altform-{form}.png")
