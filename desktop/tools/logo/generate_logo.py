"""Generate the desktop app's icon from code.

The same logo as the mobile app's, whose tools/logo/generate_logo.py it is drawn after: a disc
split into four inflated quarter "balloons", the letters S, O, M, E. A phone cuts the icon to its
own shape and wants room around the logo for that. Windows shows an icon as it is, so here it has
its rounded plate and a larger disc, and each size is drawn for itself.

Writes:
  assets/icon.ico   the program's icon: taskbar, window switcher, Explorer
  assets/logo.png   the logo in the title bar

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
BACKGROUND = "#C8F07A"
LETTERS = "#122000"

# What Windows asks for at 100% to 400% scaling. It scales the next larger one down for the rest.
ICO_SIZES = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256]
LOGO_SIZE = 64

# ---- the plate, in units of the icon's side ----
PLATE_CORNER = 0.22
DISC = 0.40        # the disc's radius

# ---- geometry, in units of the disc radius; y grows downward ----
H = 0.033          # half gap between quarters
SQUEEZE = 0.13     # corner radius of each inflated quarter
SEAM = 0.05        # seam width
ARC_RES = 48

# ---- small sizes, in pixels ----
MIN_SEAM = 1.0
MIN_GAP = 2.0      # the gaps cross in the middle, between two pixels, so they are sharp at two
SEAMS_FROM_RADIUS = 12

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

    Lines thinner than a pixel only blur, so the gaps widen as the icon shrinks, and the smallest
    icons leave the seams out.
    """
    gap = max(H, MIN_GAP / 2 / radius)
    width = max(SEAM, MIN_SEAM / radius)
    s, o, m, e = balloon(-1, -1, gap), balloon(1, -1, gap), balloon(-1, 1, gap), balloon(1, 1, gap)
    if radius >= SEAMS_FROM_RADIUS:
        s = s.difference(unary_union([seam(points, width) for points in SEAMS["S"]]))
        o = o.difference(o_ring(width))
        m = m.difference(unary_union([seam(points, width) for points in SEAMS["M"]]))
        e = e.difference(unary_union([seam(points, width) for points in SEAMS["E"]]))
    return unary_union([s, o, m, e])


def polygons(g):
    return list(g.geoms) if hasattr(g, "geoms") else [g]


def render(size, drawn_for=None, supersample=8):
    """The icon `size` pixels large, with the detail of one `drawn_for` pixels large."""
    letters = logo((drawn_for or size) * DISC)
    big = size * supersample
    scale, centre = big * DISC, big / 2
    plate = Image.new("L", (big, big), 0)
    ImageDraw.Draw(plate).rounded_rectangle((0, 0, big - 1, big - 1), big * PLATE_CORNER, fill=255)
    mask = Image.new("L", (big, big), 0)
    draw = ImageDraw.Draw(mask)
    for p in polygons(letters):
        draw.polygon([(centre + x * scale, centre + y * scale) for x, y in p.exterior.coords], fill=255)
        for ring in p.interiors:
            draw.polygon([(centre + x * scale, centre + y * scale) for x, y in ring.coords], fill=0)
    img = Image.new("RGB", (size, size), BACKGROUND)
    img.paste(LETTERS, (0, 0, size, size), mask.resize((size, size), Image.BOX))
    img.putalpha(plate.resize((size, size), Image.BOX))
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

    icons = [render(size) for size in ICO_SIZES]
    icons[-1].save(ASSETS / "icon.ico", append_images=icons[:-1],
                   sizes=[(size, size) for size in ICO_SIZES])
    # It shows at about half its size.
    render(LOGO_SIZE, drawn_for=LOGO_SIZE // 2).save(ASSETS / "logo.png")
    if args.preview:
        preview(icons).save(args.preview)
    print("Icon and logo written.")


if __name__ == "__main__":
    main()
