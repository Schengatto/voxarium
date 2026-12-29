# Speech models

Voxarium does not depend on one model. Your voices are samples and settings, so they work with every model that can clone a voice: changing the
model changes how they act, not who they are.

## The list

| Model | Download | Memory | Good for | Tones | Invents voices | License |
|---|---|---|---|---|---|---|
| Pocket TTS | 0.2 GB per language, French 0.7 GB | 0.8 GB | Old or small computers | No | No | CC-BY-4.0 |
| ZONOS3 Mini | 2.0 GB | 2.5 GB | Computers without a graphics card | No | Ready-made voices | Apache-2.0 |
| Qwen3-TTS 1.7B | 2.5 GB | 5 GB | Natural reading of a cloned voice | No | No | Apache-2.0 |
| VoxCPM2 | 3.6 GB | 5.5 GB | Acting, characters, stories | Yes | Yes | Apache-2.0 |
| VoxCPM2 full | 4.7 GB | 10 GB, on the graphics card | The maximum likeness to the sample | Yes | Yes | Apache-2.0 |

On first start Voxarium looks at the processor, the memory and the graphics card, says how each model would run, and suggests one. The choice is
yours. Nothing about your computer is sent anywhere. Later, use **Settings**, **Models** to download others, switch and remove them.

The memory is an estimate, and it is what the suggestion is based on. A model can also be shared between the graphics card and the processor,
only more slowly.

## New models without a new version

The list is a file, [models/catalog.json](../models/catalog.json), not code. With the daily check for updates, or with **Look for new models**,
every copy of Voxarium reads the latest one from this repository. An entry says which files to download, with their exact revision and SHA-256,
what the model can do, and how to ask it for a line. When a model needs a newer engine, the list names it and it is downloaded with the model.

You do not have to wait for the list either: **Add a model from Hugging Face** accepts the address of any speech model in GGUF format that has its
`mmproj` file and works with [llama.cpp](https://github.com/ggml-org/llama.cpp). Nobody has tried it with Voxarium, so check its license and its
quality yourself. If its family needs an engine newer than the one in the list, it will not start until the list is updated.

### What a list cannot do

A list comes from the internet, so it is treated as data that could be wrong:

- the engine can only come from the releases of `ggml-org/llama.cpp`, and must match its SHA-256;
- models can only come from Hugging Face, only as `.gguf`, and must match their SHA-256;
- names cannot leave the folder of the models, and an entry that is not understood is ignored without hiding the others;
- a list in a format made for a later Voxarium is ignored, and the one already there keeps working.

## Add a model to the list

1. Add the entry to `models/catalog.json`, following the others. In `request`, these words are replaced: `{text}`, `{directed}` (the text with the
   direction in front), `{direction}`, `{language}`, `{voice}`, `{reference_text}`, `{seed}`, `{adherence}`, `{steps}`. The sample is sent when
   `clone` is true. Empty values are left out.
2. Raise `serial`: programs only accept a list with a higher number.
3. Run `.github/scripts/models.py --fix`, which writes sizes and sums from the source. Without `--fix` it only checks, and lists the speech models
   and the engine versions that came out since.
4. Run `.github/scripts/engines.py target/release/voxarium /tmp/audio zonos3-mini your-model`, and listen to the result.

The workflow **Models** does the check every week.

## How they run

VoxCPM2 full runs in the engine inside Voxarium. The others run in `llama-server`, from llama.cpp, which Voxarium downloads with the first model
that needs it, 35 MB. It uses the graphics card through Vulkan, or the processor. It listens only on this computer, on a port and with a key that
change every time, and it ends together with the engine process.
