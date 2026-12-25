# LocalSend's core

The Rust core of [LocalSend](https://github.com/localsend/localsend), which finds devices on the local
network and moves files between them. It is a copy, under its own [license](LICENSE) (Apache-2.0).
Only `core/src/nearby/` calls it.

|         |                                            |
|---------|--------------------------------------------|
| Folder  | `packages/core`                            |
| Commit  | `c9c3e3fc01fbf96a835838b067a30f51787344bc` |
| Of      | December 14, 2026                          |

`src/`, `assets/`, and `Cargo.toml` are as they are there, but for the `[[example]]` in `Cargo.toml`,
whose file isn't copied. Change nothing else, so that the next version can take its place: what we need
otherwise belongs in `core/src/nearby/`. This file and `rustfmt.toml`, which keeps `cargo fmt --all`
from rewriting the copy, are ours.

It isn't a Git dependency because Cargo would also fetch LocalSend's submodule, all of Flutter. The
`localsend` on crates.io is somebody else's.

## Updating

With a clone of LocalSend at `$clone` and the new commit as `$commit`, in Bash at the root of this
repository:

```sh
rm -r core/localsend/{src,assets,Cargo.toml,LICENSE}
git -C "$clone" -c core.autocrlf=false archive "$commit" packages/core/{src,assets,Cargo.toml} |
  tar -x -C core/localsend --strip-components=2
git -C "$clone" show "$commit:LICENSE" > core/localsend/LICENSE
```

Then take the `[[example]]` out of `Cargo.toml`, write the commit above, and run the tests of `core/`
and `NearbyTest` of the Android app. To see that the copy is still the original:

```sh
git -C "$clone" -c core.autocrlf=false archive "$commit" packages/core/{src,assets,Cargo.toml} |
  tar -x -C /tmp && diff -r --strip-trailing-cr /tmp/packages/core core/localsend
```

Only the `[[example]]` and the files of this folder that aren't LocalSend's may differ.
