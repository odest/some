# AGENTS.md

## Project

Some (Simple, Opinionated Media Experience) is an Android media app that combines a YouTube client, a YouTube Music client, a local music player, and a local video player.

Scope is deliberately narrow. Implement only what the current features need, and do not add features, settings, or options beyond them without asking first.

## Layout

```
mobile/    Android app
desktop/   Windows app, in Rust
assets/    Logo and README badges
docs/      UI design and feature guides
tools/     Logo and badge generators
```

Before working in `mobile/`, read [its instructions](mobile/AGENTS.md).

## Conventions

- Commit messages follow Conventional Commits.
- Shared asset generators live under `tools/`, such as `tools/logo/generate_logo.py`. Tools for a single app live in that app's own `tools/`.
