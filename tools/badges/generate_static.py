"""Write the README badges that don't change on a release.

Writes:
  assets/badges/android.svg      minimum Android version, from minSdk
  assets/badges/license.svg
  assets/badges/signed.svg
  assets/badges/get-github.svg   the download button

Run again by hand after changing the design or minSdk.

Usage (from the repository root):
  pip install fonttools uharfbuzz
  python tools/badges/generate_static.py
"""
import re

from badges import ROOT, get_badge, info_badge, write

# Android version of each API level the app may require
ANDROID_VERSIONS = {26: "8.0", 27: "8.1", 28: "9", 29: "10", 30: "11", 31: "12",
                    32: "12L", 33: "13", 34: "14", 35: "15", 36: "16"}


def main():
    gradle = (ROOT / "mobile" / "app" / "build.gradle.kts").read_text(encoding="utf-8")
    min_sdk = int(re.search(r"minSdk\s*=\s*(\d+)", gradle).group(1))
    write("android", info_badge("android", "Android", f"{ANDROID_VERSIONS[min_sdk]}+"))
    write("license", info_badge("balance", "License", "GPL-3.0"))
    write("signed", info_badge("verified_user", "Signed", "SHA-256"))
    write("get-github", get_badge())


if __name__ == "__main__":
    main()
