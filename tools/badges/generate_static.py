"""Write the README badges that don't change on a release.

Writes:
  assets/badges/license.svg
  assets/badges/get-android.svg   the download buttons
  assets/badges/get-windows.svg

Run again by hand after changing the design.

Usage (from the repository root):
  pip install fonttools uharfbuzz
  python tools/badges/generate_static.py
"""
from badges import get_badge, info_badge, write


def main():
    write("license", info_badge("balance", "License", "GPL-3.0"))
    write("get-android", get_badge("android", "Android"))
    write("get-windows", get_badge("window", "Windows"))


if __name__ == "__main__":
    main()
