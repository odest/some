"""Write what the README says about the apps' versions, from .release-please-manifest.json.

The Release workflow runs this on release-please's pull requests, so the README shows
an app's new version once its pull request is merged.

Writes:
  assets/badges/android.svg
  assets/badges/windows.svg
  README.md                   the links to the desktop app's release. GitHub's link to the
                              latest release is always the mobile app's.

Usage (from the repository root):
  pip install fonttools uharfbuzz
  python tools/badges/generate_release.py
"""
import json
import re

from badges import ROOT, info_badge, write


def main():
    manifest = json.loads((ROOT / ".release-please-manifest.json").read_text(encoding="utf-8"))
    write("android", info_badge("android", "Android", f"v{manifest['mobile']}"))
    write("windows", info_badge("window", "Windows", f"v{manifest['desktop']}"))

    readme = ROOT / "README.md"
    text = readme.read_bytes().decode("utf-8")
    link = f"/releases/tag/desktop-v{manifest['desktop']}\""
    text, links = re.subn(r'/releases/tag/desktop-v[^"]+"', link, text)
    if not links:
        raise SystemExit("README.md has no link to the desktop app's release")
    readme.write_bytes(text.encode("utf-8"))


if __name__ == "__main__":
    main()
