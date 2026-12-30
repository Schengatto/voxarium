# Third-party notices

Voxarium includes or downloads the work of others. These components keep their own licenses, which the
[license of Voxarium](LICENSE) does not change or restrict.

## Models, downloaded when you choose them

| Model | Author | License |
|---|---|---|
| [VoxCPM2](https://huggingface.co/openbmb/VoxCPM2) | OpenBMB | Apache-2.0 |
| [Qwen3-TTS 1.7B](https://huggingface.co/Qwen/Qwen3-TTS-12Hz-1.7B-Base) | Alibaba Qwen | Apache-2.0 |
| [ZONOS3 Mini](https://huggingface.co/Zyphra/ZONOS3-Mini) | Zyphra | Apache-2.0 |
| [Pocket TTS](https://huggingface.co/kyutai/pocket-tts) | Kyutai | [CC-BY-4.0](https://creativecommons.org/licenses/by/4.0/) |
| [Whisper large-v3-turbo](https://huggingface.co/openai/whisper-large-v3-turbo) | OpenAI | MIT |

The files in GGUF format are conversions published by [ggml-org](https://huggingface.co/ggml-org). Models added to the list later show their license in
**Settings**, and those that you add yourself have the license written on their page.

## Engine, downloaded with the first model that needs it

[llama.cpp](https://github.com/ggml-org/llama.cpp), under the MIT license, as published by its authors and without changes. Its license is in the package.

## Instant voices

| Component | Author | License | Where |
|---|---|---|---|
| [Piper](https://github.com/rhasspy/piper), network and losses | Michael Hansen | [MIT](engine/vits/LICENSE) | `engine/vits/`, changed so that nothing has to be compiled |
| [it_IT-serena](https://huggingface.co/committa/it_IT-serena-checkpoint), the voice training starts from | committa | [CC-BY-4.0](https://creativecommons.org/licenses/by/4.0/) | Downloaded. Every instant voice derives from it |
| Italian pronunciations, from Wiktionary through [WikiPron](https://github.com/CUNY-CL/wikipron) | Contributors to Wiktionary | [CC-BY-SA-4.0](https://creativecommons.org/licenses/by-sa/4.0/) | `voice-text/data/it.txt` and `it-verbs.txt`, changed in form |
| Sentences of [Common Voice](https://github.com/common-voice/common-voice) | Contributors to Common Voice | CC0 | `voice-text/data/it-lines.txt` |
| [ONNX Runtime Web](https://github.com/microsoft/onnxruntime) | Microsoft | MIT | Downloaded, and copied into the package of each voice |
| [uv](https://github.com/astral-sh/uv), [Python](https://www.python.org), [PyTorch](https://pytorch.org), [NumPy](https://numpy.org), [ONNX](https://onnx.ai) | Their authors | MIT or Apache-2.0, PSF, BSD-3-Clause, BSD-3-Clause, Apache-2.0 | Downloaded, for training only |

## Cleaning recordings and pronunciation

| Component | Author | License | Where |
|---|---|---|---|
| [DeepFilterNet3](https://github.com/Rikorose/DeepFilterNet), through [deep-filter-rt](https://crates.io/crates/deep-filter-rt) | Hendrik Schröter and contributors | MIT or Apache-2.0 | Inside the program |
| Kim Vocal 2, distributed with [Ultimate Vocal Remover](https://github.com/Anjok07/ultimatevocalremovergui) | Kimberley Jensen | [MIT](https://github.com/KimberleyJensen/Mel-Band-Roformer-Vocal-Model/issues/18) | Downloaded when music is removed for the first time |
| Italian, French, Spanish and German dictionaries, from Wiktionary through [WikiPron](https://github.com/CUNY-CL/wikipron) | Contributors to Wiktionary | [CC-BY-SA-4.0](https://creativecommons.org/licenses/by-sa/4.0/) | `risorse/ipa.zip`, one pronunciation for each word and fewer symbols; built by `voice-text/ipa.py` |
| [CMU Pronouncing Dictionary](https://github.com/cmusphinx/cmudict) | Carnegie Mellon University | BSD, with its text in the archive | `risorse/cmudict.zip`, without the alternative readings |

## Modified libraries, in `vendor/`

| Library | License | What was changed |
|---|---|---|
| [voxcpm-rs](https://crates.io/crates/voxcpm-rs) 0.5.0 | [Apache-2.0](vendor/voxcpm-rs/LICENSE) | Decoder context when continuing from a sample, and a step counter for the progress bar |
| [burn-store](https://crates.io/crates/burn-store) 0.20.1 | [MIT](vendor/burn-store/LICENSE-MIT) or [Apache-2.0](vendor/burn-store/LICENSE-APACHE) | A few lines, for compatibility with newer versions of `zip` |

## LAME

MP3 files are written with [LAME](https://lame.sourceforge.io), under the GNU Library General Public License, through the
[mp3lame-sys](https://crates.io/crates/mp3lame-sys) crate. LAME is linked statically. To use a modified LAME, build Voxarium from this
repository with your own version of that crate. The text of the license is in every package.

## Other audio encoders

| Library | License | Used for |
|---|---|---|
| [libopus](https://opus-codec.org), translated to Rust in [unsafe-libopus](https://crates.io/crates/unsafe-libopus) | BSD-3-Clause | Opus |
| [libvorbis](https://xiph.org/vorbis/) with aoTuV, through [vorbis_rs](https://crates.io/crates/vorbis_rs) | BSD-3-Clause | Ogg Vorbis |
| [ogg](https://crates.io/crates/ogg) | BSD-3-Clause | Ogg container |
| [flacenc](https://crates.io/crates/flacenc) | Apache-2.0 | FLAC |

## Fonts, in `ui/`

All under the SIL Open Font License 1.1.

| Font | License |
|---|---|
| Bricolage Grotesque | [text](ui/LICENSE-Bricolage.txt) |
| Literata | [text](ui/LICENSE-Literata.txt) |
| Cinzel | [text](ui/LICENSE-Cinzel.txt) |

## Rust libraries

The CI collects the licenses of every other library in the programs into `licenses/THIRD-PARTY.txt`, inside each package. It fails if a
library has a license that is not listed in [about.toml](about.toml).

## Code of Conduct

[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) is adapted from the Contributor Covenant 2.1, under CC BY 4.0.
