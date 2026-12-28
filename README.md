# Voxarium

Expressive voices in 30 languages, invented or cloned, generated on your own computer. Written in Rust, with an interface in English and Italian
and a background service that lets Claude and other agents generate the voices for your apps over MCP, even with the window closed.

**[Download for Windows and Linux](https://schengatto.github.io/voxarium/)**. The full guide is in [LEGGIMI.md](LEGGIMI.md) (Italian).

Created by [Enrico Schintu](https://enricoschintu.com).

## Agents

    claude mcp add --scope user voxarium -- "/path/to/voxarium" mcp

Any agent can run `voxarium mcp` (stdio). It starts the background service when needed. With the service on, `http://127.0.0.1:8765/mcp` works too.
`voxarium daemon`, `voxarium status` and `voxarium stop` control the service from a terminal.

## Build

    cargo build --release

Needs Rust 1.89 or later. Pushing a tag such as `v1.0.0`, equal to the version in `Cargo.toml`, makes the CI build, test and publish both programs.

## Licence

MIT or Apache-2.0, at your choice. Every package lists the licences of the libraries inside it, including LAME (LGPL).
