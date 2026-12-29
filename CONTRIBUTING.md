# Contributing to Voxarium

Thank you for your help. Bug reports, translations, documentation and code are all welcome. By taking part you agree to follow the
[Code of Conduct](CODE_OF_CONDUCT.md).

## Before you start

- **Bugs and ideas**: search the [issues](https://github.com/Schengatto/voxarium/issues) first, then open one.
- **Security problems**: do not open an issue. Follow [SECURITY.md](SECURITY.md).
- **Large changes**: open an issue before writing code, so we can agree on the direction.

English is the language of the project: issues, commits, documentation and new code.

## Set up

You need [Rust](https://rustup.rs) 1.92 or later and a C compiler. On Windows use the MSVC toolchain.

```sh
cargo build --release
cargo test --release
```

Without a graphics card, or to work on the interface, use the test engine. It needs no model and plays synthetic tones:

```sh
VOXARIUM_FINTO=1 VOXARIUM_DIR=/tmp/voxarium-dev cargo run --release
```

In PowerShell, set `$env:VOXARIUM_FINTO=1` and `$env:VOXARIUM_DIR="$env:TEMP\voxarium-dev"` first. `VOXARIUM_DIR` keeps your own voices out of
the way. [docs/architecture.md](docs/architecture.md) explains where things are.

## Pull requests

1. Keep each pull request about one thing.
2. Add or update tests when behaviour changes.
3. Run `cargo test --release` and `.github/scripts/smoke.sh target/release/voxarium`.
4. Write every text of the interface in both English and Italian.
5. Update the documentation and [CHANGELOG.md](CHANGELOG.md) when users will notice the change.
6. For a new dependency, check that its license is in `about.toml`. The CI fails otherwise.

Do not submit recordings, voices or artwork that you have no right to share.

## License of your contributions

Voxarium is distributed under the [PolyForm Noncommercial License 1.0.0](LICENSE). By submitting a contribution you confirm that you have the
right to submit it, you license it under those same terms, and you also allow Enrico Schintu to use it and distribute it under other terms,
including commercial ones. You keep the copyright of your work.

## Releases

For the maintainer. The version in `Cargo.toml` is the only source, and follows [Semantic Versioning](https://semver.org/): *patch* for fixes,
*minor* for new features, *major* when agents, voice sets or data of earlier versions stop working.

1. Keep the notes of each change under **Unreleased** in the changelog.
2. Run `.github/scripts/set-version.sh 1.2.0`. It updates `Cargo.toml`, `Cargo.lock` and the changelog.
3. Commit and push to `main`, and wait for the build to pass.
4. In **Actions**, **Build**, press **Run workflow** and tick **Publish**. The CI builds and tests again, creates the tag and publishes the packages
   with the notes from the changelog. Installed copies find the new version within a day.

A version such as `1.2.0-beta.1` is published as a pre-release and is not offered to installed copies.
