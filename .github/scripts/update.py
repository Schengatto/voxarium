#!/usr/bin/env python3
"""Updates the published versions to this one, as the window does, and checks that whoever is connected finds the new one at the same address.
update.py <program> <version to start from>..."""
import hashlib, http.server, io, json, os, pathlib, socket, subprocess, sys, tarfile, tempfile, threading, time, urllib.request, zipfile

new, windows = pathlib.Path(sys.argv[1]).resolve(), os.name == "nt"
version = subprocess.run([new, "--version"], capture_output=True, text=True).stdout.split()[1]
name, inside = ("voxarium-windows.zip", "Voxarium/voxarium.exe") if windows else ("voxarium-linux.tar.gz", "voxarium/voxarium")
FROM = "https://github.com/Schengatto/voxarium/releases/download"

package = io.BytesIO()
if windows:
    with zipfile.ZipFile(package, "w", zipfile.ZIP_DEFLATED) as z:
        z.write(new, inside)
else:
    with tarfile.open(fileobj=package, mode="w:gz") as t:
        t.add(new, inside)
package = package.getvalue()
answers = {"latest": json.dumps({"tag_name": "v" + version, "body": "Notes"}).encode(), "SHA256SUMS.txt": f"{hashlib.sha256(package).hexdigest()}  {name}\n".encode(), name: package}


class Releases(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        b = answers[self.path.rsplit("/", 1)[1]]
        self.send_response(200)
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Releases)
threading.Thread(target=server.serve_forever, daemon=True).start()


def trial(old, busy):
    folder, data = pathlib.Path(tempfile.mkdtemp()), tempfile.mkdtemp()
    exe = folder / new.name
    b = urllib.request.urlopen(f"{FROM}/v{old}/{name}").read()
    exe.write_bytes(zipfile.ZipFile(io.BytesIO(b)).read(inside) if windows else tarfile.open(fileobj=io.BytesIO(b)).extractfile(inside).read())
    exe.chmod(0o755)
    env = dict(os.environ, VOXARIUM_DIR=data, VOXARIUM_FINTO="1", VOXARIUM_UPDATES=f"http://127.0.0.1:{server.server_port}")
    other = socket.create_server(("127.0.0.1", 8765)) if busy else None
    p = subprocess.Popen([exe, "daemon"], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    try:
        port = int(p.stdout.readline().strip().rsplit(":", 1)[1])
        key = pathlib.Path(data, "access.key").read_text()
        # Connections left open, as a window does.
        window = [socket.create_connection(("127.0.0.1", port)) for _ in range(4)]

        def ask(what):
            r = urllib.request.Request(f"http://127.0.0.1:{port}/api/{what}", b"{}", {"Content-Type": "application/json", "Authorization": "Bearer " + key})
            return json.load(urllib.request.urlopen(r, timeout=5))

        ask("update_check")
        while ask("stato")["update"]["phase"] != "available":
            time.sleep(0.2)
        ask("update_install")
        start, now = time.time(), None
        while time.time() - start < 60 and now != version:
            time.sleep(0.3)
            try:
                now = ask("stato")["app"]
            except OSError:
                pass
        written = pathlib.Path(data, "porta").read_text() if pathlib.Path(data, "porta").exists() else "none"
        ok = now == version
        print(f"{'ok' if ok else '::error::lost'}: {old} -> {now}, 8765 {'busy' if busy else 'free'}, port {port} then {written}, {time.time() - start:.1f} s", flush=True)
        for w in window:
            w.close()
        # A normal restart keeps the address too.
        if ok:
            subprocess.run([exe, "stop"], env=env, stdout=subprocess.DEVNULL)
            time.sleep(1)
            again = subprocess.Popen([exe, "daemon"], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
            other_port = int(again.stdout.readline().strip().rsplit(":", 1)[1])
            print(f"{'ok' if other_port == port else '::error::moved'}: restarted at {other_port}", flush=True)
            ok = other_port == port
        return ok
    finally:
        subprocess.run([exe, "stop"], env=env, stdout=subprocess.DEVNULL)
        if other:
            other.close()


results = [trial(old, busy) for old in sys.argv[2:] for busy in (False, True)]
sys.exit(not all(results))
