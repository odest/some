"""Write the mobile app's release badge from .release-please-manifest.json.

The Release workflow runs this on release-please's pull request for it, so the badge
shows the new version once that pull request is merged.

Writes:
  assets/badges/release.svg

Usage (from the repository root):
  pip install fonttools uharfbuzz
  python tools/badges/generate_release.py
"""
import json

from badges import ROOT, info_badge, write


def main():
    manifest = json.loads((ROOT / ".release-please-manifest.json").read_text(encoding="utf-8"))
    write("release", info_badge("rocket_launch", "Release", f"v{manifest['mobile']}"))


if __name__ == "__main__":
    main()
