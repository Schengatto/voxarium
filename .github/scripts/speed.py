#!/usr/bin/env python3
"""What fewer steps cost, measured with the real VoxCPM2: time, words, likeness to the sample, cleanliness of the sound.
speed.py <woman|man> <out>"""
import pathlib, sys, time

import numpy as np
import librosa, soundfile, torch
from faster_whisper import WhisperModel
from resemblyzer import VoiceEncoder, preprocess_wav
from speechmos import dnsmos
from voxcpm import VoxCPM

who_is, out = sys.argv[1], pathlib.Path(sys.argv[2])
out.mkdir(exist_ok=True)
VOICE = {"woman": "Italian woman in her thirties, clear warm voice", "man": "Italian man in his fifties, deep rough voice"}[who_is]
LINES = [("", "Quella porta è rimasta aperta per tutta la notte."), ("", "Il treno parte tra dieci minuti, e io non ho ancora fatto il biglietto."), ("cheerful and bright, audibly smiling", "Ho trovato una lettera nel cassetto, e indovina da chi arrivava!"),
         ("sad and melancholic, low energy, slow", "Non so se tornerà mai più, ma io lo aspetto lo stesso."), ("narrator telling a story", "C'era una volta, in fondo al bosco, una casa con le finestre sempre accese.")]
model = VoxCPM.from_pretrained("openbmb/VoxCPM2", load_denoiser=False, optimize=False, device="cpu")
who, ear = VoiceEncoder("cpu", verbose=False), WhisperModel("small", device="cpu", compute_type="int8")


def say(name, text, steps, cfg=2.0, seed=5, **k):
    torch.manual_seed(seed)
    t = time.time()
    y = model.generate(text=text, cfg_value=cfg, inference_timesteps=steps, retry_badcase_max_times=1, **k)
    t = time.time() - t
    p = out / f"{name}.wav"
    soundfile.write(p, y, model.tts_model.sample_rate)
    return p, len(y) / model.tts_model.sample_rate, t


def distance(a, b):
    d = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        p, d[0] = d[0], i
        for j, y in enumerate(b, 1):
            p, d[j] = d[j], min(d[j] + 1, d[j - 1] + 1, p + (x != y))
    return d[-1] / max(1, len(a))


words = lambda s: "".join(c if c.isalnum() else " " for c in s.lower()).split()  # noqa: E731
sample, _, _ = say("sample", f"({VOICE})Questa è la mia voce. Parlo con calma, ma so anche sorprendere chi mi ascolta.", 32)
v = who.embed_utterance(preprocess_wav(str(sample)))
for steps, cfg in ((10, 2.0), (4, 2.0), (6, 2.0), (18, 2.0), (32, 2.0), (10, 1.0), (3, 2.0)):
    rows = []
    for i, (tone, text) in enumerate(LINES):
        for seed in (5, 6):
            p, s, t = say(f"{steps}-{cfg}-{i}-{seed}", (f"({tone})" if tone else "") + text, steps, cfg, seed, reference_wav_path=str(sample))
            y = librosa.load(str(p), sr=16000)[0]
            heard = "".join(x.text for x in ear.transcribe(y, language="it")[0])
            m = dnsmos.run(np.clip(y, -1, 1), sr=16000)
            rows.append([t / s, distance(words(text), words(heard)), float(who.embed_utterance(preprocess_wav(str(p))) @ v), m["sig_mos"], m["bak_mos"], m["ovrl_mos"], s])
    r, e = np.mean(rows, 0), np.std(rows, 0)
    print(f"RESULT {who_is:5} steps {steps:2} cfg {cfg}: {r[0]:.2f} s of work per second, words wrong {r[1]:.1%}, like the sample {r[2]:.3f} (± {e[2]:.3f}), signal {r[3]:.2f}, noise {r[4]:.2f}, overall {r[5]:.2f} (± {e[5]:.2f}), {r[6]:.1f} s each", flush=True)
