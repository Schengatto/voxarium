#!/usr/bin/env python3
"""Can a person show a tone with their own voice? Measured with the real VoxCPM2.
Voice A is the voice of the user's project. B, another speaker, plays the user who records how a line should sound. Three ways to pass that on to A:
  words   what Voxarium does today: the tone in words, nothing from the recording
  prompt  the recording of B is the start of the speech that the model goes on with, and A is the reference for the timbre (full model only)
  chosen  six takes of A saying the same line with the words: the closest to B becomes the recording that guides the next lines (any model)
  first   the same with the first take, without choosing
guide.py <tone> <out>"""
import pathlib, sys, time

import numpy as np

TONES = {"angry": "furious, shouting, tense", "whisper": "whispering softly, very close", "sad": "very sad, slow, almost crying, with long pauses", "excited": "extremely excited, fast, bursting with joy"}
tone, out = sys.argv[1], pathlib.Path(sys.argv[2])
out.mkdir(exist_ok=True)
SAME = "Non ci posso credere, sei tornato davvero dopo tutto questo tempo."
NEXT = ["Quella porta è rimasta aperta per tutta la notte.", "Il treno parte tra dieci minuti, e io non ho ancora fatto il biglietto.", "Ho trovato una lettera nel cassetto, ma non c'era scritto da chi arrivava."]

import librosa, soundfile, torch
from resemblyzer import VoiceEncoder, preprocess_wav
from faster_whisper import WhisperModel
from voxcpm import VoxCPM

torch.manual_seed(3)
model = VoxCPM.from_pretrained("openbmb/VoxCPM2", load_denoiser=False, optimize=False, device="cpu")
who, ear, n = VoiceEncoder("cpu", verbose=False), WhisperModel("small", device="cpu", compute_type="int8"), 0


def say(name, text, **k):
    t = time.time()
    y = model.generate(text=text, cfg_value=2.0, inference_timesteps=10, retry_badcase_max_times=1, **k)
    p = out / f"{name}.wav"
    soundfile.write(p, y, model.tts_model.sample_rate)
    print(f"{name} {len(y) / model.tts_model.sample_rate:.1f} s of voice in {time.time() - t:.0f} s", flush=True)
    return p


def features(p, text):
    y, r = librosa.load(str(p), sr=16000)
    y = librosa.effects.trim(y, top_db=35)[0]
    f, _, _ = librosa.pyin(y, fmin=60, fmax=600, sr=r)
    voiced = float(np.mean(~np.isnan(f)))
    f = 12 * np.log2(f[~np.isnan(f)] / 100) if (~np.isnan(f)).sum() > 5 else np.array([0.0])
    e = librosa.feature.rms(y=y)[0]
    e = 20 * np.log10(e[e > e.max() / 60])
    c = librosa.feature.spectral_centroid(y=y, sr=r)[0]
    return np.array([np.median(f), np.std(f), np.std(e), 12 * np.log2(len(text) / (len(y) / r)), 12 * np.log2(np.median(c)), voiced])


SCALE = np.array([3, 1.5, 2.5, 4, 5, 0.15])
norm = lambda s: "".join(c for c in s.lower() if c.isalnum())  # noqa: E731
like = lambda p, v: float(who.embed_utterance(preprocess_wav(str(p))) @ v)  # noqa: E731
FIRST = "Questa è la mia voce. Parlo con calma, ma so anche sorprendere chi mi ascolta."
a = say("a", f"(Italian woman in her thirties, clear warm voice){FIRST}")
b = say("b", f"(Italian man in his fifties, deep rough voice){FIRST}")
va, vb = (who.embed_utterance(preprocess_wav(str(x))) for x in (a, b))
plain = {"a": np.mean([features(say(f"a-plain{i}", t, reference_wav_path=str(a)), t) for i, t in enumerate(NEXT)], 0), "b": np.mean([features(say(f"b-plain{i}", t, reference_wav_path=str(b)), t) for i, t in enumerate(NEXT)], 0)}
print(f"BASE likeness of A to itself {np.mean([like(out / f'a-plain{i}.wav', va) for i in range(3)]):.2f}, of A to B {float(va @ vb):.2f}", flush=True)
guide = say("guide", f"({TONES[tone]}){SAME}", reference_wav_path=str(b))
# How far each performance is from the neutral way of its own speaker: that is what must pass from B to A.
wanted = features(guide, SAME) - plain["b"]
far = lambda p, t: float(np.linalg.norm((features(p, t) - plain["a"] - wanted) / SCALE))  # noqa: E731
print("GUIDE  ", np.round(wanted, 2), flush=True)


def result(name, make):
    rows = []
    for i, t in enumerate(NEXT):
        for k in range(2):
            p = make(f"{name}-{i}{k}", t)
            words = "".join(s.text for s in ear.transcribe(librosa.load(str(p), sr=16000)[0], language="it")[0])
            rows.append([far(p, t), like(p, va), like(p, vb), float(norm(words) == norm(t))])
    m = np.mean(rows, 0)
    print(f"RESULT {tone:8} {name:7} distance from the guide {m[0]:.2f} (± {np.std([r[0] for r in rows]):.2f}), like A {m[1]:.2f}, like B {m[2]:.2f}, words {m[3]:.0%}", flush=True)


print(f"RESULT {tone:8} {'neutral':7} distance from the guide {np.mean([far(out / f'a-plain{i}.wav', t) for i, t in enumerate(NEXT)]):.2f}", flush=True)
result("words", lambda n, t: say(n, f"({TONES[tone]}){t}", reference_wav_path=str(a)))
result("prompt", lambda n, t: say(n, t, reference_wav_path=str(a), prompt_wav_path=str(guide), prompt_text=SAME))
takes = sorted(((far(p, SAME), i, p) for i, p in enumerate(say(f"take{i}", f"({TONES[tone]}){SAME}", reference_wav_path=str(a)) for i in range(6))))
print("TAKES  ", [round(x[0], 2) for x in takes], flush=True)
result("chosen", lambda n, t: say(n, f"({TONES[tone]}){t}", reference_wav_path=str(takes[0][2])))
result("first", lambda n, t: say(n, f"({TONES[tone]}){t}", reference_wav_path=str(out / "take0.wav")))
