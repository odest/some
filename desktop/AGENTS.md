# AGENTS.md

The Windows app. The [instructions for the whole repository](../AGENTS.md) apply here too. Paths and commands below are relative to `desktop/`.

## Stack

- Rust, with GPUI for the interface and the Material 3 Expressive components of `gpui-kit-material`
- YouTube, YouTube Music, song recognition, file transfer, and the user's library come from the [shared core](../docs/core.md), `../core`, which is part of this Cargo workspace.
- mpv (`libmpv`) plays videos and music.
- GPUI is [our fork](https://github.com/opensome/gpui), pinned in `Cargo.toml`.

## Source layout

```
src/            The app
src/screens/    Its pages, players, and dialogs
src/ui/         What pages are made of: cards, lists, menus
src/player/     mpv
build/          Build script: writes a function for each text, and the program's icon
i18n/           The texts only this app has
docs/           Decisions and progress
installer/      Windows installer
scripts/        Get and test libmpv
```

## Commands

```sh
./scripts/get-libmpv.ps1                 # download libmpv, once, in PowerShell
cargo run                                # build and start
cargo test --workspace --exclude localsend   # unit tests, those of the core too
cargo clippy --locked --all-targets      # lint
cargo fmt                                # format
```

## Conventions

- Read [Decisions](docs/decisions.md) before changing how something works, and add new ones there. [Progress](docs/progress.md) says what is done and what the known limits are.
- Texts are never written in the code. Those the Android app has too are in `../i18n/`, the others in `i18n/`. Write each one in English and translate it into every language there, then call it by its name: `texts::cancel()`. [The texts of the apps](../docs/i18n.md) has the rules.
- Numbers, ages, and names of languages come from `src/icu.rs` and `src/words.rs`.
- The core's calls wait for the answer: run them with `blocking::unblock`, never on the interface's thread.
- Whatever is outside the app is reached through the `Source` trait, so tests and pictures run on the made-up content of `src/sample.rs`.

## Checking the design

`cargo run --features capture -- home.png,1280x840,dark,home+music,0` saves a picture of a screen without clicking there. `src/capture.rs` lists what can be shown; `turkish+` in front shows it in Turkish. Look at a wide window and a narrow one, such as `420x800`. Build it in the usual `target`, without a `--target-dir` of its own: a second folder keeps another copy of every dependency, more than 10 GB. If `some.exe` can't be replaced because the app is open, ask for it to be closed.
