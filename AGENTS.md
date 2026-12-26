# AGENTS.md

## Project

Some (Simple, Opinionated Media Experience) is an Android media app that combines a YouTube client, a YouTube Music client, a local music player, and a local video player.

Scope is deliberately narrow. Implement only what the current features need, and do not add features, settings, or options beyond them without asking first.

## Layout

```
core/      YouTube and YouTube Music access, song recognition, file transfer, and the user's library
           with its syncing, which both apps share, in Rust
mobile/    Android app
desktop/   Windows app, in Rust
i18n/      The texts both apps have, in every language
assets/    Logo, README badges and screenshots
docs/      UI design and feature guides, the Tools tab, the shared core and the texts
tools/     Logo and badge generators, screenshot tools
```

Before working in `mobile/` or `desktop/`, read its instructions: [mobile](mobile/AGENTS.md), [desktop](desktop/AGENTS.md). Before changing how either app reaches YouTube or other devices, read [The shared core](docs/core.md). Before adding or changing what either app says, read [The texts of the apps](docs/i18n.md). Before adding or changing a tool, read [Tools](docs/tools.md).

## Conventions

- Commit messages follow Conventional Commits.
- `core/localsend/` is a copy of LocalSend's core. Change nothing in it: [its README](core/localsend/README.md) says how to take over a new version.
- The tools of both apps live under `tools/`, such as `tools/logo/generate_logo.py` and `tools/screenshots/desktop.ps1`.

## Screenshots

The README's pictures are in `assets/screenshots/`. Run the tools from the repository root, in PowerShell:

- `./tools/screenshots/desktop.ps1` gives the open desktop app's window the size of the pictures. Then go to the screen, move the pointer off the window, and run `./tools/screenshots/desktop.ps1 music-player` to save `desktop/music-player.webp`. Requires `cwebp` on PATH.
- `./tools/screenshots/mobile.ps1 music-player` saves the connected device's screen as `mobile/music-player.webp`. See [its instructions](mobile/AGENTS.md#screenshot-tool).
- `python tools/screenshots/banner.py` draws `banner.webp`, the picture at the top of the README, from `desktop/home-video.webp` and `mobile/music-player.webp`. Run it again after replacing either. `--desktop` and `--mobile` take the names of other screenshots. Requires `pip install pillow`.
