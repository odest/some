"""Shared parts of the README badges: font, text, palette and shapes.

The information badges are two connected pills, as in a Material 3 Expressive
button group: an icon and a label on the left, a value on the right. The
download badge is one larger pill with the GitHub mark in an M3 cookie shape.
Colours are the logo's Lime pair, so the badges read on both GitHub's light and
dark backgrounds. Text is Google Sans Flex, outlined into paths, because GitHub
doesn't load fonts in README images. Icons are Material Symbols (Rounded, filled).

generate_static.py writes the badges that don't change; generate_release.py
writes the release badge, and the Release workflow runs it on release-please's
pull request.

Requires: pip install fonttools uharfbuzz
"""
import functools
import io
import math
import tempfile
import urllib.request
from pathlib import Path

import uharfbuzz as hb
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "badges"

FONT_URL = (
    "https://raw.githubusercontent.com/google/fonts/main/ofl/googlesansflex/"
    "GoogleSansFlex%5BROND%2Copsz%2Cslnt%2Cwdth%2Cwght%5D.ttf"
)
FONT_CACHE = Path(tempfile.gettempdir()) / "GoogleSansFlex.ttf"

# ---- palette: the logo's M3 tonal pair, "Lime" ----
LABEL_CONTAINER = "#C8F07A"
LABEL_CONTENT = "#122000"
VALUE_CONTAINER = "#2A3D00"
VALUE_CONTENT = "#E2F7C0"

# ---- geometry, in px ----
HEIGHT = 32
OUTER_RADIUS = HEIGHT / 2
INNER_RADIUS = 6           # the corners where the two pills meet
SEGMENT_GAP = 3
PADDING = 12               # pill edge to its content
ICON_SIZE = 18
ICON_GAP = 6               # icon to label
TEXT_SIZE = 14
LABEL_WEIGHT = 600
VALUE_WEIGHT = 700

# ---- download badge ----
GET_HEIGHT = 60
GET_PADDING_START = 10     # pill edge to cookie
GET_COOKIE = 40            # cookie diameter
GET_COOKIE_LOBES = 9
GET_COOKIE_DEPTH = 0.07    # how far the scallops dip, as a share of the radius
GET_MARK = 22              # GitHub mark inside the cookie
GET_GAP = 12               # cookie to text
GET_PADDING_END = 24
GET_SMALL_SIZE = 12        # "Get it on"
GET_SMALL_WEIGHT = 500
GET_SMALL_BASELINE = 26
GET_SMALL_CONTENT = "#354B10"
GET_BIG_SIZE = 22          # "GitHub"
GET_BIG_WEIGHT = 700
GET_BIG_BASELINE = 46

# GitHub mark, 16 px (Octicons, MIT)
GITHUB_MARK = (
    "M8 0c4.42 0 8 3.58 8 8a8.013 8.013 0 0 1-5.45 7.59c-.4.08-.55-.17-.55-.38 0-.27.01-1.13.01-2.2 "
    "0-.75-.25-1.23-.54-1.48 1.78-.2 3.65-.88 3.65-3.95 0-.88-.31-1.59-.82-2.15.08-.2.36-1.02-.08-2.12 "
    "0 0-.67-.22-2.2.82-.64-.18-1.32-.27-2-.27-.68 0-1.36.09-2 .27-1.53-1.03-2.2-.82-2.2-.82-.44 1.1-.16 "
    "1.92-.08 2.12-.51.56-.82 1.28-.82 2.15 0 3.06 1.86 3.75 3.64 3.95-.23.2-.44.55-.51 1.07-.46.21-1.61"
    ".55-2.33-.66-.15-.24-.6-.83-1.23-.82-.67.01-.27.38.01.53.34.19.73.9.82 1.13.16.45.68 1.31 2.69.94 "
    "0 .67.01 1.3.01 1.49 0 .21-.15.45-.55.38A7.995 7.995 0 0 1 0 8c0-4.42 3.58-8 8-8Z"
)

# Material Symbols Rounded, filled, 24 px, viewBox 0 -960 960 960 (Apache 2.0)
ICONS = {
    "android": "M40-240q9-107 65.5-197T256-580l-74-128q-6-9-3-19t13-15q8-5 18-2t16 12l74 128q86-36 180-36t180 36l74-128q6-9 16-12t18 2q10 5 13 15t-3 19l-74 128q94 53 150.5 143T920-240H40Zm240-110q21 0 35.5-14.5T330-400q0-21-14.5-35.5T280-450q-21 0-35.5 14.5T230-400q0 21 14.5 35.5T280-350Zm400 0q21 0 35.5-14.5T730-400q0-21-14.5-35.5T680-450q-21 0-35.5 14.5T630-400q0 21 14.5 35.5T680-350Z",
    "rocket_launch": "M245-474q26-66 62.5-127T390-716l-52-11q-20-4-39 2t-33 20L140-579q-15 15-11.5 36t23.5 29l93 40Zm588-390q-106-5-201.5 41T461-702q-48 48-84.5 104T313-480q-5 13-5 26.5t10 23.5l125 125q10 10 23.5 10t26.5-5q62-27 118-63.5T715-448q75-75 121-170.5T877-820q0-8-4-16t-10-14q-6-6-14-10t-16-4ZM579-566q-23-23-23-56.5t23-56.5q23-23 56.5-23t56.5 23q23 23 23 56.5T692-566q-23 23-56.5 23T579-566Zm-92 334 40 93q8 20 29 24t36-11l126-126q14-14 20-33.5t2-39.5l-10-52q-55 46-115.5 82.5T487-232Zm-325-86q35-35 85-35.5t85 34.5q35 35 35 85t-35 85q-48 48-113.5 57T87-74q9-66 18.5-131.5T162-318Z",
    "balance": "M120-120q-17 0-28.5-11.5T80-160q0-17 11.5-28.5T120-200h320v-447q-26-9-45-28t-28-45H240l110 258q5 11 6 22.5t-1 23.5q-9 46-49.5 71T220-320q-45 0-85.5-25T85-416q-2-12-1-23.5t6-22.5l110-258h-40q-17 0-28.5-11.5T120-760q0-17 11.5-28.5T160-800h207q12-35 43-57.5t70-22.5q39 0 70 22.5t43 57.5h207q17 0 28.5 11.5T840-760q0 17-11.5 28.5T800-720h-40l110 258q5 11 6 22.5t-1 23.5q-9 46-49.5 71T740-320q-45 0-85.5-25T605-416q-2-12-1-23.5t6-22.5l110-258H593q-9 26-28 45t-45 28v447h320q17 0 28.5 11.5T880-160q0 17-11.5 28.5T840-120H120Zm545-320h150l-75-174-75 174Zm-520 0h150l-75-174-75 174Zm335-280q17 0 28.5-11.5T520-760q0-17-11.5-28.5T480-800q-17 0-28.5 11.5T440-760q0 17 11.5 28.5T480-720Z",
    "verified_user": "m438-452-56-56q-12-12-28-12t-28 12q-12 12-12 28.5t12 28.5l84 85q12 12 28 12t28-12l170-170q12-12 12-28.5T636-593q-12-12-28.5-12T579-593L438-452Zm42 368q-7 0-13-1t-12-3q-135-45-215-166.5T160-516v-189q0-25 14.5-45t37.5-29l240-90q14-5 28-5t28 5l240 90q23 9 37.5 29t14.5 45v189q0 140-80 261.5T505-88q-6 2-12 3t-13 1Z",
}

class Text:
    """One weight of Google Sans Flex, shaped with HarfBuzz and outlined with fontTools."""

    def __init__(self, source, weight, size=TEXT_SIZE):
        font = instancer.instantiateVariableFont(
            TTFont(source), {"wght": weight, "opsz": size, "wdth": 100, "ROND": 100, "slnt": 0})
        data = io.BytesIO()
        font.save(data)
        self.font = TTFont(io.BytesIO(data.getvalue()))
        self.hb_font = hb.Font(hb.Face(data.getvalue()))
        self.glyphs = self.font.getGlyphSet()
        self.order = self.font.getGlyphOrder()
        self.scale = size / self.font["head"].unitsPerEm
        self.cap_height = self.font["OS/2"].sCapHeight * self.scale

    def _shape(self, text):
        buf = hb.Buffer()
        buf.add_str(text)
        buf.guess_segment_properties()
        hb.shape(self.hb_font, buf)
        return buf.glyph_infos, buf.glyph_positions

    def width(self, text):
        return sum(p.x_advance for p in self._shape(text)[1]) * self.scale

    def path(self, text, x, baseline):
        infos, positions = self._shape(text)
        commands, cursor = [], 0
        for info, pos in zip(infos, positions):
            pen = SVGPathPen(self.glyphs)
            dx = x + (cursor + pos.x_offset) * self.scale
            dy = baseline - pos.y_offset * self.scale
            self.glyphs[self.order[info.codepoint]].draw(
                TransformPen(pen, (self.scale, 0, 0, -self.scale, dx, dy)))
            commands.append(pen.getCommands())
            cursor += pos.x_advance
        return " ".join(c for c in commands if c)


def pill(x, width, start_radius, end_radius):
    """A rectangle with its own corner radius on each side."""
    r1, r2, h, x2 = start_radius, end_radius, HEIGHT, x + width
    return (f"M{x + r1:g} 0H{x2 - r2:g}A{r2:g} {r2:g} 0 0 1 {x2:g} {r2:g}V{h - r2:g}"
            f"A{r2:g} {r2:g} 0 0 1 {x2 - r2:g} {h:g}H{x + r1:g}A{r1:g} {r1:g} 0 0 1 {x:g} {h - r1:g}"
            f"V{r1:g}A{r1:g} {r1:g} 0 0 1 {x + r1:g} 0Z")


def _font():
    if not FONT_CACHE.exists():
        urllib.request.urlretrieve(FONT_URL, FONT_CACHE)
    return FONT_CACHE


@functools.cache
def text(weight, size=TEXT_SIZE):
    return Text(_font(), weight, size)


def write(name, svg):
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"{name}.svg").write_text(svg, encoding="utf-8", newline="\n")
    print(f"assets/badges/{name}.svg")


def info_badge(icon, label, value):
    label_text, value_text = text(LABEL_WEIGHT), text(VALUE_WEIGHT)
    label_width = PADDING + ICON_SIZE + ICON_GAP + label_text.width(label) + PADDING
    value_x = round(label_width) + SEGMENT_GAP
    value_width = round(PADDING + value_text.width(value) + PADDING)
    width = value_x + value_width
    baseline = (HEIGHT + label_text.cap_height) / 2
    icon_scale = ICON_SIZE / 960
    icon_y = (HEIGHT - ICON_SIZE) / 2
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{HEIGHT}" viewBox="0 0 {width} {HEIGHT}" role="img" aria-label="{label}: {value}">
<title>{label}: {value}</title>
<path d="{pill(0, round(label_width), OUTER_RADIUS, INNER_RADIUS)}" fill="{LABEL_CONTAINER}"/>
<path transform="translate({PADDING} {icon_y + ICON_SIZE:g}) scale({icon_scale:g})" d="{ICONS[icon]}" fill="{LABEL_CONTENT}"/>
<path d="{label_text.path(label, PADDING + ICON_SIZE + ICON_GAP, baseline)}" fill="{LABEL_CONTENT}"/>
<path d="{pill(value_x, value_width, INNER_RADIUS, OUTER_RADIUS)}" fill="{VALUE_CONTAINER}"/>
<path d="{value_text.path(value, value_x + PADDING, baseline)}" fill="{VALUE_CONTENT}"/>
</svg>
'''


def cookie(cx, cy, radius, steps=360):
    """A scalloped M3 cookie: the radius waves gently around the circle."""
    points = []
    for i in range(steps):
        t = 2 * math.pi * i / steps
        r = radius * (1 - GET_COOKIE_DEPTH + GET_COOKIE_DEPTH * math.cos(GET_COOKIE_LOBES * t))
        points.append(f"{cx + r * math.sin(t):.2f} {cy - r * math.cos(t):.2f}")
    return "M" + "L".join(points) + "Z"


def get_badge():
    small_text, big_text = text(GET_SMALL_WEIGHT, GET_SMALL_SIZE), text(GET_BIG_WEIGHT, GET_BIG_SIZE)
    text_x = GET_PADDING_START + GET_COOKIE + GET_GAP
    small, big = "Get it on", "GitHub"
    width = round(text_x + max(small_text.width(small), big_text.width(big)) + GET_PADDING_END)
    cx, cy = GET_PADDING_START + GET_COOKIE / 2, GET_HEIGHT / 2
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{GET_HEIGHT}" viewBox="0 0 {width} {GET_HEIGHT}" role="img" aria-label="Get it on GitHub">
<title>Get it on GitHub</title>
<rect width="{width}" height="{GET_HEIGHT}" rx="{GET_HEIGHT / 2:g}" fill="{LABEL_CONTAINER}"/>
<path d="{cookie(cx, cy, GET_COOKIE / 2)}" fill="{LABEL_CONTENT}"/>
<path transform="translate({cx - GET_MARK / 2:g} {cy - GET_MARK / 2:g}) scale({GET_MARK / 16:g})" d="{GITHUB_MARK}" fill="{LABEL_CONTAINER}"/>
<path d="{small_text.path(small, text_x, GET_SMALL_BASELINE)}" fill="{GET_SMALL_CONTENT}"/>
<path d="{big_text.path(big, text_x, GET_BIG_BASELINE)}" fill="{LABEL_CONTENT}"/>
</svg>
'''
