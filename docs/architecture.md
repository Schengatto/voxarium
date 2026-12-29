# Architecture

Voxarium is one executable that plays different roles depending on its argument.

```
 window (wry)   browser, phone   agent (HTTP)      agent (stdio)
      |               |               |                  |
      |               |               |            voxarium mcp
      +-------+-------+-------+-------+------------------+
              |  HTTP on 127.0.0.1:8765
        voxarium daemon      voices, projects, queue, downloads
              |  JSON lines on stdin and stdout
        voxarium --motore    model on the graphics card
```

- **The daemon** is the only process that owns data. A file lock makes sure there is just one. Clients start it when it is missing.
- **The engine** is a child process, so a graphics driver crash cannot take the daemon down and freeing the card means ending a process.
- **The window** is a web view on the daemon's page. Linux uses an installed browser instead.

## Source map

The code still uses Italian names. Its translation to English is in progress.

| File | Role |
|---|---|
| `src/main.rs` | Entry point, HTTP listeners, window |
| `src/demone.rs` | Background service: start, stop, idle release, start with the computer |
| `src/app.rs` | State, voices, projects, job queue |
| `src/api.rs` | HTTP API and its access checks |
| `src/mcp.rs` | MCP tools and Claude Desktop setup |
| `src/motore.rs` | Speech engine process, and the test engine |
| `src/orecchio.rs` | Whisper transcription, on the CPU |
| `src/audio.rs` | Resampling, loudness, trimming, pitch, MP3 and WAV |
| `src/testo.rs` | Sentence splitting, Italian numbers, comparison with the transcription |
| `src/scarica.rs` | Model download with resume and checksum |
| `src/condividi.rs` | `.voxarium` voice sets |
| `src/personaggi.rs` | The 72 characters and how one is chosen |
| `ui/` | Interface: one page, no framework and no build step |
| `site/` | Download page |
| `vendor/` | Two patched libraries, see [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) |

## Models

- [VoxCPM2](https://huggingface.co/openbmb/VoxCPM2) generates the speech. It runs through [Burn](https://burn.dev) on Vulkan.
- [Whisper large-v3-turbo](https://huggingface.co/openai/whisper-large-v3-turbo) checks the words. It runs through
  [Candle](https://github.com/huggingface/candle) on the CPU, and it is optional.

## Access rules

The page and the API answer only to requests made for this computer: other websites are refused by checking the `Host` and `Origin` headers.
Phone access is a second listener on port 8766 that requires a random 128-bit key. Commands that touch the computer, such as installing,
changing the setup of agents or stopping the service, are refused from a phone.
