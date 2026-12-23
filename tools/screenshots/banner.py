"""Draw the README's banner: the desktop app on a screen, with the phone app in front of it.

The devices are drawn around the screenshots, so nothing of those is cut off. The background is
transparent and the metal is neither light nor dark, for both of GitHub's themes.

Writes:
  assets/screenshots/banner.webp

Usage (from the repository root):
  pip install pillow
  python tools/screenshots/banner.py
  python tools/screenshots/banner.py --desktop home-music --mobile home-video   # other screens
"""
import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

SCREENSHOTS = Path(__file__).resolve().parents[2] / "assets" / "screenshots"

SMOOTH = 4                         # shapes are drawn this much larger, then scaled down
MARGIN = 48                        # around the devices, for their shadows

# ---- devices, in px of the banner ----
SCREEN_WIDTH = 1600
SCREEN_RADIUS = 16
SCREEN_BEZEL = 14
PHONE_WIDTH = 430
PHONE_RADIUS = 54
PHONE_BEZEL = 13
EDGE = 4                           # metal around the bezel
PHONE_OUT = 190                    # how far the phone stands out to the right of the screen
PHONE_DOWN = 60                    # and below it
CAMERA = 24

# The phone's screenshots come without its system bars. Their room is given back, as shares of
# the width: 1080 x 2424 is the whole screen.
STATUS_BAR = 142 / 1080
NAVIGATION_BAR = 63 / 1080

BEZEL = "#0A0B0A"
METAL = ("#8D938A", "#4A4F48")     # from the top to the bottom
BUTTON = "#5E645B"


def rounded(size, radius):
    """A mask of a rectangle with round corners."""
    width, height = size
    mask = Image.new("L", (width * SMOOTH, height * SMOOTH))
    ImageDraw.Draw(mask).rounded_rectangle(
        (0, 0, width * SMOOTH - 1, height * SMOOTH - 1), radius * SMOOTH, fill=255)
    return mask.resize(size, Image.LANCZOS)


def gradient(size, colours):
    column = Image.new("RGB", (1, 2))
    for y, colour in enumerate(colours):
        column.paste(colour, (0, y, 1, y + 1))
    return column.resize(size, Image.BILINEAR)


def with_bars(picture):
    """Gives the system bars their room back, in the colours the app has beside them."""
    width, height = picture.size
    top, bottom = round(width * STATUS_BAR), round(width * NAVIGATION_BAR)
    whole = Image.new("RGB", (width, top + height + bottom))
    whole.paste(picture.crop((0, 0, width, 1)).resize((width, top)), (0, 0))
    whole.paste(picture, (0, top))
    whole.paste(picture.crop((0, height - 1, width, height)).resize((width, bottom)),
                (0, top + height))
    return whole


def device(picture, radius, bezel):
    """The picture as a screen, with its bezel and metal edge."""
    width, height = picture.size
    around = bezel + EDGE
    size = (width + 2 * around, height + 2 * around)
    drawn = Image.new("RGBA", size)
    drawn.paste(gradient(size, METAL), (0, 0), rounded(size, radius + around))
    inner = (width + 2 * bezel, height + 2 * bezel)
    drawn.paste(BEZEL, (EDGE, EDGE, EDGE + inner[0], EDGE + inner[1]),
                rounded(inner, radius + bezel))
    drawn.paste(picture, (around, around), rounded(picture.size, radius))
    return drawn


def phone(picture):
    height = round(PHONE_WIDTH * picture.height / picture.width)
    front = device(picture.resize((PHONE_WIDTH, height), Image.LANCZOS), PHONE_RADIUS, PHONE_BEZEL)
    around = PHONE_BEZEL + EDGE
    camera = rounded((CAMERA, CAMERA), CAMERA / 2)
    front.paste(BEZEL, ((front.width - CAMERA) // 2,
                        around + (round(PHONE_WIDTH * STATUS_BAR) - CAMERA) // 2), camera)
    # The buttons stand out behind the right edge.
    whole = Image.new("RGBA", (front.width + 3, front.height))
    draw = ImageDraw.Draw(whole)
    for top, length in (0.24, 0.07), (0.34, 0.13):
        y = round(front.height * top)
        draw.rounded_rectangle((front.width - 6, y, front.width + 2, y + front.height * length),
                               2, fill=BUTTON)
    whole.alpha_composite(front)
    return whole


def place(banner, drawn, at, blur, strength):
    """Puts a device on the banner, over its shadow."""
    shadow = Image.new("L", banner.size)
    shadow.paste(drawn.getchannel("A"), (at[0], at[1] + blur // 2))
    shadow = shadow.filter(ImageFilter.GaussianBlur(blur)).point(lambda a: round(a * strength))
    black = Image.new("RGBA", banner.size)
    black.putalpha(shadow)
    banner.alpha_composite(black)
    banner.alpha_composite(drawn, at)


def main():
    options = argparse.ArgumentParser(description="Draws the README's banner.")
    options.add_argument("--desktop", default="home-video", help="a name in screenshots/desktop")
    options.add_argument("--mobile", default="music-player", help="a name in screenshots/mobile")
    options.add_argument("--output", type=Path, default=SCREENSHOTS / "banner.webp")
    options = options.parse_args()

    picture = Image.open(SCREENSHOTS / "desktop" / f"{options.desktop}.webp").convert("RGB")
    height = round(SCREEN_WIDTH * picture.height / picture.width)
    screen = device(picture.resize((SCREEN_WIDTH, height), Image.LANCZOS),
                    SCREEN_RADIUS, SCREEN_BEZEL)
    picture = Image.open(SCREENSHOTS / "mobile" / f"{options.mobile}.webp").convert("RGB")
    front = phone(with_bars(picture))

    width = MARGIN + screen.width + PHONE_OUT + MARGIN
    height = MARGIN + screen.height + PHONE_DOWN + MARGIN
    banner = Image.new("RGBA", (width, height))
    place(banner, screen, (MARGIN, MARGIN), 20, 0.35)
    place(banner, front, (width - MARGIN - front.width, height - MARGIN - front.height), 24, 0.6)
    banner.save(options.output, quality=88, method=6)
    print(f"{options.output}: {width}x{height}, {options.output.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
