# Voxarium user guide

- [Voices](#voices)
- [Models](models.md)
- [Voxarium in a container](docker.md)
- [Shape the voice](#shape-the-voice)
- [Pronunciation](#pronunciation)
- [Characters](#characters)
- [Tones and directions](#tones-and-directions)
- [Trace and spectrum](#trace-and-spectrum)
- [Studio](#studio)
- [Output tracks](#output-tracks)
- [Share voices](#share-voices)
- [Agents and the background service](#agents-and-the-background-service)
- [MCP tools](#mcp-tools)
- [Use it from the network](#use-it-from-the-network)
- [Languages](#languages)
- [Files and environment variables](#files-and-environment-variables)
- [Versions and updates](#versions-and-updates)
- [Troubleshooting](#troubleshooting)

## Voices

**Invent a voice** builds a description from a sentence: who speaks, age, timbre, language and style. **More control** lets you write the
description yourself, in English, and change the test line. Voxarium proposes several versions; the one you choose becomes the voice.

**Clone from audio** needs one person speaking, without music or noise, from a file or the microphone. The recording can be long: drag the two
edges on the waveform to choose the part to use, 10 to 20 seconds is ideal. Press a point of the wave to listen from there, and stop and go on as you like, before saving. Under **The exact words of the
sample** leave the field empty if Whisper is installed, or type what is heard: it is a transcription, not a title. Clone a voice only if the
person agrees.

With a [model](models.md) that cannot invent voices, **Invent a voice** offers its ready-made ones, if it has any. Otherwise clone a voice, or create it
with VoxCPM2 and then switch model: the voice stays.

![Choosing the part of a recording to use](images/clone.webp)

**Rename** and **Discard voice** are on the pages of each voice. A new name reaches the projects of the Studio too, nothing has to be recorded
again, and agents that use the old name still find the voice. Deleting asks first, and can also skip the bin.

### Clean the recording

Under the waveform, **Remove noise** takes away hiss, fans and traffic. **Remove music and noise** keeps only the voice, and takes longer; the first time it downloads 67 MB.

- The part you chose is cleaned first, then what is around it, up to two minutes in all: you can move the selection there without cleaning again.
- The wave shows the clean track, with the original faint behind it. **Track to use** goes from one to the other, also while listening: the one shown is used. If the voice sounds thin or
  broken after cleaning, the original is better.
- **Download the clean track** saves it as a WAV file.

For a voice that already exists, open it and press **Clean the sample**.

## Shape the voice

Open a voice and press **Shape voice**. Start from a preset or from the sliders. Everything except **Acting** is applied to the finished
recording, so you hear it immediately and can always go back; auditions, Studio and agents use the saved version.

| Control | Range | What you hear |
|---|---|---|
| Pitch | -8 to 8 semitones | A lower and larger voice, or a higher and smaller one |
| Warmth | -10 to 10 dB | Low notes: thin and dry, or full and close |
| Presence | -10 to 10 dB | The band of consonants: distant, or up front and clear |
| Brightness | -10 to 10 dB | High notes: dark and soft, or airy and crisp |
| Speed | 0.5 to 2 | Slower or faster, with the same pitch |
| Pauses between sentences | 0.3 to 2.5 | Shorter or longer silences |
| Volume | -12 to 6 dB | This voice compared with the others of a script |
| Evenness | 0 to 100 | Brings whispers and shouts closer together, as on the radio |
| Room, room size | 0 to 100 | From a dry studio to a large hall |
| Old radio | 0 to 100 | From clean to a small, crackling speaker |

**Acting** changes how the model performs, so it needs a new recording: press **Record a test**.

| Control | Range | Effect |
|---|---|---|
| Direction | free text | Added to every line of this voice, such as "slight smile, never in a hurry" |
| Tone adherence | 1 to 5 | How closely to follow directions. High values can sound forced |
| Polish | 4 to 50 steps | Fewer than 10 steps are faster and less accurate. More take longer, and measured the same |
| Maximum likeness to the sample | on or off | Also copies the way the sample speaks. Only for lines without a tone or direction |
| Seed | number | The same number gives the same performance again |

![Shape the voice, second part: place and acting](images/shape2.webp)

### One tone at a time

In the page of a voice, every tone has a card:

- **Another line** records a different line with the same tone, settings and reading, then plays it. You can also type your own words: a button to
  record them takes the place of the old recording.
- **Direct** opens the director's desk for that tone:
  1. Say what should change. **Quick notes** and the six controls, energy, pace, acting, warmth, strength and intonation, tell the actor in plain words; add your own if you like.
     Pace, energy and a low voice come out well; warmth, a varied intonation and a loud voice change little, so record more takes and start again from the closest one.
     **Show me how** does it with your voice: press **Record how you would say it** and read the line. Voxarium measures pace, pauses and intonation, sets those controls, and
     sorts the takes from the closest to yours. It also brings the speed near your pace. What it cannot take from you are the finer shades of a feeling: choose the takes by ear.
     Your recording is only measured. It is not given to the model, which would copy your voice, and it is not kept.
  2. Choose how many takes to record and press **Record**. The sentence above the button says what the actor will hear.
  3. Listen to the takes next to the one in use. **Keep this one** makes it the recording of the tone. **Start from this** brings back its notes, so that you can go one step
     further; with **Stay close to the starting take** the next ones resemble it.
  4. **Touches to the sound**, below the takes, change pitch, colour, speed and place without recording again.

New lines in a tone use its settings and start from the sample of the voice, so that the voice stays alike. Its recording is there for you to listen to.
Turn on **Model for this tone** to start from that recording instead: the delivery repeats more closely, but the voice is less alike, because the recording is itself
a copy made by the model. It works for lines in the same language.

A tone with its own settings says so on its card, and uses them in the Studio and for agents too. It no longer follows changes to the voice, until
you press **Use the settings of the voice**.

![The director's desk: what should change, and the takes to compare](images/tone.webp)

## Characters

The **Voices** page is a little theatre: choose a voice and its character walks on stage and performs. If the voice has auditions, you can
also choose the tone, and the gestures change with it.

Every voice has one of 100 characters. Voxarium picks it from the age, sex, timbre, style and name of the voice, or from the pitch of the
recording for a cloned voice. Click the portrait to change it: only the look changes, never the sound.

## Tones and directions

A tone is a short direction in English that the model follows. Only VoxCPM2 follows them: the other [models](models.md) read
naturally but ignore tones, and the page says so. There are twelve, and you can edit them or add more in **Settings**. In the
Studio you can add an extra direction to a single line, such as "tired but amused, slow".

## Pronunciation

- Under a line, Voxarium asks about words that are written alike and said in two ways, such as *principi* in Italian. One tap writes the right one in the text.
- In Italian, a written accent moves the stress: `prìncipi`, `princìpi`. The model follows it most of the times, not always: listen.
- In English, write the sounds after the word, in the symbols of the [CMU dictionary](http://www.speech.cs.cmu.edu/cgi-bin/cmudict): `read{R EH1 D}`. VoxCPM2 follows them, and nobody
  sees them on stage or in the files. The other models read the plain word.
- When the word check finds a wrong word, **Help the pronunciation** next to the take writes how it is said and records again.
- Names and acronyms that come back often go in **Settings**, **Tones and pronunciations**.

### Dictionaries

**Settings**, **Tones and pronunciations**, **Dictionaries** holds the sounds of 77,900 Italian words, 125,900 English, 85,500 French, 132,200 Spanish and 52,600 German. The other
languages Voxarium speaks start empty, and take your words in the same way.

- **One word**: search for it, correct **Sounds** or write **Read as** in ordinary letters, and save. **As it was** brings back the original.
- **Many words**: **Download the file**, change it in a text editor or a spreadsheet, and **Load the edited file**. It has three columns separated by tabs: word, sounds, read as. A file with only
  your lines works too, and if a line is wrong nothing changes and Voxarium says which one.
- What you change is always used, in the Studio and by agents. The other words help only when one comes out wrong.

What the models do with the sounds depends on the language:

| Language | Sounds | What reaches the model |
|---|---|---|
| English | CMU symbols | The sounds themselves, which VoxCPM2 reads |
| Italian | IPA | The stress, as a written accent |
| French, Spanish, German | IPA | Letters that sound like it: no model here reads phonetic symbols in these languages |
| The others | A note for you | Only **Read as** |

Lines spoken with an instant voice do not use your changes.

## Trace and spectrum

A switch at the top of the pages changes how recordings are drawn. The **trace** follows the performance: the line rises with the pitch of the
voice and thickens with its strength. The **spectrum** shows all the frequencies, low ones at the bottom, and is useful to see what the controls
of **Shape voice** do.

![The spectrum of a voice](images/spectrum.webp)

## Studio

1. **New project** asks for a title, a description if you want one, and who acts: tap the voices, and listen to them there. You can change all of it
   later with **Edit title and voices**.
2. Inside the project, each line is three choices: **who speaks**, **in what tone**, **what they say**. Listen to the voice in that tone before
   deciding. If that sample does not exist yet, Voxarium records it. Press Enter to add the line and go on with the next one: in a dialogue
   the speakers alternate by themselves.
3. Choose how many **Takes per line** you want. **Record** makes the lines that need it, and every take appears under its line: listen, and press
   **Use** on the best one. **Sounds bad** discards a croaky, robotic or unnatural take and bans its settings. **Listen to it all** plays the script on stage: the characters walk in one by one, stay, and move according to the tone of the line. Then choose an output profile and download one track,
   or one file per line with their `voices.json`.

**Edit** opens a line again, with all its takes to compare, extra directions for the actor, language, speed, pitch, volume and pause. A line that
changed after its recording says so.

**Extra directions** are labels: open the field and choose from the suggestions, such as tired, smiling or as if telling a secret, or type your own
and press Enter. The same field is on the page of each voice.

### Ban what sounds bad

**Sounds bad** does more than delete. The voice remembers the settings of that take and stops using them for that tone: the next takes have a little less
tone adherence and more polish, so they are slightly less theatrical and take slightly longer. The other tones do not change. **Undo** is right there, and
**Banned takes** on the page of the voice lists them all, to listen again or to lift the ban. Up to 200 bans are kept for each voice.

### Voices that remember

A voice learns from its corrections, so that you do not have to repeat them. After **Sounds bad**, say what was wrong:

| Reason | What changes from the next recordings on |
|---|---|
| Croaky or robotic | Those settings are avoided for that tone |
| Too theatrical, too flat | More natural, or more expressive |
| Too fast, too slow | Slower, or faster, also when the tone already asked for it |
| Not like the voice | Closer to the sample, with less acting |
| Wrong words | Nothing in the acting: use **Help the pronunciation** or the pronunciations |

**What it learned**, on the page of the voice, lists the corrections. There you can add one, for one tone or for all, and write notes in your own words, such as "say the names of places calmly".
Voxarium does not interpret the notes: the agents that direct the voice read them and follow those that fit. Agents add corrections too, when you correct them, and the list says so.

Some rules keep the memory from doing harm: what is already recorded never changes; what a single line asks for counts more than the corrections; opposite corrections cancel out, and more than
three of a kind do not push further; when you choose by ear a take for a tone, its earlier corrections are considered settled. The memory stays on your computer and is not part of the voices you share.

### Write the script elsewhere, or let an AI assistant write it

**Export script** gives a text file. The lines at the top that start with `#` explain the format and list your voices and tones, so:

1. Export the script, even an empty one, and give it to an AI assistant with your idea: *“Write a two-minute dialogue about a haunted inn”*.
2. In the project, **Import script** and paste the answer, or choose the file.
3. Voxarium shows how many lines each voice has. For a name that is not one of your voices, choose who acts it.
4. Replace the script or add the lines at the end. Lines that did not change keep their recordings.

```text
# Lines that start with # are instructions.
Title: The Old Inn

Grandma Rose: Good morning everyone.
Captain Barnaby (angry): Who knocked at the door?
Lily (whispered) [scared, slow] {pause 1.5}: Don't open it.
```

Only the name and the text are required. In square brackets go the directions, in curly brackets `pause`, `speed`, `pitch`, `volume` and `language`.


![The Studio with a three-voice script](images/studio.webp)

![The characters of a script on stage together](images/company.webp)

## The queue and the log

While something is being recorded, **Queue and details** in the bar at the bottom shows what waits: auditions, lines of the Studio and lines asked by agents. **Remove** takes one out, and the rest
goes on; what is being recorded right now can only be stopped. **Stop all** stops it and empties the queue.

Next to it is the technical log. **Problems only** hides the rest, and **Export** saves it as a text file to send to whoever helps you. It can hold names of voices and folders of your computer:
read it before you share it. The log is kept in memory and starts again with the service.

## Instant voices

A recording made by the big model acts, but it needs a good computer and some seconds. An **instant voice** is a light copy of one voice that reads any text as
soon as it gets it, on any computer and inside web apps. Use it when the texts change while the app runs, and the Studio for lines that must be acted.

1. Open the page of an Italian voice and find **Instant voice**. Choose how many sentences it learns from and press **Make the instant voice**.
2. Voxarium downloads the tools the first time (about 4 GB), reads the sentences with the voice, then trains. You need an NVIDIA card with 8 GB and
   about 12 GB of free space. Each size shows how long it takes on your computer: a guess at first, then measured while Voxarium works. **Pause** whenever you want: it goes on from where it was, also after a restart.
3. The first version can be tried after 1,000 steps, while the training goes on. Write something and press **Read now**.
4. **Download for your app** gives a folder of about 50 MB. Put it among the public files of a web app:

```js
import { loadVoice } from './voice/voxarium-voice.js';

const voice = await loadVoice();
button.onclick = () => voice.speak('Ciao!');
```

It works in recent browsers on Windows, Mac, Linux and phones, and in programs built with web technology, such as Electron, Tauri or Capacitor. It does not become a voice of the system, and
screen readers do not see it. For native programs and game engines use audio files.

The README in the folder lists every option. An agent connected to Voxarium does all of this if you ask it to put the instant voice in your app.

This feature is experimental: its sound is still being judged, and the training has not been tried on a real NVIDIA card yet.

An instant voice speaks one language, Italian for now, and has one tone, the neutral one of the voice it learned from.

### Production speed

Each output profile, in **Output**, says how much work goes into a recording. The size of the file does not change.

| Level | What it does |
|---|---|
| Draft | 4 steps, one take for each line, and the words are not checked |
| Quick | 6 steps at most |
| As the voice | The polish chosen for each voice and tone. 10 steps, unless you changed it. This is the usual one |

What fewer steps cost, measured with VoxCPM2 on ten recordings for each of two voices (a woman and a man), on a processor:

| Steps | Time, against 10 steps | Words wrong | Likeness to the sample (0-1) | Overall sound (DNSMOS, 1-5) |
|---|---|---|---|---|
| 4 | 69-78% | 14.4% and 0.7% | 0.75 and 0.86 | 2.68 and 3.06 |
| 6 | 79-85% | 3.8% and 0.0% | 0.84 and 0.89 | 3.12 and 3.19 |
| 10 | 100% | 0.0% and 0.7% | 0.87 and 0.89 | 3.18 and 3.28 |
| 18 | 133-144% | 0.0% and 0.0% | 0.87 and 0.88 | 3.17 and 3.29 |
| 32 | 182-223% | 0.9% and 0.0% | 0.88 and 0.88 | 3.13 and 3.29 |

So fewer steps save less time than one would think, because part of the work does not depend on them, and more than 10 steps gave nothing that could be measured. In the Studio, recording one take
for each line instead of two saves much more: it halves the time, and costs only the choice between the two.

The time shown is for a 30-second track, with the model already loaded. It is measured on your computer while it works; until a level has been used here it is worked out from the others, and
says "about". **Compare here** records one sentence at every level with the same reading, so you hear the difference and get the real times. Recordings that exist do not change. Steps matter only
for VoxCPM2: the other models always work at the same speed, and Pocket TTS and Zonos are the quickest choice on a slow computer. A number of steps chosen in a project, or by an agent, comes first.

### Spare the graphics card

Long jobs can keep the card hot for hours. In **Settings**, **Models**, **Let the graphics card breathe** has two controls, also useful together:

- **Pauses between recordings**: short ones take half of the time the card has worked, long ones as much. The work takes one and a half times, or twice, as long.
- **Wait when the card is too hot**: above the temperature you choose, the work waits until the card is 7 degrees cooler, for ten minutes at most. The temperature can be read on NVIDIA cards,
  and on AMD ones on Linux.

They hold for every recording and for the training of instant voices, and you can change them while the work goes on. The pauses come between one recording and the next, not inside one.

## Output tracks

The size on the page is that of a real file: Voxarium makes the sample of the voice you choose again after every change, weighs it and compares it with the one before. **Listen with these
settings** plays that same file. Format, bitrate, bit depth, sample rate and channels change the size; silences change it a little; loudness, peak and fades change only the sound.

An output profile says how files are written. **Output** has eight to start from, and you can change them or add your own. The Studio and the
agents use the default one unless you choose another.

| Profile | Format | For |
|---|---|---|
| Everywhere | MP3, 96 kbit/s | Anything, old devices included |
| Light app | Opus, 32 kbit/s | Mobile and web apps: small, with full quality for speech |
| Smallest | Opus, 14 kbit/s | Many lines in very little space |
| Game engine | Ogg Vorbis, 72 kbit/s | Unity, Godot, Unreal |
| Archive | FLAC, 24 bit | Lossless, about half the size of WAV or less |
| Studio master | WAV, 24 bit | Editing in an audio program |
| TV and radio | WAV, stereo, -23 LUFS | Broadcast loudness |
| Phone menu | WAV, 8 kHz | Telephone systems |

For each profile you choose format, bitrate and whether it varies, sample rate from 8 to 48 kHz, mono or stereo, bit depth, loudness in LUFS,
highest peak, silence before and after, and fades. **Listen and weigh** encodes a real line and shows its size.

MP3, Opus, Vorbis, FLAC and WAV can all be used without paying royalties. Opus and Vorbis files share the Ogg container; Safari plays Opus in
recent versions only, so choose MP3 if you must support old Apple devices.

## Share voices

**Export a set** creates one `.voxarium` file with the voices you choose. Whoever receives it presses **Import a set**, or drops the file on
the Voices page. Share a cloned voice only if the person agrees.

## Agents and the background service

One background process, the **service**, holds voices, queue and model. The window, the other devices and the agents connect to it. It starts by
itself when something needs it, and keeps running when you close the window. After ten idle minutes it frees the graphics card and keeps
listening.

| Command | What it does |
|---|---|
| `voxarium` | Opens the window |
| `voxarium daemon` | Starts only the service |
| `voxarium status` | Says whether it is running, where, and whether it is busy |
| `voxarium stop` | Stops it, interrupting any job |
| `voxarium mcp` | MCP server on standard input and output, for agents |
| `voxarium mcp --server <address>` | The same, with the voices of another computer. The key goes in `VOXARIUM_KEY` |
| `voxarium link` | Prints a link that opens the interface in a browser, once |
| `voxarium network [on\|off]` | Shows or changes network access |
| `voxarium update` | Installs the latest version |
| `voxarium check <file>` | Tells whether an audio file was made with Voxarium |
| `voxarium --version` | Prints version and commit |

The HTTP address `http://127.0.0.1:8765/mcp` answers only on this computer, and only with the header shown in **Agents**. If port 8765 is taken, Voxarium uses another one: the **Agents**
page and `voxarium status` show the right address.

## MCP tools

| Tool | What it does |
|---|---|
| `list_voices` | Lists saved voices, tones, output profiles and languages, and says which model is in use and whether it follows tones |
| `generate_voices` | Creates one file per line in a folder, plus a `voices.json` index |
| `job_status` | Follows a long job |
| `check_pronunciation` | How to write ambiguous, rare or misread words so that they are said right, in Italian and English |
| `get_voice` | Settings of a voice, tone by tone, with what each setting does |
| `try_variants` | Up to 6 readings of a short text with different settings, each one measured: pace, pitch, liveliness, right words. `from` starts from an earlier variant |
| `keep_variant` | Keeps a variant for a tone: the new lines use its settings |
| `export_variant` | Puts that very recording in the project |
| `remember_correction` | Saves in the memory of a voice what the user corrected |
| `forget_correction` | Removes a correction |
| `reject_variant` | Discards a variant that sounds bad, and keeps the voice away from its settings |
| `set_voice_settings` | Saves settings for a voice or one of its tones |
| `export_instant_voice` | Copies an instant voice into a folder of an app, with the instructions to use it |
| `get_audio` | Returns the content of a file, for agents that cannot read the disk |

`generate_voices` accepts these options:

| Option | Default | Notes |
|---|---|---|
| `lines` | required | Each line has `id` and `text`, and can have its own `voice`, `tone`, `direction`, `language`, `speed` and `pitch` |
| `folder` | Voxarium's exports folder | Absolute path |
| `voice`, `language`, `tone`, `direction` | default voice and its language | Apply to every line without its own value |
| `output` | default profile | Name of an output profile. The options below change it for this request |
| `format` | from the profile | `mp3`, `opus`, `ogg`, `flac` or `wav` |
| `bitrate` | from the profile | In kbit/s. For speech: Opus 24-32, Ogg 64-80, MP3 64-96 |
| `channels` | from the profile | 1 or 2 |
| `sample_rate` | from the profile | From 8000 to 48000 |
| `silence_before`, `silence_after` | from the profile | In seconds |
| `attempts` | 2 | Takes to try when words come out wrong |
| `quality` | from the voice | Generation steps, 4 to 50 |
| `adherence` | from the voice | How closely to follow the tone, 1 to 5 |
| `loudness` | from the profile | In LUFS |
| `overwrite` | `false` | Allows replacing files that Voxarium did not create |

Every tone uses the settings you chose for it on the page of the voice; an agent changes them only by passing its own.

Repeating a request makes only the lines that the agent changed. Files that exist stay as they are even if you have since changed the voice, a tone, the model or the
dictionary: they come back marked as `kept`, and the agent makes them again only with `regenerate`: true. New voices can be created only in the window.

## Use it from the network

One computer generates the voices and the others use them. The server needs the graphics card and the models; the other devices need only a
browser.

### On the server

Open **Network** and press **Turn on**. On a machine without a screen:

```sh
voxarium network on
```

It prints the link for browsers and the commands for agents. Open the link from another device to download the models and create voices: the
download is started from the browser too.

To keep it running on Linux without anyone logged in, create `~/.config/systemd/user/voxarium.service`:

```ini
[Unit]
Description=Voxarium

[Service]
ExecStart=%h/voxarium/voxarium daemon
Restart=on-failure

[Install]
WantedBy=default.target
```

```sh
voxarium stop
systemctl --user enable --now voxarium
loginctl enable-linger
```

On Windows use **Start it with the computer** in **Agents**, and press **Allow access** in **Network** if Voxarium says that the
Windows firewall is closed. On other systems the firewall must let the other devices reach port 8766. Give the server a fixed address in your router, or the links will change.

For a server without a screen there is a [Docker image](docker.md), or the command `voxarium server`.

A mini PC without a graphics card is a good server with ZONOS3 Mini or Pocket TTS. For the tones of VoxCPM2 it needs about 5.5 GB of video memory, or
shared memory that Vulkan can use, or a lot of patience.

### On the other devices

| Device | How |
|---|---|
| PC | Open the link in a browser. The device remembers the key |
| iPhone and iPad | Scan the code, then **Share**, **Add to Home Screen** |
| Android | Scan the code, then add the page to the Home screen |
| Agent, with Voxarium installed on that PC | `claude mcp add --scope user voxarium --env VOXARIUM_KEY=<key> -- voxarium mcp --server http://<server>:8766` |
| Agent, with nothing installed | `claude mcp add --scope user --transport http voxarium http://<server>:8766/mcp --header "Authorization: Bearer <key>"` |

In the first case the files are copied into the folder the agent asks for, with the same protections as on the server itself. In the second the
agent receives an address for each file and downloads it. The server keeps a copy in `esportazioni/network`, in its data folder.

From the network you can work with voices, scripts and audio. Updates, settings of the computer, folders and the service itself can be
changed only on the server. Browsers allow the microphone only on encrypted pages, so to clone a voice from another device upload a file.

### Keep it safe

- Whoever has the link can use your voices. Turning access off and on again creates a new key and disconnects everyone.
- Voxarium answers only to private addresses: home and office networks, and VPNs such as Tailscale or WireGuard. Do not forward port 8766 on
  your router. To reach the server from outside, use a VPN.
- The connection is not encrypted. On a network with people you do not trust, use a VPN or a reverse proxy with HTTPS.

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

It holds voices, projects, pronunciations, tones, settings, the access key and a bin for deleted items. Keep it private. The models are there too, unless you chose another
folder.

| Variable | Use |
|---|---|
| `VOXARIUM_DIR` | Another data folder |
| `VOXARIUM_KEY` | Key of the server used by `voxarium mcp --server`. With `voxarium server`, the key to use instead of a random one |
| `VOXARIUM_ADDRESS` | With `voxarium server`, the address and port written in the link and in the instructions for the agents |
| `VOXARIUM_HF` | Another address to download the models from, such as a Hugging Face mirror |

## Versions and updates

Voxarium follows [Semantic Versioning](https://semver.org/). The version is always at the bottom of the menu, with
**Check for updates** under it. **Settings**, **General** and `voxarium --version` also show the commit it was built from, and the
[changelog](../CHANGELOG.md) lists what changed.

Once a day the service asks GitHub whether there is a newer version, and who contributes to the project, for the credits. GitHub sees your address, as with any site you visit, and nothing about your
voices is sent. Turn the check off in **Settings** if you prefer.

A new version is never installed on its own. When one is available a button appears under the menu: it shows what changed, then downloads the
package, compares it with its published SHA-256, tries the new program and replaces the old one. The service restarts by itself. If any step
fails, the version you have stays in place. `voxarium update` does the same from a terminal.

- Voices, projects, settings and connected agents stay as they are. Data saved by a newer version is never opened by an older one.
- Beta versions, such as 1.2.0-beta.1, are published on GitHub but never offered automatically.
- The Windows installer can be used to update too: it finds the installed version and asks before replacing it.
- If the folder of the program is read-only, or on macOS, download the new package and replace the program yourself, after `voxarium stop`.

## Troubleshooting

| Problem | What to try |
|---|---|
| The model does not load | Close games and other models to free video memory, update the graphics driver, or choose a smaller model in **Settings** |
| All tones sound the same | The model in use does not follow tones: choose VoxCPM2 in **Settings**, **Models** |
| A model does not speak a language | Each model has its own languages, written in **Settings**, **Models**. Pocket TTS needs one more file for each |
| It is very slow, with a "no GPU" warning | Choose your graphics card in Settings, then press **Free the GPU** |
| A word is read badly | Add it to **Pronunciations** |
| A tone sounds forced | Lower **Tone adherence**, or record more takes |
| An agent does not see Voxarium | Restart the agent. If you moved the program, connect it again |
| The page says 403 | Open Voxarium from its icon, or use the link printed by `voxarium link` |
| Another device cannot connect | Open **Network** on the server. On Windows press **Allow access** if it appears. Check that both are on the same network, not on a guest one, with mobile data and VPN off |
| "The server refused the key" | Network access was turned off and on: copy the new command from **Network** |

For anything else, press **Queue and log** on the side, and
[open an issue](https://github.com/Schengatto/voxarium/issues) with that text.
