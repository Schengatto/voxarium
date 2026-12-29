<div align="center">

<img src="risorse/icona.png" width="120" alt="Voxarium: a green tragic mask and a red comic mask">

# Voxarium

**Expressive voices in 30 languages, invented or cloned, generated on your own computer.**

[Download](https://schengatto.github.io/voxarium/) ·
[User guide](docs/user-guide.md) ·
[Connect your agents](#connect-your-agents) ·
[Contributing](CONTRIBUTING.md)

[![Build](https://github.com/Schengatto/voxarium/actions/workflows/build.yml/badge.svg)](https://github.com/Schengatto/voxarium/actions/workflows/build.yml)
[![License: PolyForm Noncommercial 1.0.0](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-8f1726)](LICENSE)

</div>

![A character performs a line on Voxarium's stage while the words light up in the speech bubble](docs/images/stage.webp)

## Why Voxarium

Good expressive voices usually mean a paid plan, a cloud account and your text on someone else's server. Voxarium uses the graphics card you
already have.

Its goal is to give the apps, games, stories and videos you make for yourself a cast of voices that you can direct, reuse and share:

- **Invent a voice** by describing it, or **clone** one from 10 to 20 seconds of audio.
- **Direct it** with twelve tones, or with your own words: "tired but amused, slow".
- **Speak 30 languages** with the same voice.
- **Let agents use it.** Claude and any other MCP client can generate the lines of the app they are building, even with the window closed.
- **Keep it private.** After the first download everything runs offline, with no account and no telemetry.

It is written in Rust. There is no Python or CUDA toolkit to install.

## Requirements

| | |
|---|---|
| **System** | Windows 10 or 11 (64 bit), or Linux with glibc 2.35 or later, such as Ubuntu 22.04 |
| **Graphics card** | Vulkan support and about 10 GB of free video memory |
| **Disk** | About 6.5 GB for the models |
| **Internet** | Only for the first download |

macOS is supported in the code, but nobody has built or tried it yet. A phone or tablet can control Voxarium
[from the browser](docs/user-guide.md#use-it-from-your-phone) while the computer does the work.

## Install

### Windows

1. Download `voxarium-windows.zip` from the [download page](https://schengatto.github.io/voxarium/) and extract it to a permanent folder, such as `C:\Voxarium`.
2. Open `voxarium.exe`. The program is not signed: if Windows shows a warning, choose **More info**, then **Run anyway**.

### Linux

```sh
tar xzf voxarium-linux.tar.gz
./voxarium/voxarium
```

It opens in a Chrome, Chromium, Edge or Brave window, otherwise in your default browser.

### First start

Choose where to save the models and press **Download and start**. The curtain opens as the download advances. You can close the window
in the meantime, and an interrupted download resumes where it stopped.

![First start: choose the folder and what to download](docs/images/install.webp)

## Create your first voice

1. In **Voices**, press **Invent a voice** and build the sentence. Voxarium suggests one of 72 characters to play it, and you can change it.

   ![Build the sentence that describes the voice](docs/images/create.webp)

2. Listen to the proposals and choose the one you like.
3. Open the voice and record it in every tone. When you play a line, the character walks on stage and performs it.

   ![The same voice in twelve tones](docs/images/tones.webp)

Use the **Studio** for scripts with several voices: compare takes, mix everything and export to MP3 or WAV.

![The Studio with a three-voice script](docs/images/studio.webp)

## Connect your agents

A single background service holds the voices, the queue and the model. The window, your phone and your agents are its clients, so agents keep
working when the window is closed. If the service is off, the first request starts it.

| Agent | Setup |
|---|---|
| **Claude Desktop** | Open **Agents** in Voxarium, press **Connect**, then restart Claude |
| **Claude Code** | `claude mcp add --scope user voxarium -- "C:\Voxarium\voxarium.exe" mcp` |
| **Other agents (stdio)** | Command `voxarium`, argument `mcp` |
| **Other agents (HTTP)** | `http://127.0.0.1:8765/mcp`, with the service already running |

Then ask, for example:

> Generate the voice lines of this game with Voxarium. Use Grandma Rose for the narrator and save the files in `assets/voices`.

The agent gets one audio file per line and a `voices.json` index. Asking again regenerates only the lines that changed.
The [user guide](docs/user-guide.md#mcp-tools) lists the tools.

![The Agents page: service status and setup commands](docs/images/agents.webp)

## Configure

Everything below is in the app, and it is saved as soon as you confirm it.

| Setting | Where | What it does |
|---|---|---|
| **Language** | Settings | Interface in English or Italian. It does not limit the languages voices speak |
| **Pronunciations** | Settings | How to read names and acronyms, one list per language |
| **Tones** | Settings | The direction the model receives for each tone. Add your own |
| **Graphics card** | Settings | Automatic by default. Change it if the wrong card is picked |
| **Word check** | First start or Settings | Whisper listens to each line and warns about words that may be wrong |
| **Start with the computer** | Agents | Starts the background service when you log in. Off by default |
| **Phone access** | Phone | Lets a phone on the same Wi-Fi control Voxarium. Off by default |

![Settings: pronunciations, tones and graphics card](docs/images/settings.webp)

From a terminal you can use `voxarium daemon`, `voxarium status` and `voxarium stop`. Data folders and environment variables are in the
[user guide](docs/user-guide.md#files-and-environment-variables).

The screenshots use the built-in test engine.

## Build from source

You need [Rust](https://rustup.rs) 1.92 or later and a C compiler.

```sh
git clone https://github.com/Schengatto/voxarium.git
cd voxarium
cargo build --release
```

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to work on the interface without a graphics card, and
[docs/architecture.md](docs/architecture.md) how the program is organised.

## Use voices responsibly

Clone a voice only with the consent of the person it belongs to. Say that the audio is synthetic when you publish it. Do not use Voxarium to
impersonate or deceive anyone.

## License

Voxarium is **free for noncommercial use** under the [PolyForm Noncommercial License 1.0.0](LICENSE). You can use, study, change and share it
for personal projects, study, research and nonprofit work. You cannot use it, or anything built on it, for commercial purposes.

The source is public, but because of this restriction it is *source-available*, not open source as the
[Open Source Initiative](https://opensource.org/osd) defines it. For commercial use, contact the author at
[enricoschintu.com](https://enricoschintu.com).

The models, fonts and libraries keep their own licenses: see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Created by [Enrico Schintu](https://enricoschintu.com).
