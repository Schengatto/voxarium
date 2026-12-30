#!/usr/bin/env python3
"""Makes a tiny instant voice with the built program and the real tools, as a user would: instant.py <program> <folder for the package>"""
import json, os, pathlib, subprocess, sys, tempfile, time, urllib.error, urllib.request

exe, out = sys.argv[1], pathlib.Path(sys.argv[2]).resolve()
home = tempfile.mkdtemp()
os.environ.update(VOXARIUM_DIR=home, VOXARIUM_ENGINE_STEPS="6")
service = subprocess.Popen([exe, "daemon"], stdout=subprocess.PIPE, text=True)
base = service.stdout.readline().split()[-1]
key = open(os.path.join(home, "access.key")).read()


def api(name, **body):
    r = urllib.request.Request(f"{base}/api/{name}", json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + key})
    try:
        return json.load(urllib.request.urlopen(r, timeout=600))
    except urllib.error.HTTPError as e:
        stop("::error::" + name + ": " + e.read().decode()[:800])


def stop(why):
    print("\n".join(json.load(urllib.request.urlopen(urllib.request.Request(f"{base}/api/registro", b"{}", {"Content-Type": "application/json", "Authorization": "Bearer " + key})))["righe"][-40:]))
    subprocess.run([exe, "stop"])
    sys.exit(why)


def install(m):
    api("installa", cartella=os.path.join(home, "models"), orecchio=False, modello=m, lingue=["it"])
    while (s := api("stato"))["scarico"]["fase"] != "fatto" or s["model"] != m:
        if s["scarico"]["fase"] == "errore":
            stop("::error::" + s["scarico"]["errore"])
        time.sleep(0.5)


install("zonos3-mini")
v = next(v["id"] for v in api("tutto")["modello"]["voices"] if v["language"] == "it")
api("crea_voce", nome="Prova", pronta=v, frase="Questa è la mia voce. Parlo con calma, ma so anche sorprendere.", lingua="it", quante=1)
while (s := api("stato"))["titolo"] or s["coda"]:
    time.sleep(0.2)
api("scegli_voce", nome="Prova", n=1)
install("pocket-tts")
print("card:", api("engine_card"))
api("engine_start", voce="Prova", lines=20)
start, phase = time.time(), None
while (w := api("stato")["workshop"]) and w["busy"]:
    if w["now"]["phase"] != phase:
        phase = w["now"]["phase"]
        print(f"{time.time() - start:.0f} s: {phase}", flush=True)
    time.sleep(1)
if w and w["now"]["error"]:
    stop("::error::" + w["now"]["error"] + "\n" + w["now"]["details"])
e = api("tutto")["voci"][0]["engine"]
print(f"{time.time() - start:.0f} s:", e)
if not (e["ready"] == e["step"] == 6 and e["kept"] >= 15):
    stop("::error::The instant voice is not ready")
print(api("mcp_engine", voce="Prova", cartella=str(out)))
used = sum(f.stat().st_size for f in pathlib.Path(home, "models", "instant").rglob("*") if f.is_file())
print(f"the tools take {used / 1e9:.1f} GB")
subprocess.run([exe, "stop"])
