import json,os,subprocess,sys,time,urllib.request,wave,base64,threading
HF="https://huggingface.co"
def api(r):
    try:return json.load(urllib.request.urlopen(f"{HF}/api/models/{r}/tree/main?recursive=true"))
    except Exception as e:print("  ",r,e);return []
R=["ggml-org/VoxCPM2-GGUF","ggml-org/ZONOS3-Mini-GGUF","ggml-org/Qwen3-TTS-12Hz-1.7B-Base-GGUF","ggml-org/Qwen3-TTS-12Hz-0.6B-Base-GGUF","ggml-org/pocket-tts-GGUF","EryriLabs/pocket-tts-GGUF","ggml-org/s2-pro-GGUF","ggml-org/chatterbox-multilingual-GGUF"]
T={}
for r in R:
    T[r]=[f for f in api(r) if f["type"]=="file" and f["path"].endswith(".gguf")]
    m=None
    try:m=json.load(urllib.request.urlopen(f"{HF}/api/models/{r}"))
    except Exception as e:pass
    print(r,"sha",m and m["sha"],"license",m and [t for t in m.get("tags",[]) if "license" in t],"gated",m and m.get("gated"))
    for f in T[r]:print("   ",f["path"],round(f["size"]/1e6),"MB",f.get("lfs",{}).get("oid"))
for a in json.load(urllib.request.urlopen(f"{HF}/api/models?author=ggml-org&search=TTS&limit=50"))+json.load(urllib.request.urlopen(f"{HF}/api/models?author=ggml-org&search=pocket&limit=50")):print("org:",a["id"])
rels=json.load(urllib.request.urlopen(urllib.request.Request("https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=30",headers={"Authorization":"Bearer "+os.environ["GH_TOKEN"]})))
print([(r["tag_name"],len(r["assets"]),r["prerelease"]) for r in rels[:12]])
rel=next(r for r in rels if any("ubuntu" in a["name"] and "x64" in a["name"] for a in r["assets"]))
print("release",rel["tag_name"],rel["published_at"])
for a in rel["assets"]:print("   ",a["name"],round(a["size"]/1e6,1),"MB",a.get("digest"))
u=next(a["browser_download_url"] for a in sorted(rel["assets"],key=lambda a:len(a["name"])) if "ubuntu" in a["name"] and "x64" in a["name"])
print(u)
subprocess.run(f"mkdir -p l && curl -sSL '{u}' -o l/a && (tar xf l/a -C l || unzip -q l/a -d l)",shell=True,check=True)
S=subprocess.run("find l -name llama-server",shell=True,capture_output=True,text=True).stdout.split()[0];subprocess.run(f"ls -la {os.path.dirname(S)} | head -60",shell=True)
def get(r,p):
    d="m/"+p.replace("/","_")
    if not os.path.exists(d):os.makedirs("m",exist_ok=True);subprocess.run(["curl","-sSL",f"{HF}/{r}/resolve/main/{p}","-o",d],check=True)
    return d
def pick(r,*w,mm=False):
    c=[f["path"] for f in T[r] if ("mmproj" in f["path"].lower())==mm]
    for k in w:
        for p in c:
            if k.lower() in p.lower():return get(r,p)
    return get(r,c[0]) if c else None
def dur(f):
    try:
        o=subprocess.run(["ffprobe","-v","error","-show_entries","stream=sample_rate,duration","-of","csv=p=0",f],capture_output=True,text=True).stdout.strip();return o
    except Exception as e:return str(e)
from faster_whisper import WhisperModel
W=WhisperModel("small",compute_type="int8")
import numpy as np
def pcm(f):return np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i',f,'-ac','1','-ar','16000','-f','f32le','-'],capture_output=True).stdout,np.float32)
IT="Ciao! Vuoi dare voce alle tue app? Con questo programma inventi una voce sintetica, o cloni la tua."
def serve(name,m,mm,jobs):
    print("=====",name,m,mm,flush=True)
    log=open(name+".log","w");t=time.time();p=subprocess.Popen([S,"-m",m,"-mm",mm,"--port","9931","--host","127.0.0.1"],stdout=log,stderr=log)
    for _ in range(240):
        try:
            if json.load(urllib.request.urlopen("http://127.0.0.1:9931/health")).get("status")=="ok":break
        except Exception:time.sleep(.5)
        if p.poll() is not None:break
    print("ready in",round(time.time()-t,1),"exit",p.poll())
    try:v=json.load(urllib.request.urlopen("http://127.0.0.1:9931/props"));print("voices",str(v.get("voices"))[:600],"modalities",v.get("modalities"))
    except Exception as e:print("props",e)
    for n,b in jobs:
        t=time.time()
        try:
            x=urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:9931/tts",json.dumps(b).encode(),{"Content-Type":"application/json"}),timeout=900).read();f=f"o_{name}_{n}.wav";open(f,"wb").write(x);e=time.time()-t
            s=" ".join(z.text for z in W.transcribe(pcm(f),language="it")[0]);print(f"[{n}] {e:.1f}s audio {dur(f)} | {s}",flush=True)
        except urllib.error.HTTPError as e:print(f"[{n}] HTTP",e.code,e.read()[:400])
        except Exception as e:print(f"[{n}]",repr(e))
    try:print("RSS MB",int(next(l for l in open(f"/proc/{p.pid}/status") if "VmHWM" in l).split()[1])//1024)
    except Exception:pass
    p.kill();p.wait()
    if p.returncode not in(0,-9):print(open(name+".log").read()[-1500:])
def ref():return dict(speaker_ref_b64=base64.b64encode(open("ref.wav","rb").read()).decode())
v="ggml-org/VoxCPM2-GGUF"
serve("vox",pick(v,"q8_0","q4"),pick(v,"q8_0","f16",mm=True),[("design",{"input":"(A mature Italian woman, warm voice, audiobook narrator)Questa è la mia voce. Parlo con calma, ma so anche sorprendere: che ne dici, ci proviamo? Oggi il cielo sopra le montagne è limpido.","seed":7}),("tono",{"input":"(Very excited and energetic)"+IT,"seed":7})])
os.system("ffmpeg -y -loglevel error -i o_vox_design.wav -ac 1 -ar 24000 ref.wav")
RT="Questa è la mia voce. Parlo con calma, ma so anche sorprendere: che ne dici, ci proviamo? Oggi il cielo sopra le montagne è limpido."
serve("vox2",pick(v,"q8_0","q4"),pick(v,"q8_0","f16",mm=True),[("clone",{"input":IT,"seed":7,**ref()}),("clone_tono",{"input":"(whispering softly)"+IT,"seed":7,**ref()}),("cfg",{"input":IT,"seed":7,"cfg_scale":2.5,"flow_steps":6,**ref()})])
z="ggml-org/ZONOS3-Mini-GGUF"
if T[z]:serve("zonos",pick(z,"q8_0","q4"),pick(z,"mmproj",mm=True),[("voce",{"input":IT,"lang":"it","seed":7}),("clone",{"input":IT,"lang":"it","seed":7,**ref()}),("veloce",{"input":IT,"lang":"it","seed":7,"speed":1.2,**ref()})])
for q,k in(("ggml-org/Qwen3-TTS-12Hz-0.6B-Base-GGUF","qwen06"),("ggml-org/Qwen3-TTS-12Hz-1.7B-Base-GGUF","qwen17")):
    if T[q]:serve(k,pick(q,"q8_0","q4"),pick(q,"q8_0","f16","mmproj",mm=True),[("clone",{"input":IT,"lang":"it","seed":7,**ref()}),("testo",{"input":IT,"lang":"it","seed":7,"speaker_ref_text":RT,**ref()})])
e="EryriLabs/pocket-tts-GGUF"
m=[f["path"] for f in T[e] if f["path"].startswith("italian/")]
if m:serve("pocket",get(e,next(p for p in m if "mmproj" not in p)),get(e,next(p for p in m if "mmproj" in p)),[("clone",{"input":IT,"seed":7,**ref()}),("clone2",{"input":IT,"seed":8,**ref()})])
