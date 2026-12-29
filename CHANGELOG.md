# Changelog

All notable changes to Voxarium are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

Everything that will be part of 1.0.0, the first public release:

### Added

- Invented voices from a description, and cloned voices from a file or the microphone.
- Twelve editable tones, free directions and 30 languages.
- 72 characters that perform on stage when you try a voice.
- **Shape the voice**: presets and sliders for timbre, pace, place and acting, with immediate preview.
- Studio for scripts with several voices.
- **Output profiles** in MP3, Opus, Ogg Vorbis, FLAC and WAV, with bitrate, channels, loudness, silences and fades, for files as one track or
  one per line.
- Word check with Whisper.
- Background service shared by the window, other devices and agents, with MCP over stdio and HTTP.
- Voice sets to share voices as a single file.
- **Network access**: one computer generates voices for the browsers and the agents of the others. Off by default.
- **Updates** from inside the program, with checksum and automatic restart, only when you confirm.
- Interface in English and Italian.
- Packages for Windows and Linux built by the CI, and a download page.

### Changed

- The license is now PolyForm Noncommercial 1.0.0.

### Security

- The local service needs a key, so other users of the computer and other websites cannot use it.
- Content Security Policy, protection from framing and stricter checks on where a request comes from.
- Agents cannot use network paths or overwrite a `voices.json` made by something else.
- Dependencies are compared with the RustSec advisories in the CI, and `zip` is updated to a version without known vulnerabilities.

[Unreleased]: https://github.com/Schengatto/voxarium/commits/main
