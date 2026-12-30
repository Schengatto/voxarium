#!/usr/bin/env python3
"""Tries the image as its owner would: limits, key, a real model, a voice, restart and stop. docker.py <image>"""
import json, subprocess, sys, time, urllib.error, urllib.request

image, name, url = sys.argv[1], "voxarium-test", "http://localhost:8766"


def docker(*a, check=True):
    r = subprocess.run(["docker", *a], stdout=subprocess.PIPE, stderr=subprocess.STDOUT if a[0] == "logs" else subprocess.PIPE, text=True)
    if check and r.returncode:
        sys.exit(f"::error::docker {' '.join(a)}: {r.stderr}")
    return r.stdout.strip()


def start():
    docker("run", "-d", "--name", name, "-p", "8766:8766", "-v", "voxarium-test:/data", "--memory", "4g", "--cpus", "2", "--read-only", "--tmpfs", "/tmp",
           "--cap-drop", "ALL", "--security-opt", "no-new-privileges:true", image)
    for _ in range(60):
        if docker("inspect", "-f", "{{.State.Health.Status}}", name) == "healthy":
            return json.loads(docker("exec", name, "voxarium", "network"))
        time.sleep(1)
    sys.exit("::error::not healthy: " + docker("logs", name))


def ask(path, body=None, key=""):
    r = urllib.request.Request(url + path, None if body is None else json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + key})
    try:
        return urllib.request.urlopen(r, timeout=60).read()
    except urllib.error.HTTPError as e:
        return e.code


def expect(what, ok):
    print(("ok: " if ok else "::error::") + what, flush=True)
    if not ok:
        print(docker("logs", name))
        sys.exit(1)


def wait(done):
    for _ in range(600):
        s = json.loads(ask("/api/stato", {}, key))
        if s["n_errore"] or s["scarico"]["fase"] == "errore":
            sys.exit(f"::error::{s['errore']} {s['scarico']['errore']}\n" + docker("logs", name))
        if done(s):
            return
        time.sleep(0.5)
    sys.exit("::error::too slow")


docker("rm", "-f", name, check=False)
docker("volume", "rm", "voxarium-test", check=False)
try:
    key = start()["open_in_a_browser"].split("k=")[1]
    expect("the key is not in the messages", key not in docker("logs", name))
    expect("nobody enters without the key", ask("/api/tutto", {}) == 403 and ask("/api/tutto", {}, "x" * 32) == 403)
    expect("it does not run as root", docker("exec", name, "id", "-u") == "10001")
    m = json.loads(ask("/api/models", {}, key))
    h, best = m["hardware"], next(x["id"] for x in m["models"] if x["suggested"])
    expect(f"it sees its own limits: {h}, suggests {best}", h["limited"] and 4 < h["ram_gb"] < 4.5 and h["cores"] == 2 and best == "zonos3-mini")
    ask("/api/installa", {"orecchio": False, "modello": best, "lingue": ["it"]}, key)
    wait(lambda s: s["model"] == best)
    voice = next(v["id"] for v in json.loads(ask("/api/tutto", {}, key))["modello"]["voices"] if v["language"] == "it")
    ask("/api/crea_voce", {"nome": "Prova", "pronta": voice, "frase": "Buongiorno a tutti, questa è la mia voce.", "lingua": "it", "quante": 1}, key)
    idle = lambda s: not s["titolo"] and not s["coda"]
    time.sleep(1)
    wait(idle)
    ask("/api/scegli_voce", {"nome": "Prova", "n": 1}, key)
    t = time.time()
    r = json.loads(ask("/api/prova", {"voce": "Prova", "testo": "Il server parla da dentro un contenitore.", "tono": "neutro", "indicazione": "", "lingua": "it"}, key))
    time.sleep(0.5)
    wait(idle)
    audio = ask(f"/prova/{r['id']}", None, key)
    expect(f"a line in {time.time() - t:.1f} s, {docker('stats', '--no-stream', '--format', '{{.MemUsage}}', name)}", isinstance(audio, bytes) and len(audio) > 50000)
    t = time.time()
    docker("stop", name)
    expect(f"it stops in {time.time() - t:.1f} s", time.time() - t < 5)
    docker("rm", name)
    again = start()["open_in_a_browser"].split("k=")[1]
    voices = json.dumps(json.loads(ask("/api/tutto", {}, again))["voci"])
    expect("a new container keeps key, voice and model", again == key and "Prova" in voices and json.loads(ask("/api/stato", {}, key))["model"] == best)
finally:
    docker("rm", "-f", name, check=False)
    docker("volume", "rm", "voxarium-test", check=False)
