<div align="center">

<img src="risorse/icona.png" width="120" alt="Voxarium: a green tragic mask and a red comic mask">

# Voxarium

**Expressive voices in 30 languages, invented or cloned, generated on your own computer.**

[Download](https://schengatto.github.io/voxarium/) ·
[User guide](docs/user-guide.md) ·
[How voices are created](#how-voices-are-created) ·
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
- **Shape it** with sliders for pitch, pace, warmth, presence, room and more, and hear the difference at once.
- **Speak 30 languages** with the same voice.
- **Export it small or lossless**: Opus, Ogg Vorbis, MP3, FLAC or WAV, with output profiles you can edit.
- **Let agents use it.** Claude and any other MCP client can generate the lines of the app they are building, even with the window closed.
- **Share it on your network.** Install it on one computer and use its voices from the others.
- **Keep it private.** After the first download voices are generated offline, with no account and no telemetry.

It is written in Rust. There is no Python or CUDA toolkit to install.

## Requirements

| | |
|---|---|
| **System** | Windows 10 or 11 (64 bit), or Linux with glibc 2.35 or later, such as Ubuntu 22.04 |
| **Memory** | From 4 GB with the smallest model. The most expressive one needs about 5.5 GB of free video memory to be fast |
| **Graphics card** | Optional with the small models. Any card with Vulkan support |
| **Disk** | From 0.3 GB to 5 GB for a model, plus 1.6 GB for the optional word check |
| **Internet** | For the first download, and once a day to look for updates, which you can turn off |

These are the needs of the computer that generates the voices. Other PCs, phones and tablets can
[use it over the network](#one-computer-for-the-whole-network) from the browser. macOS is supported in the code, but nobody has built or tried
it yet.

## Install

### Windows

1. Download `voxarium-setup.exe` from the [download page](https://schengatto.github.io/voxarium/) and open it. The program is not signed: if Windows
   shows a warning, choose **More info**, then **Run anyway**.
2. Follow the steps. No administrator rights are needed. If Voxarium is already installed, the installer says which version it found and asks
   whether to upgrade it, or to install the same version again. Your voices are not touched.

If you prefer not to install anything, extract `voxarium-windows.zip` to a permanent folder and open `voxarium.exe`.

### Linux

```sh
tar xzf voxarium-linux.tar.gz
./voxarium/voxarium
```

It opens in a Chrome, Chromium, Edge or Brave window, otherwise in your default browser.

### First start

Voxarium looks at your computer and suggests the [model](docs/models.md) that suits it. Choose one, choose where to save it, and press
**Download and start**. The curtain opens as the download advances. You can close the window
in the meantime, and an interrupted download resumes where it stopped.

![First start: choose the folder and what to download](docs/images/install.webp)

## Create your first voice

1. In **Voices**, press **Invent a voice** and build the sentence. Voxarium suggests one of 72 characters to play it, and you can change it.

   ![Build the sentence that describes the voice](docs/images/create.webp)

2. Listen to the proposals and choose the one you like.
3. Open the voice and record it in every tone. When you play a line, the character walks on stage and performs it. If a tone does not convince
   you, **Regenerate tone** creates three variants to compare, or lets you adjust every setting of that tone.

   ![The same voice in twelve tones](docs/images/tones.webp)

4. Press **Shape the voice** to change how it sounds. Each control says in words what it does, and the voice plays again after every change.

   ![Shape the voice: presets, tone curve and sliders with their effect in words](docs/images/shape.webp)

Use the **Studio** for scripts with several voices: compare takes, mix everything and export the whole script or one file per line.

![The Studio with a three-voice script](docs/images/studio.webp)

Choose how the files are written in **Output**. A line of five seconds takes about 490 KB as WAV, 36 KB as Ogg and 10 KB as compact Opus. You
can listen to a profile and weigh it before using it.

![Output profiles with format, quality and real size](docs/images/output.webp)

## How voices are created

```
 description ──► model ────► proposals ──► you choose ──┐
                                                        ├──► voice = sample + its text
 recording ────► trim, level, transcribe (Whisper) ─────┘
                                                        │
 text + tone ───────────────► model ◄───────────────────┘
                                 │
                 Whisper checks the words, the best take wins
                                 │
             your shaping ──► loudness ──► output profile ──► file
```

1. **The voice.** An invented voice starts from a sentence such as "elderly woman, warm and slow". The model reads a test line following that
   description, a few times, and the proposal you choose becomes the *sample*. A cloned voice starts from 3 to 30 seconds of real speech. In both
   cases a voice is just that short recording and its text: nothing is trained, so it is ready at once.
2. **The line.** For each line the model receives the sample, the text, and the tone as a short direction. It answers with the same voice acting
   that line, in any of the 30 languages.
3. **The check.** Whisper, if installed, transcribes the take and compares the words. If they differ, another take is recorded and the best one
   is kept.
4. **The finish.** Your shaping of the voice is applied, then loudness, silences and fades, and the file is written in the chosen format.

You do not need to install any tool. These are the parts inside the program:

| Part | Used for | Runs on |
|---|---|---|
| A [speech model](docs/models.md) of your choice: VoxCPM2, Qwen3-TTS, ZONOS3 Mini, Pocket TTS, or another one | Generating speech | Graphics card or processor, through [llama.cpp](https://github.com/ggml-org/llama.cpp) or [Burn](https://burn.dev) |
| [Whisper large-v3-turbo](https://huggingface.co/openai/whisper-large-v3-turbo), 1.6 GB, optional | Checking words, transcribing samples | Processor, through [Candle](https://github.com/huggingface/candle) |
| LAME, Opus, Vorbis and FLAC encoders | Writing files | Processor |

## Connect your agents

A single background service holds the voices, the queue and the model. The window, the other devices and your agents are its clients, so agents keep
working when the window is closed. If the service is off, the first request starts it.

| Agent | Setup |
|---|---|
| **Claude Desktop** | Open **Agents** in Voxarium, press **Connect**, then restart Claude |
| **Claude Code** | Copy the command shown in **Agents**: it is `claude mcp add --scope user voxarium -- "<path of voxarium>" mcp` |
| **Other agents (stdio)** | Command `voxarium`, argument `mcp` |
| **Other agents (HTTP)** | `http://127.0.0.1:8765/mcp` with the header shown in **Agents**, and the service already running |

Then ask, for example:

> Generate the voice lines of this game with Voxarium. Use Grandma Rose for the narrator and save the files in `assets/voices`.

The agent lists the voices you created, then calls `generate_voices` with something like this:

```json
{
  "voice": "Grandma_Rose",
  "language": "en",
  "folder": "C:\\Games\\Forest\\assets\\voices",
  "format": "opus",
  "lines": [
    { "id": "welcome", "text": "Welcome back, my dear!", "tone": "cheerful" },
    { "id": "game_over", "text": "Never mind. Try again.", "tone": "warm", "direction": "slow, smiling" }
  ]
}
```

It gets one audio file per line, here `welcome.opus` and `game_over.opus`, and a `voices.json` index with the text, voice, tone and duration of
each one, ready to be loaded by the app. Asking again regenerates only the lines that changed.
The [user guide](docs/user-guide.md#mcp-tools) lists the tools.

![The Agents page: service status and setup commands](docs/images/agents.webp)

## One computer for the whole network

Install Voxarium on the computer with the best graphics card, or on an always-on machine, and use it from the others. Open **Network** and turn
access on, or run `voxarium network on` on a machine without a screen. Then:

- **From a browser**, on a PC, phone or tablet, open the link once: you get the whole interface.
- **From the agents of another PC**, run the command shown on that page. With Voxarium installed there too, the files arrive straight in the
  project folder, and that PC needs neither the models nor a graphics card.

![The Network page: link, QR code and commands for the agents of other computers](docs/images/network.webp)

Access is off by default, needs a random key and is limited to private networks. [How to set up a server](docs/user-guide.md#use-it-from-the-network).

For a server without a screen there is a [Docker image](docs/docker.md).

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
| **Output profiles** | Output | Format, quality, sample rate, channels, loudness, silences and fades of the files |
| **Network access** | Network | Lets the other devices of your network use Voxarium. Off by default |
| **Updates** | Settings | Looks for a new version once a day. It is installed only when you say so |

![Settings: pronunciations, tones and graphics card](docs/images/settings.webp)

From a terminal, `voxarium --help` lists the commands. Data folders and environment variables are in the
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
impersonate or deceive anyone. The [terms of use](TERMS.md) say what is not allowed, and the [privacy note](PRIVACY.md) what leaves your computer:
almost nothing.

Every exported file is marked as generated by AI in two ways: a note in the file, and an inaudible watermark in the sound that survives
conversions and cuts. Anyone can check a file in **Settings**, or with `voxarium check <file>`. [How it works](docs/compliance.md).

## License

Voxarium is **free, and it cannot be sold**. The license is the [PolyForm Noncommercial License 1.0.0](LICENSE), with an
[additional permission](NOTICE) for the audio.

| | |
|---|---|
| Use the voices and audio you create, also in products you sell | Yes, companies included |
| Use, study, change and share Voxarium for noncommercial purposes | Yes |
| Sell or rent Voxarium, include it in a commercial product, or offer it as a commercial service | No |

The source is public, but because of this restriction it is *source-available*, not open source as the
[Open Source Initiative](https://opensource.org/osd) defines it. For anything else, contact the author at
[enricoschintu.com](https://enricoschintu.com).

The models, fonts and libraries keep their own licenses: see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Created by [Enrico Schintu](https://enricoschintu.com).
