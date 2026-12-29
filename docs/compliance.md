# European and Italian rules

What the author considered before distributing Voxarium, last reviewed on 29 December 2026. This is a developer's own assessment, not legal
advice, and it is not a certification.

| Rule | Does it concern Voxarium? | What was done |
|---|---|---|
| **AI Act**, Regulation (EU) 2024/1689, Article 50(2): synthetic audio must be marked in a machine-readable way | Yes. It has applied since 2 August 2026 to systems released after that date | Two marks in every exported file, and a free check. See below |
| **AI Act**, Article 50(4): tell people about deepfakes | It is a duty of whoever publishes the audio | Said in the [terms](../TERMS.md), on first start and when cloning |
| **AI Act**, prohibited and high-risk uses | The program is not made for them | Deceptive uses are forbidden by the terms |
| **Law 132/2025** (Italy): Article 612-quater of the Criminal Code on falsified voices, and consent of parents under 14 | It concerns users | Explained in the terms. Cloning asks to confirm the permission |
| **GDPR**, Regulation (EU) 2016/679, and the Italian Privacy Code | The author receives no personal data from the program. Whoever clones the voice of others may be a controller | Everything is local, voices can be deleted for good, and the [privacy note](../PRIVACY.md) lists every connection |
| **Cyber Resilience Act**, Regulation (EU) 2024/2847 | It concerns products supplied in the course of a commercial activity. Voxarium is free and has no business around it today | Good practice anyway: private reports of vulnerabilities, updates with checksums, weekly check of the dependencies |
| **ePrivacy**: consent for cookies and identifiers | The website has no cookies. The program stores on the device only what it needs to work | Nothing to ask |
| **Copyright**: licenses of models and libraries | Yes | [Third-party notices](../THIRD_PARTY_NOTICES.md), and the full texts in every package |

## How the audio is marked

1. **A note in the file**: a comment, `AI_GENERATED=true`, and the IPTC source type `trainedAlgorithmicMedia`, in the standard tags of MP3, Opus,
   Ogg Vorbis, FLAC and WAV. The `voices.json` index says it too. A program that rewrites the tags can lose it.
2. **An inaudible watermark in the sound**. It moves the level of small areas of the spectrum by about 1.5 dB, following a fixed pattern. It holds
   no information about you: only that the audio was made with Voxarium.

On real recordings between 4 and 9 seconds long, the watermark was found in all eight standard profiles, including Opus at 14 kbit/s and WAV for
telephones, after encoding and decoding. No unmarked audio was mistaken for marked audio in 160 trials. The tests in `src/watermark.rs` and
`src/output.rs` repeat these measurements.

`voxarium check <file>` and **Settings**, **Check an audio file**, look for both marks. The file is examined on your computer and not kept.

## Known limits

- Under two or three seconds, or after a change of speed or pitch, the watermark may not be found. A determined person can damage it.
- The [Code of Practice](https://digital-strategy.ec.europa.eu/en/policies/code-practice-ai-generated-content) on marking, which is voluntary, asks
  for more than this: signed and time-stamped notes, signed results of the check, and, from 2 February 2027, a way for different tools to
  recognise each other's marks. Voxarium has not signed it and does not do these things yet.
- The source is public, so someone could build a version without marks. The terms forbid passing that audio off as real.

## What would change the picture

Selling Voxarium, paid support, or commercial licenses could make it a commercial activity. The Cyber Resilience Act, consumer law and tax rules
would then need a new assessment, before starting.

If you find a mistake here, please [open an issue](https://github.com/Schengatto/voxarium/issues).
