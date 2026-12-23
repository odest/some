"""Generate the icons of both apps from code.

The logo is a disc split into four inflated quarter "balloons". The letters
S, O, M, E have no counters of their own: thin seams cut into each balloon
suggest them.

A phone puts the icon on a background and cuts that to its own shape. Windows shows an icon as it
is, and a pinned one is the same on a dark and a light taskbar. So there the letters lie on a
slightly larger dark disc: it outlines them on a light taskbar, and is lost in a dark one.

Writes, for the mobile app:
  mobile/app/src/main/res/values/ic_launcher_colors.xml     palette (background, letters)
  mobile/app/src/main/res/drawable/ic_launcher_background.xml
  mobile/app/src/main/res/drawable/ic_launcher_foreground.xml   also the themed-icon (monochrome) layer
  mobile/app/src/main/res/drawable/ic_notification.xml          small icon of the media notification
  mobile/app/src/main/ic_launcher-playstore.png               512 x 512 Play Store icon

Writes, for the desktop app:
  desktop/assets/icon.ico         the program's icon: taskbar, window switcher, Explorer
  desktop/assets/logo.png         the logo in the title bar, for the dark theme
  desktop/assets/logo-light.png   the same for the light theme

Usage (from the repository root):
  pip install shapely pillow
  python tools/logo/generate_logo.py
  python tools/logo/generate_logo.py --preview-mobile logo.png     # also a 1024 px preview
  python tools/logo/generate_logo.py --preview-desktop sizes.png   # also every size side by side
"""
import argparse
from pathlib import Path

from PIL import Image, ImageDraw
from shapely import affinity
from shapely.geometry import LineString, Point, box
from shapely.ops import unary_union

ROOT = Path(__file__).resolve().parents[2]
MAIN = ROOT / "mobile" / "app" / "src" / "main"
RES = MAIN / "res"
DESKTOP = ROOT / "desktop" / "assets"

# ---- palette: M3 tonal pair (container / on-container), "Lime" ----
LIME = "#C8F07A"
DARK = "#122000"

# ---- geometry, in units of the disc radius; y grows downward ----
H = 0.033          # half gap between quarters
SQUEEZE = 0.13     # corner radius of each inflated quarter
SEAM = 0.05        # seam width
ARC_RES = 48

# seams: (start, control, end) of a quadratic curve; a start outside the
# balloon makes the seam run in from the edge
SEAMS = {
    "S": [
        ((0.10, -0.66), (-0.30, -0.69), (-0.56, -0.60)),
        ((-1.10, -0.34), (-0.68, -0.31), (-0.42, -0.42)),
    ],
    "M": [
        ((-0.50, -0.10), (-0.50, 0.20), (-0.48, 0.46)),
        ((-0.58, 0.95), (-0.64, 0.70), (-0.72, 0.42)),
        ((-0.30, 1.05), (-0.29, 0.75), (-0.26, 0.44)),
    ],
    "E": [
        ((1.10, 0.36), (0.62, 0.35), (0.32, 0.36)),
        ((0.95, 0.66), (0.60, 0.65), (0.32, 0.64)),
    ],
}
O_RING = (0.40, -0.40, 0.15, 0.10)   # centre x, y, radius along the rim, across

# ---- mobile ----
# The disc's radius as a fraction of the visible icon (the 72 dp area of the
# 108 dp adaptive canvas). 0.353 matches the middle circle of the icon grid
# and keeps the disc well inside the 66 dp safe zone.
DISC_OF_VISIBLE = 0.353

# The disc's radius in the 24 dp notification icon, which has no safe zone of its own.
NOTIFICATION_DISC_RADIUS = 11

# ---- desktop ----
# What Windows asks for at 100% to 400% scaling. It scales the next larger one down for the rest.
ICO_SIZES = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256]
LOGO_SIZE = 64

RIM = 0.03         # how far the dark disc reaches past the letters, in units of the icon's side

# Small sizes, in pixels
MIN_LINE = 1.0     # the thinnest gap or seam
SEAMS_FROM_RADIUS = 10


def quarter(sx, sy, gap):
    """Quarter disc on side (sx, sy), pulled back from the axes by `gap`."""
    disc = Point(0, 0).buffer(1.0, resolution=128)
    xs = (gap, 2) if sx > 0 else (-2, -gap)
    ys = (gap, 2) if sy > 0 else (-2, -gap)
    return disc.intersection(box(xs[0], ys[0], xs[1], ys[1]))


def balloon(sx, sy, gap):
    q = quarter(sx, sy, gap)
    return q.buffer(-SQUEEZE, resolution=ARC_RES).buffer(SQUEEZE, resolution=ARC_RES)


def bezier(p0, p1, p2, n=80):
    return [((1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t * t * p2[0],
             (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t * t * p2[1])
            for t in (i / n for i in range(n + 1))]


def seam(points, width):
    return LineString(bezier(*points)).buffer(width / 2, resolution=ARC_RES, cap_style="round")


def o_ring(width):
    x, y, a, b = O_RING
    unit = Point(0, 0).buffer(1, resolution=ARC_RES)
    ring = affinity.scale(unit, a + width / 2, b + width / 2).difference(
        affinity.scale(unit, a - width / 2, b - width / 2))
    ring = affinity.rotate(ring, 45, origin=(0, 0))
    return affinity.translate(ring, x, y)


def logo(radius=None):
    """The logo's four letters on the unit disc.

    For a disc `radius` pixels large, lines thinner than a pixel only blur, so they never get
    thinner, and the smallest icon leaves the seams out.
    """
    gap = max(H, MIN_LINE / 2 / radius) if radius else H
    width = max(SEAM, MIN_LINE / radius) if radius else SEAM
    s, o, m, e = balloon(-1, -1, gap), balloon(1, -1, gap), balloon(-1, 1, gap), balloon(1, 1, gap)
    if radius is None or radius >= SEAMS_FROM_RADIUS:
        s = s.difference(unary_union([seam(points, width) for points in SEAMS["S"]]))
        o = o.difference(o_ring(width))
        m = m.difference(unary_union([seam(points, width) for points in SEAMS["M"]]))
        e = e.difference(unary_union([seam(points, width) for points in SEAMS["E"]]))
    return unary_union([s, o, m, e])


def polygons(g):
    return list(g.geoms) if hasattr(g, "geoms") else [g]


def path_data(g, scale, centre):
    parts = []
    for p in polygons(g.simplify(0.002)):
        for ring in [p.exterior, *p.interiors]:
            pts = list(ring.coords)[:-1]
            parts.append("M" + "L".join(f"{centre + x * scale:.2f},{centre + y * scale:.2f}"
                                        for x, y in pts) + "Z")
    return "".join(parts)


def write_android(g):
    generated = "<!-- Generated by tools/logo/generate_logo.py. Do not edit by hand. -->"
    (RES / "values" / "ic_launcher_colors.xml").write_text(
        f"""<?xml version="1.0" encoding="utf-8"?>
{generated}
<resources>
    <color name="ic_launcher_background">{LIME}</color>
    <color name="ic_launcher_letters">{DARK}</color>
</resources>
""", encoding="utf-8")

    (RES / "drawable" / "ic_launcher_background.xml").write_text(
        f"""<?xml version="1.0" encoding="utf-8"?>
{generated}
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <path
        android:fillColor="@color/ic_launcher_background"
        android:pathData="M0,0h108v108h-108z" />
</vector>
""", encoding="utf-8")

    # 108 dp canvas, 72 dp of it visible
    scale = 72 * DISC_OF_VISIBLE
    (RES / "drawable" / "ic_launcher_foreground.xml").write_text(
        f"""<?xml version="1.0" encoding="utf-8"?>
{generated}
<!-- Also used as the monochrome layer for themed icons: only its alpha matters there. -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <path
        android:fillColor="@color/ic_launcher_letters"
        android:fillType="evenOdd"
        android:pathData="{path_data(g, scale, 54)}" />
</vector>
""", encoding="utf-8")

    # The small icon of the media notification: the letters alone on a 24 dp canvas, filled
    # with one colour as the system wants, and tinted by it.
    (RES / "drawable" / "ic_notification.xml").write_text(
        f"""<?xml version="1.0" encoding="utf-8"?>
{generated}
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#FFFFFF"
        android:fillType="evenOdd"
        android:pathData="{path_data(g, NOTIFICATION_DISC_RADIUS, 12)}" />
</vector>
""", encoding="utf-8")


def launcher_icon(g, size, supersample=4):
    """Full-bleed square icon: background plus letters."""
    big = size * supersample
    scale, centre = big * DISC_OF_VISIBLE, big / 2
    mask = Image.new("L", (big, big), 0)
    draw = ImageDraw.Draw(mask)
    for p in polygons(g):
        draw.polygon([(centre + x * scale, centre + y * scale) for x, y in p.exterior.coords], fill=255)
        for ring in p.interiors:
            draw.polygon([(centre + x * scale, centre + y * scale) for x, y in ring.coords], fill=0)
    mask = mask.resize((size, size), Image.LANCZOS)
    img = Image.new("RGBA", (size, size), LIME)
    img.paste(Image.new("RGBA", (size, size), DARK), (0, 0), mask)
    return img


def disc(size, supersample=16):
    """The alpha of a disc `size` pixels large."""
    mask = Image.new("L", (size * supersample,) * 2, 0)
    ImageDraw.Draw(mask).ellipse((0, 0, mask.width - 1, mask.height - 1), fill=255)
    return mask.resize((size, size), Image.BOX)


def letters(size, radius, drawn_for=None, supersample=16):
    """The alpha of the logo, `radius` pixels large, in the middle of `size` pixels.

    It has the detail of a logo of the radius `drawn_for`.
    """
    middle, scale = size * supersample / 2, radius * supersample
    mask = Image.new("L", (size * supersample,) * 2, 0)
    draw = ImageDraw.Draw(mask)
    for p in polygons(logo(drawn_for or radius)):
        draw.polygon([(middle + x * scale, middle + y * scale) for x, y in p.exterior.coords], fill=255)
        for ring in p.interiors:
            draw.polygon([(middle + x * scale, middle + y * scale) for x, y in ring.coords], fill=0)
    return mask.resize((size, size), Image.BOX)


def icon(size):
    """The logo on its dark disc."""
    # In whole pixels, which keeps it sharp.
    rim = max(1, round(RIM * size))
    img = Image.new("RGB", (size, size), DARK)
    img.paste(LIME, (0, 0, size, size), letters(size, size / 2 - rim))
    img.putalpha(disc(size))
    return img


def bare(size, colour):
    """The logo alone. It shows at about half its size."""
    img = Image.new("RGB", (size, size), colour)
    img.putalpha(letters(size, size / 2, drawn_for=size / 4))
    return img


def preview(icons):
    """Every size on a light and a dark taskbar, and again enlarged."""
    width = sum(image.width + 16 for image in icons) + 16
    sheet = Image.new("RGB", (width, 2 * 288 + 144), "#F3F3F3")
    sheet.paste("#1C1C1C", (0, 288, width, sheet.height))
    for top in (16, 304):
        x = 16
        for image in icons:
            sheet.paste(image, (x, top), image)
            x += image.width + 16
    x = 16
    for image in icons[:5]:
        large = image.resize((128, 128), Image.NEAREST)
        sheet.paste(large, (x, 584), large)
        x += 144
    return sheet


def write_desktop():
    icons = [icon(size) for size in ICO_SIZES]
    icons[-1].save(DESKTOP / "icon.ico", append_images=icons[:-1],
                   sizes=[(size, size) for size in ICO_SIZES])
    for name, colour in (("logo.png", LIME), ("logo-light.png", DARK)):
        bare(LOGO_SIZE, colour).save(DESKTOP / name)
    return icons


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--preview-mobile", type=Path, help="also write a 1024 px launcher icon here")
    parser.add_argument("--preview-desktop", type=Path, help="also write a PNG of every size here")
    args = parser.parse_args()

    g = logo()
    write_android(g)
    launcher_icon(g, 512).save(MAIN / "ic_launcher-playstore.png")
    icons = write_desktop()
    if args.preview_mobile:
        launcher_icon(g, 1024).save(args.preview_mobile)
    if args.preview_desktop:
        preview(icons).save(args.preview_desktop)
    print("Icons of both apps written.")


if __name__ == "__main__":
    main()
