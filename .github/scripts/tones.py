#!/usr/bin/env python3
"""With the real VoxCPM2: does the recording of a tone guide the next ones, and are written accents and English phonemes followed?
tones.py <voxarium> <out> [tones|dials]"""
import base64, io, json, os, pathlib, subprocess, sys, tempfile, time, urllib.error, urllib.request

import numpy as np

exe, out, what = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3] if len(sys.argv) > 3 else "tones"
out.mkdir(exist_ok=True)
home = tempfile.mkdtemp()
os.environ["VOXARIUM_DIR"] = home
service = subprocess.Popen([exe, "daemon"], stdout=subprocess.PIPE, text=True)
base = service.stdout.readline().split()[-1]
key = open(os.path.join(home, "access.key")).read()


def ask(path, body=None):
    r = urllib.request.Request(base + path, None if body is None else json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + key})
    try:
        return urllib.request.urlopen(r, timeout=900).read()
    except urllib.error.HTTPError as e:
        sys.exit(f"::error::{path}: {e.read().decode()[:500]}")


def api(name, **b):
    return json.loads(ask("/api/" + name, b))


def wait():
    while (s := api("stato"))["titolo"] or s["coda"]:
        time.sleep(0.2)
    if s["n_errore"]:
        print("\n".join(api("registro")["righe"][-20:]))
        sys.exit("::error::" + s["errore"])


def say(name, text, tone="neutro", lang="it"):
    t = time.time()
    r = api("prova", voce="Anna", testo=text, tono=tone, indicazione="", lingua=lang)
    wait()
    p = out / f"{name}.wav"
    p.write_bytes(ask(f"/prova/{r['id']}"))
    print(f"{name} {time.time() - t:.0f} s", flush=True)
    return p


api("installa", cartella=home + "/models", orecchio=False, modello="voxcpm2", lingue=["it"])
while (s := api("stato"))["scarico"]["fase"] != "fatto" or s["model"] != "voxcpm2":
    if s["scarico"]["fase"] == "errore":
        sys.exit("::error::" + s["scarico"]["errore"])
    time.sleep(1)
api("crea_voce", nome="Anna", descrizione="Italian woman in her thirties, clear warm voice", frase="Questa è la mia voce. Parlo con calma, ma so anche sorprendere chi mi ascolta.", lingua="it", quante=1)
wait()
api("scegli_voce", nome="Anna", n=1)

import librosa
from faster_whisper import WhisperModel
from resemblyzer import VoiceEncoder, preprocess_wav
who, ear = VoiceEncoder("cpu", verbose=False), WhisperModel("small", device="cpu", compute_type="int8")
norm = lambda s: "".join(c for c in s.lower() if c.isalnum())  # noqa: E731


def heard(p, lang):
    return " ".join(s.text for s in ear.transcribe(librosa.load(str(p), sr=16000)[0], language=lang)[0]).strip()


def features(p, text):
    y, r = librosa.load(str(p), sr=16000)
    f, v, _ = librosa.pyin(y, fmin=70, fmax=500, sr=r)
    f = 12 * np.log2(f[~np.isnan(f)] / 100) if (~np.isnan(f)).sum() > 5 else np.array([0.0])
    e = librosa.feature.rms(y=y)[0]
    e = 20 * np.log10(e[e > e.max() / 60])
    c = librosa.feature.spectral_centroid(y=y, sr=r)[0]
    return np.array([np.median(f), np.std(f), np.std(e), np.log(len(text) / (len(y) / r)) * 6, np.log(np.median(c)) * 6, 6 * float(np.mean(v))])


voice = who.embed_utterance(preprocess_wav(str(next(pathlib.Path(home).rglob("riferimento.wav")))))

if what == "dials":
    # Does every control of the director's desk move the voice, and in the right direction?
    DIALS = {"energy": ["very calm and low energy", "calmer", "more energetic", "very energetic and driven"], "pace": ["very slow pace with long pauses", "slower pace", "faster pace", "very fast pace"],
             "acting": ["understated and spontaneous", "natural delivery", "more expressive", "theatrical and dramatic"], "warmth": ["cold and distant", "more detached", "warmer and smiling", "very warm and affectionate"],
             "force": ["whispering", "in a low voice", "full and clear voice", "loud projected voice"], "melody": ["monotone", "even intonation", "varied pitch", "singsong with a very wide pitch range"]}
    PUSH = [-0.8, -0.4, 0.4, 0.9]
    TEXTS = ["Non pensavo che saresti arrivato proprio questa sera.", "Il treno parte tra dieci minuti dal secondo binario, e io non ho ancora fatto il biglietto."]

    def shot(direction, adherence, text, tone="neutro"):
        r = api("prova", voce="Anna", testo=text, tono=tone, indicazione="", lingua="it", tuning={"direction": direction, "adherence": adherence, "steps": 10})
        wait()
        p = out / "shot.wav"
        p.write_bytes(ask(f"/prova/{r['id']}"))
        f = features(p, text)
        y, sr = librosa.load(str(p), sr=16000)
        return [100 * 2 ** (f[0] / 12), f[1], f[2], float(np.exp(f[3] / 6)), float(np.exp(f[4] / 6)), f[5] / 6, float(who.embed_utterance(preprocess_wav(str(p))) @ voice), float(norm(heard(p, "it")) == norm(text))]

    def show(name, rows):
        m = np.mean(rows, axis=0)
        print(f"RESULT {name:42} pitch {m[0]:4.0f} Hz, moves {m[1]:.1f} st, level {m[2]:.1f} dB, pace {m[3]:.1f}/s, bright {m[4]:4.0f}, voiced {m[5]:.2f}, like {m[6]:.2f}, words {m[7]:.0%}", flush=True)

    for tone in ("neutro", "allegro"):
        show(tone + " as it is", [shot("", 2.0, t, tone) for t in TEXTS for _ in range(3)])
        for name, steps in DIALS.items():
            for d, a in zip(steps, PUSH):
                show(f"{tone} {name}: {d}", [shot(d, 2.0 + (a if name == "acting" else 0), t, tone) for t in TEXTS for _ in range(2)])
    subprocess.run([exe, "stop"])
    sys.exit()
LINES = ["Non pensavo che saresti arrivato proprio questa sera.", "Il treno parte tra dieci minuti dal secondo binario.", "Quella porta è rimasta aperta per tutta la notte."]
AUDITIONS = {"arrabbiato": "Basta! Te l'ho detto cento volte e non mi ascolti mai!", "triste": "Se n'è andato senza neanche salutarmi, e la casa adesso è vuota.", "sussurrato": "Fai piano, i bambini si sono appena addormentati.", "allegro": "Che bella giornata! Usciamo tutti insieme a fare una passeggiata!"}
total = {True: [], False: []}
for tone, text in AUDITIONS.items():
    api("provino", voce="Anna", lingua="it", righe=[{"tono": tone, "testo": text, "seed": None}])
    wait()
    k = next(k for k, p in next(v for v in api("tutto")["voci"])["provini"].items() if p["tono"] == tone)
    a = out / f"{tone}-audition.wav"
    a.write_bytes(ask(f"/voce/Anna/p_{k}"))
    goal = features(a, text)
    style = who.embed_utterance(preprocess_wav(str(a)))
    for on in (False, True):
        api("guide_tone", voce="Anna", tono=tone, on=on)
        rows = []
        for n, t in enumerate(LINES):
            p = say(f"{tone}-{'guided' if on else 'before'}-{n}", t, tone)
            e, h = who.embed_utterance(preprocess_wav(str(p))), heard(p, "it")
            rows.append([np.linalg.norm(features(p, t) - goal), style @ e, voice @ e, norm(h) == norm(t)])
        m = np.mean(np.array(rows, float), axis=0)
        total[on].append(m)
        print(f"RESULT {tone} {'guided' if on else 'before'}: distance from the audition {m[0]:.2f}, like the audition {m[1]:.3f}, like the voice {m[2]:.3f}, right words {m[3]:.0%}", flush=True)
for on, r in total.items():
    m = np.mean(r, axis=0)
    print(f"RESULT all {'guided' if on else 'before'}: distance {m[0]:.2f}, like the audition {m[1]:.3f}, like the voice {m[2]:.3f}, right words {m[3]:.0%}")

# Accents: the same sentence with the stress written on one syllable or on the other. How loud and long is the first vowel against the second?
import torch, torchaudio
bundle = torchaudio.pipelines.MMS_FA
model, chars = bundle.get_model(), bundle.get_dict()


def stress(p, text, word, one, two):
    import unicodedata
    flat = lambda s: "".join(c for c in unicodedata.normalize("NFD", s.lower()) if c in chars and c.isalpha())  # noqa: E731
    y, r = librosa.load(str(p), sr=16000)
    with torch.inference_mode():
        em = model(torch.tensor(y)[None])[0]
    t = flat(text)
    path, score = torchaudio.functional.forced_align(em, torch.tensor([[chars[c] for c in t]]), blank=0)
    spans = torchaudio.functional.merge_tokens(path[0], score[0].exp())
    at, step = t.index(flat(word)), len(y) / em.shape[1]
    def weight(i):  # noqa: E306
        a, b = spans[at + i].start, spans[at + i + 1].start
        z = y[int(a * step):int(b * step) + 1]
        return 10 * np.log10(np.sum(z ** 2) + 1e-9)
    return weight(one) - weight(two)


for plain, first, second, sentence, one, two in [("ancora", "àncora", "ancòra", "Guarda bene, qui c'è scritto {} due volte.", 0, 3), ("principi", "prìncipi", "princìpi", "Il libro parla dei {} di una volta.", 2, 5),
                                                  ("subito", "sùbito", "subìto", "Il danno {} ieri è grave.", 1, 3), ("capitano", "càpitano", "capitàno", "Le cose {} per caso.", 1, 3)]:
    for w in (plain, first, second):
        v = [stress(say(f"accent-{plain}-{'plain' if w == plain else 'first' if w == first else 'second'}-{n}", sentence.format(w)), sentence.format(w), w, one, two) for n in range(3)]
        print(f"RESULT accent {w}: first minus second vowel {np.mean(v):+.1f} dB {[round(float(x), 1) for x in v]}", flush=True)

for name, text in {"plain": "My friend Siobhan lives in Worcestershire.", "phonemes": "My friend {SH AH0 V AO1 N} lives in {W UH1 S T ER0 SH ER0}.", "swapped": "My favorite word is {B AH0 N AE1 N AH0}.",
                   "one": "I said {HH AH0 L OW1} to the {T IY1 CH ER0}.", "record": "I want to {R IH0 K AO1 R D} a new {R EH1 K ER0 D}."}.items():
    for n in range(2):
        print(f"RESULT english {name}: {text} -> {heard(say(f'english-{name}-{n}', text, lang='en'), 'en')}", flush=True)
subprocess.run([exe, "stop"])
for p in sorted(out.glob("*.wav")):
    if p.name.endswith(("audition.wav", "before-0.wav", "guided-0.wav")) or "first-0" in p.name or "second-0" in p.name or "phonemes-0" in p.name:
        b = subprocess.run(["ffmpeg", "-v", "error", "-i", p, "-ac", "1", "-c:a", "libopus", "-b:a", "24k", "-f", "ogg", "-"], capture_output=True, check=True).stdout
        print(f"AUDIO {p.stem} {base64.b64encode(b).decode()}")
