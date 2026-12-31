#!/usr/bin/env python3
"""Tries the real models with the built program, as a user would: download, use, speak, change model.
engines.py <program> <folder for the audio> <model> [<model>...]   The first model must have ready-made voices."""
import json, os, pathlib, subprocess, sys, tempfile, time, urllib.error, urllib.request

try:
    from faster_whisper import WhisperModel
    ear = WhisperModel("small", device="cpu", compute_type="int8")
except ImportError:
    ear = None
exe, out, models = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3:]
out.mkdir(parents=True, exist_ok=True)
home = tempfile.mkdtemp()
os.environ["VOXARIUM_DIR"] = home
LINE = "Buongiorno a tutti, oggi vi racconto una storia che comincia in un piccolo teatro di montagna."
service = subprocess.Popen([exe, "daemon"], stdout=subprocess.PIPE, text=True)
base = service.stdout.readline().split()[-1]
key = open(os.path.join(home, "access.key")).read()


def ask(path, body=None):
    r = urllib.request.Request(base + path, None if body is None else json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + key})
    try:
        return urllib.request.urlopen(r, timeout=600).read()
    except urllib.error.HTTPError as e:
        sys.exit(f"::error::{path}: {e.read().decode()[:600]}")


def api(name, **body):
    return json.loads(ask("/api/" + name, body))


def wait(errors, most=900):
    end = time.time() + most
    while True:
        s = api("stato")
        if time.time() > end:
            print(json.dumps(s)[:1500], "\n".join(api("registro")["righe"][-30:]), sep="\n")
            sys.exit("::error::still busy after %d s" % most)
        if not s["titolo"] and not s["coda"]:
            if s["n_errore"] > errors:
                print("\n".join(api("registro")["righe"][-30:]))
                sys.exit("::error::" + s["errore"])
            return s
        time.sleep(0.2)


try:
    print(json.dumps(api("models")["hardware"]))
    for i, m in enumerate(models):
        api("installa", cartella=os.path.join(home, "models"), orecchio=False, modello=m, lingue=["it"])
        t = time.time()
        while (s := api("stato")["scarico"])["fase"] not in ("fatto", "errore") or api("stato")["model"] != m:
            if s["fase"] == "errore":
                sys.exit("::error::" + s["errore"])
            time.sleep(0.5)
        print(f"{m}: downloaded {s['totali'] / 1e9:.2f} GB in {time.time() - t:.0f} s", flush=True)
        if i == 0:
            v = next(v["id"] for v in api("tutto")["modello"]["voices"] if v["language"] == "it")
            api("crea_voce", nome="Prova", pronta=v, frase="Questa è la mia voce. Parlo con calma, ma so anche sorprendere.", lingua="it", quante=1)
            wait(0)
            api("scegli_voce", nome="Prova", n=1)
        for tone in ("neutro", "allegro"):
            t = time.time()
            r = api("prova", voce="Prova", testo=LINE, tono=tone, indicazione="", lingua="it")
            s = wait(0)
            b = ask(f"/prova/{r['id']}")
            f = out / f"{i}-{m}-{tone}.wav"
            f.write_bytes(b)
            print(f"{m} {tone}: {time.time() - t:.1f} s on {s['gpu'] or 'the processor'}, {len(b) / 96000:.1f} s of voice", flush=True)
            print("\n".join("  log: " + l for l in api("registro")["righe"][-20:] if "rror" in l or "llama" in l or "ggml" in l or "ssert" in l), flush=True)
            if len(b) / 96000 > 16:
                sys.exit(f"::error::{m}: far too long for its line")
            if ear:
                print("  heard:", " ".join(x.text for x in ear.transcribe(str(f), language="it")[0]).strip(), flush=True)
finally:
    subprocess.run([exe, "stop"])
    time.sleep(2)
left = subprocess.run(["tasklist"] if os.name == "nt" else ["ps", "-A"], capture_output=True, text=True).stdout
if "llama-server" in left:
    sys.exit("::error::llama-server was left running")
