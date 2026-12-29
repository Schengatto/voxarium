# Changelog

All notable changes to Voxarium are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Fixed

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

[Unreleased]: https://github.com/Schengatto/voxarium/compare/v1.0.0...main
[1.0.0]: https://github.com/Schengatto/voxarium/releases/tag/v1.0.0
