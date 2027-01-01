"""Draws the Glint icon (a four-point spark) into app/icons, and the Store package's logos into
packaging/msix/Assets. Needs Pillow."""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "app" / "icons"
STORE = ROOT / "packaging" / "msix" / "Assets"
SCALE = 4


def draw(size: int) -> Image.Image:
    s = size * SCALE
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, s - 1, s - 1], radius=s * 0.22, fill=(29, 31, 44, 255))
    c = s / 2
    outer, inner = s * 0.38, s * 0.07
    points = [
        (c, c - outer), (c + inner, c - inner),
        (c + outer, c), (c + inner, c + inner),
        (c, c + outer), (c - inner, c + inner),
        (c - outer, c), (c - inner, c - inner),
    ]
    d.polygon(points, fill=(255, 205, 96, 255))
    return img.resize((size, size), Image.LANCZOS)


OUT.mkdir(parents=True, exist_ok=True)
for size, name in [(32, "32x32.png"), (128, "128x128.png"), (256, "128x128@2x.png"), (512, "icon.png")]:
    draw(size).save(OUT / name)
draw(256).save(OUT / "icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])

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
