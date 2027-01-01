# Architecture

Voxarium is one executable that plays different roles depending on its argument.

```
 window (wry)   browser, phone   agent (HTTP)      agent (stdio)
      |               |               |                  |
      |               |               |            voxarium mcp
      +-------+-------+-------+-------+------------------+
              |  HTTP on 127.0.0.1:8765, or 0.0.0.0:8766 from the network
        voxarium daemon      voices, projects, queue, downloads
              |  JSON lines on stdin and stdout
        voxarium server            the same daemon, open to the network at once, for computers without a screen
        voxarium --motore          VoxCPM2 full, on the graphics card
        voxarium --motore-llama    any other model, through llama-server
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
| `src/llama.rs` | Speech engine process for the models of llama.cpp: starts `llama-server` and speaks for it |
| `src/catalog.rs` | The list of models: reading, updating, adding from Hugging Face, unpacking the engine |
| `src/hardware.rs` | What the computer offers, and which model to suggest |
| `src/orecchio.rs` | Whisper transcription, on the CPU |
| `src/access.rs` | Keys, single-use links, folders and text that come from others |
| `src/network.rs` | Server for other computers, and client of such a server |
| `src/update.rs` | Version, update check and installation, format of the data |
| `src/audio.rs` | Resampling, loudness, trimming, pitch |
| `src/tuning.rs` | Shaping of a voice: tone, pace, room and the other effects |
| `src/dictionary.rs` | Sounds of the words of every language: the ones included, the user's changes, the text file to edit |
| `src/performance.rs` | How a line was said by the user, the controls that ask for the same, and how close each take is |
| `src/memory.rs` | What each voice learned from its corrections, and how it changes the direction |
| `src/output.rs` | Output profiles and encoders, notes in the files, check of a file |
| `src/watermark.rs` | The mark inside the sound, and its detection |
| `src/testo.rs` | Sentence splitting, Italian numbers, comparison with the transcription |
| `src/scarica.rs` | Model download with resume and checksum |
| `src/condividi.rs` | `.voxarium` voice sets |
| `src/personaggi.rs` | The 100 characters and how one is chosen |
| `ui/` | Interface: one page, no framework and no build step. `shaping.js` has the Shape and Output views, `models.js` the choice of the model, `studio.js` the Studio, `script.js` the script as a text file, `bans.js` the banned takes, `sample.js` the choice of the sample, `spectrum.js` the spectrum, `dictionary.js` the dictionaries and the credits, `markdown.js` the notes of a version, `backstage.js` the queue and the log |
| `ui/toni/` | The masks of the tones and the logo. The website has its own copy in `site/toni/` |
| `installer/` | Windows installer, for Inno Setup |
| `site/` | Download page |
| `vendor/` | Two patched libraries and an empty stand-in for one that is never compiled, see [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) |

## Models

- One of several models generates the speech: see [models.md](models.md). The daemon talks to both engines in the same way, so a new model is an
  entry in a list and not new code.
- [Whisper large-v3-turbo](https://huggingface.co/openai/whisper-large-v3-turbo) checks the words. It runs through
  [Candle](https://github.com/huggingface/candle) on the CPU, and it is optional.

## Access rules

Every request needs a secret, on this computer too: `127.0.0.1` is reachable by other users of the machine and by any page open in a browser.

| From | Secret | May do |
|---|---|---|
| Window or browser on this computer | Cookie, given by a link that works once and for two minutes | Everything |
| Local programs, such as `voxarium mcp` | `access.key`, in the data folder, readable only by its owner | Everything |
| Network, port 8766, private addresses only | Key of the network, 128 random bits, new each time access is turned on | The commands in `DALLA_RETE`, in `src/api.rs` |

- `Host`, `Origin` and `Sec-Fetch-Site` are checked before the secret, so other websites are refused even in a browser that has the cookie.
- A strict Content Security Policy lets only the scripts of the interface run, and no page can frame it.
- Before sending the key, a local client asks whoever answers on the port to prove that it knows the key.
- Agents choose folders only on drives of their own computer. Network paths are refused, and files of others are not overwritten.
- `.github/scripts/smoke.sh` checks these rules on the built program, on Windows and Linux.

## Versions

The version is in `Cargo.toml` and nowhere else. `src/update.rs` also has `DATA_FORMAT`: raise it, and add the conversion, only when older
versions could no longer read the data folder. When two copies of different versions are installed, the newer service wins.
