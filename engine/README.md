# Instant voices

`train.py` teaches a small engine to speak like a voice of Voxarium. The big model of Voxarium reads 1,500 sentences with the chosen voice, and
the engine learns from those recordings. The result is one ONNX file of about 60 MB that speaks as soon as it gets the text, without a graphics
card, also inside a browser.

- The network and the losses in `vits/` come from [Piper](https://github.com/rhasspy/piper) by Michael Hansen, MIT license, see `vits/LICENSE`.
  The alignment search and the spectrograms are rewritten so that nothing has to be compiled.
- Training starts from [it_IT-serena](https://huggingface.co/committa/it_IT-serena-checkpoint) by committa, CC BY 4.0, trained on
  `committa/serena-synthetic-it-28h`.
- The sentences are in `voice-text/data/it-lines.txt`, chosen from the Italian sentences of
  [Common Voice](https://github.com/common-voice/common-voice) (CC0).
- The pronunciations in `voice-text/data/it.txt` and `it-verbs.txt` derive from Wiktionary through
  [WikiPron](https://github.com/CUNY-CL/wikipron), and keep its CC BY-SA 4.0 license.
