#!/usr/bin/env python3
"""Makes a real instant voice on a machine without a graphics card, to see how it sounds.
voice_engine.py teach <voxarium> <say> <data> <count>    recordings of an invented voice, ready for training
voice_engine.py judge <say> <data> <engine.onnx>... <out>   words understood, likeness and speed"""
import json, os, pathlib, subprocess, sys, tempfile, time, urllib.request, wave

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[2]
LINES = (ROOT / "voice-text/data/it-lines.txt").read_text(encoding="utf-8").splitlines()
CONFIG = json.load(open("base.json"))
MAP = CONFIG["phoneme_id_map"]


def sounds(say, lines):
    return subprocess.run([say], input="\n".join(lines), capture_output=True, text=True, check=True, encoding="utf-8").stdout.rstrip("\n").split("\n")


def ids(s):
    out = [MAP["^"][0], MAP["_"][0]]
    for c in s:
        if c in MAP:
            out += [MAP[c][0], MAP["_"][0]]
        else:
            print("no symbol for", repr(c))
    return out + [MAP["$"][0]]


def teach(exe, say, data, count):
    data = pathlib.Path(data)
    data.mkdir(parents=True, exist_ok=True)
    home = tempfile.mkdtemp()
    os.environ["VOXARIUM_DIR"] = home
    service = subprocess.Popen([exe, "daemon"], stdout=subprocess.PIPE, text=True)
    base = service.stdout.readline().split()[-1]
    key = open(os.path.join(home, "access.key")).read()

    def ask(path, body=None):
        r = urllib.request.Request(base + path, None if body is None else json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + key})
        return urllib.request.urlopen(r, timeout=600).read()

    def api(name, **body):
        return json.loads(ask("/api/" + name, body))

    def wait():
        while (s := api("stato"))["titolo"] or s["coda"]:
            time.sleep(0.05)
        if s["n_errore"]:
            sys.exit("::error::" + s["errore"])

    def install(m):
        api("installa", cartella=os.path.join(home, "models"), orecchio=False, modello=m, lingue=["it"])
        while (s := api("stato"))["scarico"]["fase"] != "fatto" or s["model"] != m:
            if s["scarico"]["fase"] == "errore":
                sys.exit("::error::" + s["scarico"]["errore"])
            time.sleep(0.5)

    install("zonos3-mini")
    voices = [v for v in api("tutto")["modello"]["voices"] if v["language"] == "it"]
    print(voices)
    v = next((v for v in voices if v["sex"] == "M"), voices[0])
    api("crea_voce", nome="Maestro", pronta=v["id"], frase="Questa è la mia voce. Parlo con calma, ma so anche sorprendere chi mi ascolta.", lingua="it", quante=1)
    wait()
    api("scegli_voce", nome="Maestro", n=1)
    install("pocket-tts")
    lines, said, start, seconds = LINES[: int(count)], sounds(say, LINES[: int(count)]), time.time(), 0
    with open(data / "lines.jsonl", "w") as f:
        for n, (text, s) in enumerate(zip(lines, said)):
            r = api("prova", voce="Maestro", testo=text, tono="neutro", indicazione="", lingua="it")
            wait()
            (data / "in.wav").write_bytes(ask(f"/prova/{r['id']}"))
            name = f"{n:04}.wav"
            quiet = "silenceremove=start_periods=1:start_silence=0.05:start_threshold=-45dB"
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", data / "in.wav", "-af", f"{quiet},areverse,{quiet},areverse,volume=-2dB", "-ar", "22050", "-ac", "1", "-c:a", "pcm_s16le", data / name], check=True)
            with wave.open(str(data / name)) as w:
                length = w.getnframes() / 22050
            # Words left out or repeated show in the time a line takes.
            pace = len(text) / max(length, 0.01)
            if not 7 < pace < 26:
                print("discarded:", round(pace, 1), text)
                continue
            seconds += length
            f.write(json.dumps({"file": name, "ids": ids(s), "text": text}, ensure_ascii=False) + "\n")
            if n % 50 == 0:
                print(n, f"{time.time() - start:.0f} s, {seconds / 60:.1f} minutes of speech", flush=True)
    (data / "in.wav").unlink()
    subprocess.run([exe, "stop"])


TESTS = ["Buongiorno, sono la voce della tua applicazione.", "Hai tre nuovi messaggi e una chiamata persa.", "La temperatura di oggi arriva a ventidue gradi, con qualche nuvola nel pomeriggio.",
         "Vuoi che continui a leggere?", "Attenzione, la porta è rimasta aperta!", "Il treno per Verona parte dal binario quattro tra dieci minuti.", "C'era una volta un mulino, in fondo alla valle, dove viveva un vecchio mugnaio.",
         "Non ho capito, puoi ripetere per favore?", "Ho aggiunto il latte e le uova alla lista della spesa.", "Domani mattina alle nove hai un appuntamento dal medico.", "Perfetto, ho salvato tutte le modifiche.",
         "La ricetta richiede duecento grammi di farina, un pizzico di sale e mezzo bicchiere d'acqua."]


def judge(say, data, *rest):
    import onnxruntime
    from faster_whisper import WhisperModel
    from resemblyzer import VoiceEncoder, preprocess_wav
    engines, out = rest[:-1], pathlib.Path(rest[-1])
    out.mkdir(exist_ok=True)
    ear, who = WhisperModel("small", device="cpu", compute_type="int8"), VoiceEncoder("cpu", verbose=False)
    teacher = sorted(pathlib.Path(data).glob("*.wav"))[:12]
    norm = lambda s: "".join(c for c in s.lower().replace("è", "e").replace("é", "e") if c.isalnum())  # noqa: E731
    like = np.mean([who.embed_utterance(preprocess_wav(str(p))) for p in teacher], axis=0)

    def distance(a, b):
        d = list(range(len(b) + 1))
        for i, x in enumerate(a):
            p, d[0] = d[0], i + 1
            for j, y in enumerate(b):
                p, d[j + 1] = d[j + 1], min(d[j + 1] + 1, d[j] + 1, p + (x != y))
        return d[-1]

    own = float(np.mean([like @ who.embed_utterance(preprocess_wav(str(p))) / np.linalg.norm(like) for p in teacher]))
    print(f"teacher against itself: likeness {own:.3f}")
    for e in engines:
        options = onnxruntime.SessionOptions()
        options.intra_op_num_threads = 2
        net = onnxruntime.InferenceSession(e, options, providers=["CPUExecutionProvider"])
        wrong = total = spent = spoken = 0
        score = []
        name = pathlib.Path(e).parent.name
        for n, (text, s) in enumerate(zip(TESTS, sounds(say, TESTS))):
            x = np.array([ids(s)], dtype=np.int64)
            t = time.time()
            y = net.run(None, {"ids": x, "lengths": np.array([x.shape[1]]), "scales": np.array([0.5, 1.0, 0.6], np.float32)})[0][0]
            spent, spoken = spent + time.time() - t, spoken + len(y) / 22050
            p = out / f"{name}-{n:02}.wav"
            with wave.open(str(p), "w") as w:
                w.setnchannels(1), w.setsampwidth(2), w.setframerate(22050)
                w.writeframes((np.clip(y / max(0.01, np.abs(y).max()) * 0.8, -1, 1) * 32767).astype("<i2").tobytes())
            heard = " ".join(q.text for q in ear.transcribe(str(p), language="it")[0])
            wrong, total = wrong + distance(norm(text), norm(heard)), total + len(norm(text))
            score.append(float(like @ who.embed_utterance(preprocess_wav(str(p))) / np.linalg.norm(like)))
            print(f"  {heard.strip()}")
        print(f"{name}: letters misheard {100 * wrong / total:.1f}%, likeness {np.mean(score):.3f}, {spoken:.0f} s of speech in {spent:.1f} s", flush=True)


{"teach": teach, "judge": judge}[sys.argv[1]](*sys.argv[2:])
