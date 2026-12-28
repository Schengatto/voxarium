# Voxarium

Expressive voices in 30 languages, invented or cloned, generated on your own computer. Written in Rust, with an interface in English and Italian
and an MCP server that lets Claude generate the voices for your apps.

**[Download for Windows and Linux](https://schengatto.github.io/voxarium/)**. The full guide is in [LEGGIMI.md](LEGGIMI.md) (Italian).

Created by [Enrico Schintu](https://enricoschintu.com).

## Build

    cargo build --release

Needs Rust 1.89 or later. Pushing a tag such as `v1.0.0`, equal to the version in `Cargo.toml`, makes the CI build, test and publish both programs.

## Licence

MIT or Apache-2.0, at your choice. Every package lists the licences of the libraries inside it, including LAME (LGPL).
