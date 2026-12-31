"""Teaches a small voice engine to speak like a voice of Voxarium.

Voxarium starts this program and reads what it prints: one JSON object per line. It can stop at any time and go on later from the last
checkpoint. The network is VITS, in the "medium" size of Piper (MIT, see vits/LICENSE).

    python train.py --data DIR --base base.ckpt --out DIR [--steps N] [--batch N]

DIR/lines.jsonl holds {"file": "0001.wav", "ids": [1, 0, 14, ...]} for each recording: 22050 Hz, mono, 16 bit.
"""

import argparse
import json
import math
import os
import random
import signal
import subprocess
import sys
import time
import warnings
import wave

import numpy as np
import torch
import torch.nn.functional as F

warnings.filterwarnings("ignore")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from vits.commons import slice_segments  # noqa: E402
from vits.losses import discriminator_loss, feature_loss, generator_loss, kl_loss  # noqa: E402
from vits.mel import spectrogram, to_mel  # noqa: E402
from vits.models import MultiPeriodDiscriminator, SynthesizerTrn  # noqa: E402

RATE, FFT, HOP, SEGMENT = 22050, 1024, 256, 8192
stopping = False


def say(**what):
    print(json.dumps(what), flush=True)


def generator(symbols):
    return SynthesizerTrn(
        n_vocab=symbols, spec_channels=FFT // 2 + 1, segment_size=SEGMENT // HOP, inter_channels=192, hidden_channels=192, filter_channels=768,
        n_heads=2, n_layers=6, kernel_size=3, p_dropout=0.1, resblock="2", resblock_kernel_sizes=(3, 5, 7),
        resblock_dilation_sizes=((1, 2), (2, 6), (3, 12)), upsample_rates=(8, 8, 4), upsample_initial_channel=256, upsample_kernel_sizes=(16, 16, 8),
        n_speakers=1, gin_channels=0, use_sdp=True)


class Data:
    def __init__(self, folder):
        self.items = []
        for row in open(os.path.join(folder, "lines.jsonl"), encoding="utf-8"):
            row = json.loads(row)
            with wave.open(os.path.join(folder, row["file"])) as w:
                if (w.getframerate(), w.getnchannels(), w.getsampwidth()) != (RATE, 1, 2):
                    raise SystemExit(f"{row['file']}: expected 22050 Hz, mono, 16 bit")
                y = np.frombuffer(w.readframes(w.getnframes()), dtype="<i2").astype(np.float32) / 32768.0
            y = y[: len(y) // HOP * HOP]
            # An alignment needs at least one frame for each symbol.
            if len(y) >= SEGMENT and len(y) // HOP > len(row["ids"]):
                self.items.append((torch.LongTensor(row["ids"]), torch.from_numpy(y.copy())))
        if len(self.items) < 2:
            raise SystemExit("Too few recordings.")

    def batches(self, size):
        """Recordings of similar length together: less padding, less memory."""
        order = sorted(range(len(self.items)), key=lambda i: len(self.items[i][1]) + random.random() * RATE)
        groups = [order[i : i + size] for i in range(0, len(order), size)]
        random.shuffle(groups)
        for g in groups:
            if len(g) == size or len(groups) == 1:
                yield self.pack([self.items[i] for i in g])

    @staticmethod
    def pack(items):
        x = torch.zeros(len(items), max(len(i[0]) for i in items), dtype=torch.long)
        y = torch.zeros(len(items), max(len(i[1]) for i in items))
        for n, (ids, wav) in enumerate(items):
            x[n, : len(ids)], y[n, : len(wav)] = ids, wav
        return x, torch.LongTensor([len(i[0]) for i in items]), y, torch.LongTensor([len(i[1]) // HOP for i in items])


def load_base(path, g, d):
    """A checkpoint of Piper: both networks, under the names Lightning gave them."""
    s = torch.load(path, map_location="cpu", weights_only=False)
    s = s.get("state_dict", s)
    for name, net in (("model_g.", g), ("model_d.", d)):
        part = {k[len(name) :]: v for k, v in s.items() if k.startswith(name)}
        missing = net.load_state_dict(part, strict=False)
        if len(missing.missing_keys) > 0:
            raise SystemExit(f"The base voice does not fit: {missing.missing_keys[:3]}")


def export(g, path):
    """The engine as one ONNX file: symbols in, sound out."""
    net = generator(g.enc_p.emb.num_embeddings)
    net.load_state_dict({k: v.detach().float().cpu() for k, v in g.state_dict().items()})
    net.eval()
    with torch.no_grad():
        net.dec.remove_weight_norm()

    class Speak(torch.nn.Module):
        def __init__(self):
            super().__init__()
            self.net = net

        def forward(self, ids, lengths, scales):
            return self.net.infer(ids, lengths, noise_scale=scales[0], length_scale=scales[1], noise_scale_w=scales[2])[0].squeeze(1)

    ids = torch.randint(1, 60, (1, 50))
    torch.onnx.export(Speak(), (ids, torch.LongTensor([50]), torch.FloatTensor([0.667, 1.0, 0.8])), path + ".part", opset_version=17, dynamo=False,
                      input_names=["ids", "lengths", "scales"], output_names=["sound"],
                      dynamic_axes={"ids": {0: "batch", 1: "symbols"}, "lengths": {0: "batch"}, "sound": {0: "batch", 1: "samples"}})
    halve(path + ".part")
    os.replace(path + ".part", path)


def halve(path):
    """Weights stored in 16 bits: half the size, the same sound. They go back to 32 bits when the engine is loaded."""
    import onnx
    from onnx import TensorProto, helper, numpy_helper

    m = onnx.load(path)
    casts = []
    for w in m.graph.initializer:
        if w.data_type == TensorProto.FLOAT and np.prod(w.dims) > 1000:
            name = w.name
            half = numpy_helper.from_array(numpy_helper.to_array(w).astype(np.float16), name + "_16")
            w.CopyFrom(half)
            casts.append(helper.make_node("Cast", [name + "_16"], [name], to=TensorProto.FLOAT))
    nodes = casts + list(m.graph.node)
    del m.graph.node[:]
    m.graph.node.extend(nodes)
    onnx.checker.check_model(m)
    onnx.save(m, path)


class Rest:
    """Pauses that spare the card. DIR/rest holds two numbers: the pause as a percentage of the work, and the highest temperature (0: none)."""

    def __init__(self, folder):
        self.path, self.stop, self.since, self.read, self.hot = os.path.join(folder, "rest"), os.path.join(folder, "stop"), time.time(), 0, None

    @staticmethod
    def heat():
        try:
            if os.environ.get("VOXARIUM_TEMPERATURE"):
                return int(open(os.environ["VOXARIUM_TEMPERATURE"]).read())
            r = subprocess.run(["nvidia-smi", "--query-gpu=temperature.gpu", "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=10,
                               creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            return max(int(x) for x in r.stdout.split())
        except (OSError, ValueError, subprocess.SubprocessError):
            return None

    def wait(self, seconds):
        end = time.time() + seconds
        while time.time() < end and not stopping and not os.path.exists(self.stop):
            time.sleep(min(0.2, max(0.0, end - time.time())))

    def turn(self):
        """After each step: every two seconds of work, a pause."""
        worked = time.time() - self.since
        if worked < 2:
            return
        try:
            share, top = (int(x) for x in open(self.path).read().split())
        except (OSError, ValueError):
            share, top = 0, 0
        if share:
            if torch.cuda.is_available():
                torch.cuda.synchronize()
            self.wait(worked * share / 100)
        self.hot = None
        if top and time.time() - self.read > 10:
            began, h = time.time(), self.heat()
            while h is not None and h > (top if self.hot is None else top - 7) and time.time() - began < 600 and not stopping and not os.path.exists(self.stop):
                self.hot = h
                say(hot=h)
                self.wait(5)
                h = self.heat()
            self.read = time.time()
        self.since = time.time()


class Trainer:
    def __init__(self, a, symbols, device):
        self.a, self.device, self.step = a, device, 0
        self.g, self.d = generator(symbols).to(device), MultiPeriodDiscriminator(False).to(device)
        make = lambda net: torch.optim.AdamW(net.parameters(), lr=a.rate, betas=(0.8, 0.99), eps=1e-9)  # noqa: E731
        self.og, self.od = make(self.g), make(self.d)
        # Half precision where the card does it well: twice as fast, and it fits in 8 GB.
        self.half = device == "cuda" and torch.cuda.is_bf16_supported()

    def save(self):
        p = os.path.join(self.a.out, "state.pt")
        torch.save({"step": self.step, "g": self.g.state_dict(), "d": self.d.state_dict(), "og": self.og.state_dict(), "od": self.od.state_dict()}, p + ".part")
        os.replace(p + ".part", p)

    def resume(self):
        p = os.path.join(self.a.out, "state.pt")
        if not os.path.exists(p):
            return False
        s = torch.load(p, map_location=self.device, weights_only=False)
        for name in ("g", "d", "og", "od"):
            getattr(self, name).load_state_dict(s[name])
        self.step = s["step"]
        return True

    def learn(self, batch):
        x, xl, y, yl = (t.to(self.device, non_blocking=True) for t in batch)
        rate = self.a.rate * 0.5 * (1 + math.cos(math.pi * min(1.0, self.step / self.a.steps))) * 0.9 + self.a.rate * 0.1
        for o in (self.og, self.od):
            o.param_groups[0]["lr"] = rate
        spec = spectrogram(y, FFT, HOP)
        with torch.autocast(self.device, dtype=torch.bfloat16, enabled=self.half):
            fake, dur, _, at, _, mask, (_, zp, mp, lp, _, lq) = self.g(x, xl, spec, yl)
            real = slice_segments(y.unsqueeze(1), at * HOP, SEGMENT)
            rr, rf, _, _ = self.d(real, fake.detach())
        loss_d, _, _ = discriminator_loss([r.float() for r in rr], [r.float() for r in rf])
        self.od.zero_grad(set_to_none=True)
        loss_d.backward()
        torch.nn.utils.clip_grad_norm_(self.d.parameters(), 50.0)
        self.od.step()
        with torch.autocast(self.device, dtype=torch.bfloat16, enabled=self.half):
            _, gf, mr, mf = self.d(real, fake)
        mel = F.l1_loss(slice_segments(to_mel(spec, RATE, FFT), at, SEGMENT // HOP), to_mel(spectrogram(fake.float().squeeze(1), FFT, HOP), RATE, FFT))
        kl = kl_loss(zp.float(), lq.float(), mp.float(), lp.float(), mask.float())
        dur = dur.float().sum()
        loss = generator_loss([r.float() for r in gf])[0] + feature_loss([[f.float() for f in l] for l in mr], [[f.float() for f in l] for l in mf]) + 45 * mel + dur + kl
        if not torch.isfinite(loss):
            self.og.zero_grad(set_to_none=True)
            return None
        self.og.zero_grad(set_to_none=True)
        loss.backward()
        torch.nn.utils.clip_grad_norm_(self.g.parameters(), 50.0)
        self.og.step()
        self.step += 1
        return {"mel": mel.item(), "kl": kl.item(), "length": dur.item()}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--data", required=True)
    p.add_argument("--base")
    p.add_argument("--out", required=True)
    p.add_argument("--steps", type=int, default=12000)
    p.add_argument("--batch", type=int, default=0)
    p.add_argument("--rate", type=float, default=1e-4)
    p.add_argument("--every", type=int, default=1000, help="steps between two checkpoints")
    p.add_argument("--symbols", type=int, default=256)
    p.add_argument("--device", default="cuda" if torch.cuda.is_available() else "cpu")
    a = p.parse_args()
    os.makedirs(a.out, exist_ok=True)

    def stop(*_):
        global stopping
        stopping = True

    signal.signal(signal.SIGINT, stop)
    signal.signal(signal.SIGTERM, stop)
    stop_file = os.path.join(a.out, "stop")
    random.seed(7), torch.manual_seed(7), np.random.seed(7)
    if a.device == "cuda":
        torch.backends.cudnn.benchmark = True
        card = torch.cuda.get_device_properties(0)
        say(card=card.name, memory=round(card.total_memory / 2**30, 1))
        a.batch = a.batch or (24 if card.total_memory > 15 * 2**30 else 16 if card.total_memory > 11 * 2**30 else 10 if card.total_memory > 7 * 2**30 else 6)
    else:
        torch.set_num_threads(os.cpu_count() or 2)
        a.batch = a.batch or 4
    data = Data(a.data)
    t = Trainer(a, a.symbols, a.device)
    if not t.resume():
        if a.base:
            load_base(a.base, t.g, t.d)
    say(phase="train", step=t.step, steps=a.steps, recordings=len(data.items), batch=a.batch)
    engine, mean, last, bad = os.path.join(a.out, "engine.onnx"), None, time.time(), 0
    done, rest = t.step, Rest(a.out)
    while t.step < a.steps and not stopping:
        for batch in data.batches(a.batch):
            try:
                r = t.learn(batch)
            except torch.OutOfMemoryError:
                if a.batch <= 2:
                    raise
                t.og.zero_grad(set_to_none=True), t.od.zero_grad(set_to_none=True)
                torch.cuda.empty_cache()
                a.batch = max(2, a.batch * 2 // 3)
                say(batch=a.batch)
                break
            if r is None:
                bad += 1
                if bad > 50:
                    raise SystemExit("The training does not converge.")
                continue
            rest.turn()
            mean = r if mean is None else {k: mean[k] * 0.97 + v * 0.03 for k, v in r.items()}
            now = time.time()
            if now - last > 1 or t.step == a.steps:
                say(step=t.step, steps=a.steps, speed=round((t.step - done) / (now - last), 3), **{k: round(v, 4) for k, v in mean.items()})
                last, done = now, t.step
            if t.step % a.every == 0 or t.step >= a.steps:
                t.save()
                export(t.g, engine)
                say(ready=t.step)
                last, done = time.time(), t.step
            if stopping or os.path.exists(stop_file):
                break
            if t.step >= a.steps:
                break
        if os.path.exists(stop_file):
            os.remove(stop_file)
            break
    if t.step < a.steps or not os.path.exists(engine):
        t.save()
        export(t.g, engine)
    say(phase="done" if t.step >= a.steps else "stopped", step=t.step)


if __name__ == "__main__":
    main()
