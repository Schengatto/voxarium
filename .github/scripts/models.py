#!/usr/bin/env python3
"""Keeps models/catalog.json right, using only what Hugging Face and GitHub say about the files.

models.py           checks sizes and sums, and lists what is new; fails if something in the catalog is wrong
models.py --fix     also writes the right sizes and sums
"""
import json, os, sys, urllib.request

FILE = "models/catalog.json"
HUB = "https://huggingface.co"
PACKS = {"windows-x86_64": "bin-win-vulkan-x64.zip", "linux-x86_64": "bin-ubuntu-vulkan-x64.tar.gz", "linux-aarch64": "bin-ubuntu-vulkan-arm64.tar.gz", "macos-aarch64": "bin-macos-arm64.tar.gz"}


def get(url):
    r = urllib.request.Request(url, headers={"Authorization": f"Bearer {os.environ['GH_TOKEN']}"} if "api.github.com" in url and os.environ.get("GH_TOKEN") else {})
    return json.load(urllib.request.urlopen(r, timeout=60))


catalog, wrong, seen = json.load(open(FILE)), [], {}
for m in catalog["models"]:
    for f in m["files"]:
        k = (f["repo"], f["revision"])
        if k not in seen:
            seen[k] = {e["path"]: e for e in get(f"{HUB}/api/models/{k[0]}/tree/{k[1]}?recursive=true")}
        e = seen[k].get(f["path"])
        if not e:
            wrong.append(f"{m['id']}: {f['path']} is not in {k[0]}")
            continue
        real = (e["lfs"]["size"], e["lfs"]["oid"].removeprefix("sha256:"))
        if (f["bytes"], f["sha256"]) != real:
            wrong.append(f"{m['id']}: {f['path']} is {real[0]} bytes, {real[1]}")
            f["bytes"], f["sha256"] = real

build = catalog["engine"]["build"]
release = get(f"https://api.github.com/repos/ggml-org/llama.cpp/releases/tags/b{build}")
for k, end in PACKS.items():
    a = next(a for a in release["assets"] if a["name"] == f"llama-b{build}-{end}")
    p, real = catalog["engine"]["packs"][k], {"url": a["browser_download_url"], "bytes": a["size"], "sha256": a["digest"].removeprefix("sha256:")}
    if p != real:
        wrong.append(f"engine {k}: {real}")
        catalog["engine"]["packs"][k] = real

# News: only shown, because a model enters the catalog after someone has listened to it.
known = {f["repo"] for m in catalog["models"] for f in m["files"]}
new = [m["id"] for m in get(f"{HUB}/api/models?author=ggml-org&pipeline_tag=text-to-speech&sort=createdAt&limit=100") if m["id"] not in known]
latest = max(int(r["tag_name"][1:]) for r in get("https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=30") if r["tag_name"][1:].isdigit())
print(f"Engine b{build}, the latest is b{latest}.\nSpeech models of ggml-org that are not in the catalog: {', '.join(new) or 'none'}")
print("\n".join(wrong) or "The catalog matches its sources.")
if "--fix" in sys.argv and wrong:
    json.dump(catalog, open(FILE, "w"), indent=1, ensure_ascii=False)
    open(FILE, "a").write("\n")
elif wrong:
    sys.exit(1)
