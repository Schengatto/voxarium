# European and Italian rules

What the author considered before distributing Voxarium, last reviewed on 30 December 2026. This is a developer's own assessment, not legal
advice, and it is not a certification: nobody can promise that a program is fully in order without a lawyer who examines it.

| Rule | Does it concern Voxarium? | What was done |
|---|---|---|
| **AI Act**, Regulation (EU) 2024/1689, Article 50(2): synthetic audio must be marked in a machine-readable way | Yes. It has applied since 2 August 2026 to systems released after that date | Two marks in every exported file, the inaudible one also in what instant voices say inside other apps, and a free check. See below |
| **AI Act**, Article 50(4): tell people about deepfakes | It is a duty of whoever publishes the audio | Said in the [terms](../TERMS.md), on first start and when cloning |
| **AI Act**, Article 5(1)(ba) and (bb), added by Regulation (EU) 2026/1744: systems that can easily make sexually explicit material of a recognizable person without consent, or of a child, need technical measures against it. Sound is included | Yes, since 2 December 2026, also for free programs | Voices cloned from a person refuse sexually explicit text, and every voice refuses it when it is about children. See below |
| **AI Act**, other prohibited uses and high-risk uses | The program is not made for them | Deceptive uses are forbidden by the terms |
| **AI Act**, Article 50(1): tell people that they are talking with an AI | It can concern who puts an instant voice in an assistant or a game | Written in the package of every instant voice |
| **Law 132/2025** (Italy): Article 612-quater of the Criminal Code on falsified voices, and consent of parents under 14 | It concerns users | Explained in the terms. Cloning asks to confirm the permission, and making an instant voice from a clone asks again |
| **GDPR**, Regulation (EU) 2016/679, and the Italian Privacy Code | The author receives no personal data from the program. Whoever clones the voice of others may be a controller | Everything is local, voices can be deleted for good, and the [privacy note](../PRIVACY.md) lists every connection |
| **Cyber Resilience Act**, Regulation (EU) 2024/2847 | It concerns products supplied in the course of a commercial activity. Voxarium is free and has no business around it today | Good practice anyway: private reports of vulnerabilities, updates with checksums, weekly check of the dependencies |
| **Product liability**, Directive (EU) 2024/2853 and Legislative Decree 211/2026 | It covers software supplied in the course of a commercial activity from 9 December 2026. Voxarium is outside such an activity today, but its license is not an open source one, so it should not count on the exception for open source | The terms say what not to rely on it for |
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

Instant voices put the same watermark into every sentence before it is heard or saved. On real speech, converted to MP3 without the note, it was found in
sentences of one, two and five seconds. `voice.file(text)` also writes the note in the file. Audio played live has no file, so it carries the watermark only.

## Sexually explicit text

`voice-text/src/guard.rs` compares the text and the directions with lists of words before any model starts: from the interface, the Studio, agents, the network
and the instant voices inside other apps. It undoes the usual disguises, such as numbers in place of letters. A real person's voice is one cloned from a
recording. Swearing, medicine and ordinary words with a second meaning are let through.

It knows Italian and English best, then some words of Spanish, French, German, Portuguese, Dutch, Swedish, Polish, Turkish, Russian, Chinese, Japanese and Korean. It
does not understand meaning: it can refuse harmless text, and allusions or other languages can get past it.

## Known limits

- Under two or three seconds, or after a change of speed or pitch, the watermark may not be found. A determined person can damage it.
- The [Code of Practice](https://digital-strategy.ec.europa.eu/en/policies/code-practice-ai-generated-content) on marking, which is voluntary, asks
  for more than this: signed and time-stamped notes, signed results of the check, and, from 2 February 2027, a way for different tools to
  recognise each other's marks. Voxarium has not signed it and does not do these things yet.
- Whether a list of words is a sufficient measure under Article 5 has not been tested by anyone yet. There were no official guidelines on these new rules when this page was reviewed.
- The apps that contain an instant voice are made by others: they could take the mark or the check away. The license of the package forbids it.
- Voxarium does not check who the cloned voice belongs to: it relies on what the user confirms.
- The source is public, so someone could build a version without marks. The terms forbid passing that audio off as real.

## What would change the picture

Selling Voxarium, putting its voices in a product sold by the author, paid support, or commercial licenses could make it a commercial activity. The Cyber Resilience Act, consumer law and tax rules
would then need a new assessment, before starting.

If you find a mistake here, please [open an issue](https://github.com/Schengatto/voxarium/issues).
