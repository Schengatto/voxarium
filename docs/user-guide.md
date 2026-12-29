# Voxarium user guide

- [Voices](#voices)
- [Characters](#characters)
- [Tones and directions](#tones-and-directions)
- [Studio](#studio)
- [Share voices](#share-voices)
- [Agents and the background service](#agents-and-the-background-service)
- [MCP tools](#mcp-tools)
- [Use it from your phone](#use-it-from-your-phone)
- [Languages](#languages)
- [Files and environment variables](#files-and-environment-variables)
- [Update](#update)
- [Troubleshooting](#troubleshooting)

## Voices

**Invent a voice** builds a description from a sentence: who speaks, age, timbre, language and style. **More control** lets you write the
description yourself, in English, and change the test line. Voxarium proposes several versions; the one you choose becomes the voice.

**Clone from audio** needs 10 to 20 seconds of one person speaking, without music or noise, from a file or the microphone. Clone a voice only
if the person agrees.

## Characters

Every voice has one of 72 characters. Voxarium picks it from the age, sex, timbre, style and name of the voice, or from the pitch of the
recording for a cloned voice. Click the portrait to change it: only the look changes, never the sound.

## Tones and directions

A tone is a short direction in English that the model follows. There are twelve, and you can edit them or add more in **Settings**. In the
Studio you can add an extra direction to a single line, such as "tired but amused, slow".

## Studio

A project is a script. Each line has a voice, a tone and one or more takes. **Generate** records only the lines that need it, and
**Mix and listen** plays the whole script on stage and prepares the MP3 and WAV files.

| Control | Effect |
|---|---|
| Takes per line | How many versions to record, so you can choose |
| Tone adherence | Higher acts more, but can sound forced |
| Polish | More steps give a cleaner sound and take longer |

## Share voices

**Export a set** creates one `.voxarium` file with the voices you choose. Whoever receives it presses **Import a set**, or drops the file on
the Voices page. Share a cloned voice only if the person agrees.

## Agents and the background service

One background process, the **service**, holds voices, queue and model. The window, the phone and the agents connect to it. It starts by
itself when something needs it, and keeps running when you close the window. After ten idle minutes it frees the graphics card and keeps
listening.

| Command | What it does |
|---|---|
| `voxarium` | Opens the window |
| `voxarium daemon` | Starts only the service |
| `voxarium status` | Says whether it is running, where, and whether it is busy |
| `voxarium stop` | Stops it, interrupting any job |
| `voxarium mcp` | MCP server on standard input and output, for agents |

The HTTP address `http://127.0.0.1:8765/mcp` answers only on this computer. If port 8765 is taken, Voxarium uses another one: the **Agents**
page and `voxarium status` show the right address.

## MCP tools

| Tool | What it does |
|---|---|
| `list_voices` | Lists saved voices, tones and languages, and says whether the model is installed |
| `generate_voices` | Creates one file per line in a folder, plus a `voices.json` index |
| `job_status` | Follows a long job |
| `get_audio` | Returns the content of a file, for agents that cannot read the disk |

`generate_voices` accepts these options:

| Option | Default | Notes |
|---|---|---|
| `lines` | required | Each line has `id` and `text`, and can have its own `voice`, `tone`, `direction`, `language`, `speed` and `pitch` |
| `folder` | Voxarium's exports folder | Absolute path |
| `voice`, `language`, `tone`, `direction` | default voice and its language | Apply to every line without its own value |
| `format` | `mp3` | Or `wav` |
| `sample_rate` | 48000 | From 16000 to 48000 |
| `attempts` | 2 | Takes to try when words come out wrong |
| `quality` | 10 | Generation steps, 4 to 50 |
| `adherence` | 2 | How closely to follow the tone, 1 to 5 |
| `loudness` | -16 | In LUFS |
| `overwrite` | `false` | Allows replacing files that Voxarium did not create |

Repeating a request regenerates only the lines that changed. New voices can be created only in the window.

## Use it from your phone

The model is too large for a phone, so the computer does the work and the phone is the remote control. Open **Phone**, turn access on, scan
the QR code and add the page to the Home Screen. Both devices must be on the same Wi-Fi.

Access is off until you turn it on. While it is on, Voxarium listens on every network interface and the connection is not encrypted, so use it
only on a network you trust. Turning it off disconnects every phone.

## Languages

Arabic, Burmese, Chinese, Danish, Dutch, English, Filipino, Finnish, French, German, Greek, Hebrew, Hindi, Indonesian, Italian, Japanese,
Khmer, Korean, Lao, Malay, Norwegian, Polish, Portuguese, Russian, Spanish, Swahili, Swedish, Thai, Turkish and Vietnamese.

Voxarium rewrites numbers, times and amounts as words only in Italian. In the other languages the model reads them.

## Files and environment variables

| System | Data folder |
|---|---|
| Windows | `%LOCALAPPDATA%\Voxarium` |
| Linux | `~/.local/share/voxarium` |
| macOS | `~/Library/Application Support/Voxarium` |

It holds voices, projects, pronunciations, tones, settings and a bin for deleted items. The models are there too, unless you chose another
folder.

| Variable | Use |
|---|---|
| `VOXARIUM_DIR` | Another data folder |
| `VOXARIUM_HF` | Another address to download the models from, such as a Hugging Face mirror |

## Update

Stop the service with `voxarium stop`, or from the **Agents** page, then replace the program. On Windows the file stays locked while the
service is running. Your data is in a separate folder and is not touched.

## Troubleshooting

| Problem | What to try |
|---|---|
| The model does not load | Close games and other models: about 10 GB of video memory must be free. Update the graphics driver |
| It is very slow, with a "no GPU" warning | Choose your graphics card in Settings, then press **Free the GPU** |
| A word is read badly | Add it to **Pronunciations** |
| A tone sounds forced | Lower **Tone adherence**, or record more takes |
| An agent does not see Voxarium | Restart the agent. If you moved the program, connect it again |

For anything else, press **Details** in the bar at the bottom while a job runs, and
[open an issue](https://github.com/Schengatto/voxarium/issues) with that text.
