"""Generate the desktop app's icon from code.

The same logo as the mobile app's, whose tools/logo/generate_logo.py it is drawn after: a disc
split into four inflated quarter "balloons", the letters S, O, M, E. A phone puts the icon on a
background and cuts that to its own shape. Windows shows an icon as it is, and a pinned one is the
same on a dark and a light taskbar. So here the letters lie on a slightly larger dark disc: it
outlines them on a light taskbar, and is lost in a dark one.

Writes:
  assets/icon.ico         the program's icon: taskbar, window switcher, Explorer
  assets/logo.png         the logo in the title bar, for the dark theme
  assets/logo-light.png   the same for the light theme

Usage (from the repository root):
  pip install shapely pillow
  python tools/logo/generate_logo.py
  python tools/logo/generate_logo.py --preview sizes.png   # also every size side by side
"""
import argparse
from pathlib import Path

from PIL import Image, ImageDraw
from shapely import affinity
from shapely.geometry import LineString, Point, box
from shapely.ops import unary_union

ASSETS = Path(__file__).resolve().parents[2] / "assets"

# ---- palette: M3 tonal pair (container / on-container), "Lime" ----
COLOUR = "#C8F07A"
DARK = "#122000"

# What Windows asks for at 100% to 400% scaling. It scales the next larger one down for the rest.
ICO_SIZES = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256]
LOGO_SIZE = 64

# ---- geometry, in units of the disc radius; y grows downward ----
H = 0.033          # half gap between quarters
SQUEEZE = 0.13     # corner radius of each inflated quarter
SEAM = 0.05        # seam width
ARC_RES = 48

RIM = 0.03         # how far the dark disc reaches past the letters, in units of the icon's side

# ---- small sizes, in pixels ----
MIN_LINE = 1.0     # the thinnest gap or seam
SEAMS_FROM_RADIUS = 10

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


def logo(radius):
    """The logo's four letters on the unit disc, for a disc `radius` pixels large.

    Lines thinner than a pixel only blur, so they never get thinner, and the smallest icon
    leaves the seams out.
    """
    gap = max(H, MIN_LINE / 2 / radius)
    width = max(SEAM, MIN_LINE / radius)
    s, o, m, e = balloon(-1, -1, gap), balloon(1, -1, gap), balloon(-1, 1, gap), balloon(1, 1, gap)
    if radius >= SEAMS_FROM_RADIUS:
        s = s.difference(unary_union([seam(points, width) for points in SEAMS["S"]]))
        o = o.difference(o_ring(width))
        m = m.difference(unary_union([seam(points, width) for points in SEAMS["M"]]))
        e = e.difference(unary_union([seam(points, width) for points in SEAMS["E"]]))
    return unary_union([s, o, m, e])


def polygons(g):
    return list(g.geoms) if hasattr(g, "geoms") else [g]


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
    img.paste(COLOUR, (0, 0, size, size), letters(size, size / 2 - rim))
    img.putalpha(disc(size))
    return img


def bare(size, colour):
    """The logo alone. It shows at about half its size."""
    img = Image.new("RGB", (size, size), colour)
    img.putalpha(letters(size, size / 2, drawn_for=size / 4))
    return img


def preview(icons):
    """Every size on a light and a dark taskbar, and again enlarged."""
    width = sum(icon.width + 16 for icon in icons) + 16
    sheet = Image.new("RGB", (width, 2 * 288 + 144), "#F3F3F3")
    sheet.paste("#1C1C1C", (0, 288, width, sheet.height))
    for top in (16, 304):
        x = 16
        for icon in icons:
            sheet.paste(icon, (x, top), icon)
            x += icon.width + 16
    x = 16
    for icon in icons[:5]:
        large = icon.resize((128, 128), Image.NEAREST)
        sheet.paste(large, (x, 584), large)
        x += 144
    return sheet


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--preview", type=Path, help="also write a PNG of every size here")
    args = parser.parse_args()

    icons = [icon(size) for size in ICO_SIZES]
    icons[-1].save(ASSETS / "icon.ico", append_images=icons[:-1],
                   sizes=[(size, size) for size in ICO_SIZES])
    for name, colour in (("logo.png", COLOUR), ("logo-light.png", DARK)):
        bare(LOGO_SIZE, colour).save(ASSETS / name)
    if args.preview:
        preview(icons).save(args.preview)
    print("Icon and logo written.")


if __name__ == "__main__":
    main()
