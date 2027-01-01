#!/usr/bin/env python3
"""Prints what can be heard in each recording of the speed test."""
import pathlib, sys
from faster_whisper import WhisperModel

ear = WhisperModel("small", device="cpu", compute_type="int8")
for p in sorted(pathlib.Path(sys.argv[1]).glob("*.wav")):
    print("heard", p.stem, "|", "".join(s.text for s in ear.transcribe(str(p), language="it")[0]).strip(), flush=True)
