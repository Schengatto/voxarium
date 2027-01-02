# Changelog

All notable changes to Voxarium are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.12.0] - 2027-01-02

### Changed

- **New lines sound more like the voice.** They always start from its sample. Until now they started from the recording of the tone, a copy made by the model, and the voice drifted away. On the page of
  the voice, **Model for this tone** brings the recording back for one tone: the delivery repeats more closely, but the voice is less alike. It is off for every tone, also where it was on.
- **The full VoxCPM2 records several lines at once**: up to eight, depending on the memory of the graphics card. On an RTX 5090 Laptop, a second of voice takes 0.8 seconds of work instead of 4.6, when the card works alone. It also uses
  numbers of half the size, where the card knows them, and so half the memory. Lines with a fixed seed, and those that continue from the sample, are still recorded one by one.
- **Fewer recordings for the same quality.** In the Studio the number of takes is now automatic: one for each line, and another only if its words come out wrong, up to three. New projects start like
  this; the ones you have keep their number, and you can still ask for more takes to choose from.
- **The graphics card does the word check too.** With the full VoxCPM2 it listens to all the takes of a group right after recording them, and the processor only writes the words. Other models are
  still checked on the processor, while the next line is being recorded; there it listens to ten seconds instead of thirty, and to all thirty only to confirm that a take is wrong.
- A take that goes on much longer than its text is stopped sooner, so the other lines of its group do not wait for it.
- A difference in spelling, such as "se n'è" for "se ne è", no longer counts as a wrong word.

### Fixed

- In Settings the window could scroll past its own end, leaving an empty area under the column on the left.

## [1.11.0] - 2027-01-01

### Added

- **Production speed**, in each output profile: Draft, Quick, As the voice. Every level shows how long a 30-second track takes on this computer, and how clean the sound is, how
  true to the voice and how many words are right, as measured with the real model. **Compare here** records the same sentence at every level with your voice, to choose by ear. For agents it is `production` in `generate_voices`.

### Changed

- The choice between mono and stereo explains why stereo is not heavier, except for WAV.

## [1.10.0] - 2026-12-31

### Added

- **Voices remember their corrections.** Say what was wrong with a recording, such as too theatrical, too fast or unlike the voice, and that voice is directed differently from then on, for that
  tone or for all of them. Notes in your own words are read by the agents that use the voice. **What it learned**, on the page of the voice, shows every correction and lets you remove it.
  Recordings that exist do not change, and a take you choose by ear for a tone settles its corrections.
- For agents: `remember_correction` and `forget_correction`, a reason in `reject_variant`, and the corrections of each voice in `list_voices` and `get_voice`.
- **Let the graphics card breathe**, in Settings, Models: pauses after each recording, and a highest temperature to wait for. It also holds for the training of instant voices, and you can change
  it while they work.

## [1.9.1] - 2026-12-31

### Fixed

- **An engine that closed while it was starting left the job hanging for ever**, also when you pressed Stop during the loading of the model. Now the job ends at once and says why.
- When a model of llama.cpp does not start, the log has the last lines it wrote.

## [1.9.0] - 2026-12-31

### Added

- **28 new characters**, from Puss in Boots to a tin robot: they are 100 now, and the choice of a character has a **Fairy tales** filter. Animals and monsters are suggested only when the name,
  the description or a cartoon style calls for them. The voices you have keep their character.

- **Show me how.** When you direct a tone, record the line as you would say it, or use a file. Voxarium measures pace, pauses and intonation, sets the controls, and sorts the takes from the
  closest to yours; the speed is brought near your pace, and holds for the whole tone. Your recording is only measured: it is neither given to the model, which would copy your voice, nor kept.

## [1.8.1] - 2026-12-31

### Added

- **How long an instant voice takes.** Each size shows its time on this computer, with the part for reading and the part for training. What was measured here is used as it is, the rest is said to
  be a guess, and it gets precise as Voxarium works.
- **Where an instant voice can be used**, before making it: websites and apps built with web technology yes, system voice and native programs no.

### Fixed

- **Stop stops at once.** The word check runs on the processor and could not be interrupted, so the job stayed there with the graphics card idle. An engine that does not answer is now closed after
  eight seconds, a training that has ended is noticed even if something keeps its output open, and stopping an instant voice also stops its next steps.
- The line that describes the graphics card is no longer shown as an error in the technical log, and is short.
- Text uses the whole width of its card, instead of breaking halfway.

## [1.8.0] - 2026-12-31

### Added

- **The queue in view.** **Queue and details**, in the bar at the bottom, lists the auditions and the lines that wait, by name. You can take out one of them, or a whole job that has not started,
  and the rest goes on. If a line was asked by an agent, the agent is told that you removed it.
- **A readable technical log**, with time, source and problems in evidence, a filter for problems only, and **Export** to a text file. It is always there: **Queue and log**, on the side.
- **Listen from any point.** When you clone a voice, press a point of the wave to listen from there. Stop and go on from where you were, also outside the part you chose.
- **Download the clean track**, for a new recording and for the sample of a voice you already have.

### Changed

- **Moving the selection no longer brings the music back.** Cleaning covered only the chosen part, and was thrown away with every change. Now it covers what is around it too, up to two minutes,
  and stays. The wave shows the clean track over the original, and you go from one to the other while listening, without losing the point.

## [1.7.1] - 2026-12-31

### Changed

- **Agents never make a file again by surprise.** A line that already has its file stays as it is, even if you have changed the voice, a tone, the model or the dictionary since. The agent is
  told, and makes it again only on request, with `regenerate`.
- The notes of a new version are shown with their titles, lists and bold text, instead of the Markdown signs.
- **The director's controls are heard more.** Each control was measured with the real VoxCPM2, almost 900 recordings, and now uses the words that moved the voice the most: energy, slower pace,
  low voice, smiling and understated acting. The page says which controls change the voice little.

## [1.7.0] - 2026-12-31

### Added

- **Clean a recording.** When you clone a voice from the microphone or a file, **Remove noise** takes away hiss, fans and traffic, and **Remove music and noise** leaves only
  the voice. You compare the two versions and choose. Voices already cloned have **Clean the sample**. It all happens on your computer; the tool for music, 67 MB, is downloaded the first time.
- **Pronunciation.** Under a line, Voxarium asks about words that are written alike and said in two ways, such as *principi* or *read*, and one tap writes the right one. It holds a
  dictionary of 126,000 English words and one of Italian stress: when the word check hears a wrong word, **Help the pronunciation** writes how it is said, and agents get that on
  their second attempt. In English you can write the sounds after a word, as in `read{R EH1 D}`; VoxCPM2 follows them.
- **Dictionaries you can change.** **Settings**, **Tones and pronunciations** now has the words and sounds of Italian, English, French, Spanish and German, 474,000 in all. You search a word,
  correct its sounds or say how to read it, or download the whole dictionary as a text file, edit it and load it back. The other 25 languages start empty, ready for your words.
- **Credits.** **Settings**, **Terms and privacy** names who had the idea of Voxarium and who contributes to it, from GitHub.
- Agents must say which reading they mean before those words are recorded, and look up the others with the new tool `check_pronunciation`.

### Changed

- **Output weighs the real file.** The size is that of a test file made again after every change, compared with the one before, instead of an estimate that ignored most settings. **Listen with
  these settings** plays that very file, and starts again by itself when you change something. Each card says whether it changes the size or only the sound.
- **You direct the tones.** The page that remakes a tone is new. You say what should change with six controls in plain words, energy, pace, acting, warmth, strength and
  intonation, with quick notes that move them, or in your own words. You choose how many takes to record, compare them with the one in use, keep one or start again from
  it, staying close to it or not. Touches to the sound are apart, and are heard at once on every take. Before, three automatic variants were always the same, and the buttons at the top only changed the sound.

## [1.6.0] - 2026-12-30

### Added

- **Tools for agents to find the right take.** An agent can now read how a voice does each tone (`get_voice`), try variants of a line and get measures of pace,
  pitch, liveliness and words (`try_variants`), change one thing at a time from a variant, keep the best as the model of a tone (`keep_variant`), put that very
  recording in the project (`export_variant`), discard one that sounds bad (`reject_variant`) and save settings (`set_voice_settings`).
- **The recording of a tone is the model for the new ones.** Before, new lines used the settings of the tone but started from the plain sample of the voice. Now they
  also follow the recording you kept, in the Studio, on the page of the voice and with agents. Each tone has a box to turn this off. Recordings already made stay as they are.
- Shared voice sets carry the recordings of the tones too.

### Changed

- The menu has a new velvet curtain and clearer text.
- On the **Voices** page the panel of a voice is new: a player, the tones as masks, and three clear actions, **Voice details**, **Shape voice** and **Discard voice**.
  **Rename** is now on the pages of the voice, next to **Discard voice**. The actions of each tone look like buttons.

## [1.5.0] - 2026-12-30

### Added

- **Instant voices, experimental.** Their sound is still being judged, and the training has not been tried on a real NVIDIA card yet. From the page of an Italian voice, Voxarium can make a light version that reads any text at once, without a graphics card. The
  big model reads up to 1,500 sentences with that voice, and a small network learns from them. It is made once, on a computer with an NVIDIA card, it
  can be paused, and it takes some hours. The result is a folder for any web app, with a script of two lines and no server. Agents copy it into a
  project with the new tool `export_instant_voice`. Every sentence carries the inaudible mark of synthetic audio, and `voice.file(text)` gives a WAV file
  with the note too.
- **Who is connected.** The **Network** page shows the devices that got through, and what to check when one does not.
- **A check on sexually explicit text.** The voice of a real person does not read it, and no voice reads it when it is about children, in the program and
  in instant voices. The AI Act asks for a technical measure against it since 2 December 2026. It works on words, so it can be wrong: see
  [the page on the rules](docs/compliance.md).

### Changed

- New [terms of use](TERMS.md) and [privacy note](PRIVACY.md), with instant voices, the check above and where to report a misuse. The program shows them again.

### Fixed

- **Phones and other computers saw nothing** when the Windows firewall kept the port of Voxarium closed, and nothing said so. The **Network** page now
  notices it, and **Allow access** opens that port, only for Voxarium and for private networks, after the confirmation of Windows.
- A device without the key sees what to do, instead of a bare refusal.

## [1.4.0] - 2026-12-30

### Added

- **Sounds bad.** A croaky, robotic or unnatural take can be banned, in the Studio and on the page of the voice. The voice remembers its settings and
  uses others for that tone, a little less theatrical and more polished, and it never makes the same recording again. The page of the voice lists the
  bans: listen to them, and lift one or all of them.
- **Takes per line** is next to the button that records. With everything recorded, the same button adds more takes to every line.

### Changed

- Every take of a line is on show, with the one in use marked. Before, they appeared only after pressing Edit.
- The page of a project names the characters who really speak in the script, under its description, and its buttons are in one row.

## [1.3.0] - 2026-12-30

### Added

- **A new Studio.** A project has a title that you can change, an optional description, and the voices you choose. Each line is built with three
  choices: who speaks, in what tone, and what they say, with a preview of that voice in that tone. Projects are listed with their cast.
- **The whole company on stage.** When you listen to a script, each character walks in for the first line and stays. Whoever speaks has the light
  and moves according to the tone, and at the end everyone bows. The characters
  on the left look to the right, and those on the right look to the left.
- **Directions as labels**, with 42 suggestions in groups (pace, strength, mood, manner, “as if…”) and room for your own words.
- **Import and export the script** as a text file. At the top it carries the rules of the format, your voices and the tones, so an AI assistant can write
  a script that Voxarium imports as it is. Any text such as `Anna (angry): Who is it?` works too, lines that did not change keep their recordings, and
  for a name without a voice you choose who acts it.
- **Rename a voice.** Projects follow, recordings stay valid, and agents that use the old name still find it.

### Changed

- In the Studio, **Download script** is now **Download audio**.
- **Clearer messages**: what happened in plain words, a button to close them, and the technical details on request, ready to copy.
- **Buttons show the work in progress**: a spinner, what is being recorded and how much is left. They stay right after changing page or reloading,
  and also when an agent asked for the work.
- **Settings are in tabs**: general, models, tones and pronunciations, terms and privacy.
- The models are in three groups: the one in use, those already downloaded, and those to download, with what each one can do.

### Fixed

- Deleting a take while the others were being recorded stopped the word check with an error about a missing file. A project whose audio file is gone now
  asks to record that line again.
- The stage could stay open over the page if you changed page while the curtain was closing.
- The list of the models did not change by itself when a download finished.
- A button to add languages appeared under models that do not need it, and did nothing.

## [1.2.0] - 2026-12-30

### Added

- **Docker image** for a server without a screen, with the models in a volume. See `docs/docker.md`.
- `voxarium server` runs without a window and answers the network at once. Whoever has its key can choose the models from the browser.
- Inside a container the suggestion of the model looks at the memory and the processors given to it, not at those of the whole computer.

### Security

- Removed `zip` 7.4.0, which has known vulnerabilities, from the list of dependencies. It was never part of the program.

## [1.1.1] - 2026-12-29

### Fixed

- After an update the open window could wait forever for the old version, when the service came back at another address. Now the service keeps its
  address, and the window follows it if it changes. Updating from an earlier version is fixed too.
- When port 8765 belongs to another program, Voxarium keeps the same port at every start, so the address given to the agents stays valid.

## [1.1.0] - 2026-12-29

### Added

- **Choose the speech model**: VoxCPM2 in two sizes, Qwen3-TTS, ZONOS3 Mini and Pocket TTS, for powerful and for small computers. On first start
  Voxarium looks at the computer and suggests one. Your voices work with all of them.
- Works well without a graphics card too, with the smaller models.
- **New models without a new version**: the list updates itself once a day, and a speech model in GGUF format can be added from its Hugging Face
  address.
- Ready-made voices, with the models that have them.
- Agents know which model is in use and whether it follows tones.
- **Windows installer**. It finds the installed version, then asks whether to upgrade or to install it again.
- When cloning a voice, choose which part of the recording to use by dragging its edges.
- **Regenerate tone**: three automatic variants to compare, or every setting of that tone in your hands. The tone keeps its settings, in the
  Studio and for agents too, and the rest of the voice does not change.
- **Delete** a voice from the Voices page, for good if you want.
- Every exported file is marked as generated by AI, with a note in the file and an inaudible watermark. A file can be checked in **Settings** or
  with `voxarium check`.
- Terms of use and privacy note, shown on first start and always in **Settings**.

### Changed

- New hand-painted masks for the twelve tones, new logo and new icon.
- The audio you create can be used for commercial purposes too, by companies included. The program still cannot be sold.
- In **Make it say anything** the words and the direction have two separate fields with a name.
- Cloning asks to confirm that you have the permission of the person speaking.

### Fixed

- **Another line** kept playing the old recording. Now it records the new line, with the same tone, settings and reading. If you edit the words by
  hand, the old recording is replaced by a button to record them.
- A title typed instead of the words of a sample made the cloned voice less accurate: now it is recognised, and the words are worked out from the
  audio.
- Downloads and updates also work behind an antivirus or a company proxy that checks the traffic with its own certificate.

## [1.0.0] - 2026-12-29

The first public release, for Windows and Linux. Extract the package and open the program: the models, 6.3 GB, are downloaded on first start.

### Added

- Invented voices from a description, and cloned voices from a file or the microphone.
- Twelve editable tones, free directions and 30 languages.
- A little theatre where one of 72 characters plays each voice, with words that light up and gestures that follow the tone.
- Two views of the audio: a trace of the performance, or its spectrum.
- **Shape the voice**: presets and sliders for timbre, pace, place and acting, with immediate preview.
- Studio for scripts with several voices.
- **Output profiles** in MP3, Opus, Ogg Vorbis, FLAC and WAV, with bitrate, channels, loudness, silences and fades, for files as one track or
  one per line.
- Word check with Whisper.
- Background service shared by the window, other devices and agents, with MCP over stdio and HTTP.
- Voice sets to share voices as a single file.
- **Network access**: one computer generates voices for the browsers and the agents of the others. Off by default.
- **Updates** from inside the program: the version is always in the menu, with a check for new ones. They are installed only when you confirm.
- Interface in English and Italian.
- Packages for Windows and Linux built by the CI, and a download page.

### Security

- The local service needs a key, so other users of the computer and other websites cannot use it.
- Agents cannot use network paths or overwrite files that Voxarium did not create.

[Unreleased]: https://github.com/Schengatto/voxarium/compare/v1.12.0...main
[1.12.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.12.0
[1.11.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.11.0
[1.10.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.10.0
[1.9.1]: https://github.com/Schengatto/voxarium/releases/tag/v1.9.1
[1.9.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.9.0
[1.8.1]: https://github.com/Schengatto/voxarium/releases/tag/v1.8.1
[1.8.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.8.0
[1.7.1]: https://github.com/Schengatto/voxarium/releases/tag/v1.7.1
[1.7.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.7.0
[1.6.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.6.0
[1.5.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.5.0
[1.4.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.4.0
[1.3.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.3.0
[1.2.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.2.0
[1.1.1]: https://github.com/Schengatto/voxarium/releases/tag/v1.1.1
[1.1.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.1.0
[1.0.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.0.0
