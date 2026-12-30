"""Spectrograms and mel scale (Slaney, as librosa computes it), with nothing but torch."""

import math

import torch
import torch.nn.functional as F

_cache = {}


def _hz_to_mel(f):
    return f / (200.0 / 3) if f < 1000 else 15 + math.log(f / 1000.0) * 27 / math.log(6.4)


def _mel_to_hz(m):
    return m * (200.0 / 3) if m < 15 else 1000.0 * math.exp(math.log(6.4) / 27 * (m - 15))


def filters(sample_rate, n_fft, n_mels):
    low, high = _hz_to_mel(0.0), _hz_to_mel(sample_rate / 2)
    edges = [_mel_to_hz(low + (high - low) * i / (n_mels + 1)) for i in range(n_mels + 2)]
    freqs = torch.arange(n_fft // 2 + 1, dtype=torch.float64) * sample_rate / n_fft
    rows = []
    for a, b, c in zip(edges, edges[1:], edges[2:]):
        up, down = (freqs - a) / (b - a), (c - freqs) / (c - b)
        rows.append(torch.clamp(torch.minimum(up, down), min=0) * 2.0 / (c - a))
    return torch.stack(rows).float()


def spectrogram(y, n_fft, hop):
    """y: [batch, samples]. Linear magnitude, [batch, n_fft / 2 + 1, frames]."""
    key = ("hann", n_fft, y.device)
    if key not in _cache:
        _cache[key] = torch.hann_window(n_fft, device=y.device)
    pad = (n_fft - hop) // 2
    y = F.pad(y.float().unsqueeze(1), (pad, pad), mode="reflect").squeeze(1)
    s = torch.stft(y, n_fft, hop_length=hop, win_length=n_fft, window=_cache[key], center=False, return_complex=True)
    return torch.sqrt(s.real**2 + s.imag**2 + 1e-6)


def to_mel(spec, sample_rate, n_fft, n_mels=80):
    key = ("mel", sample_rate, n_fft, n_mels, spec.device)
    if key not in _cache:
        _cache[key] = filters(sample_rate, n_fft, n_mels).to(spec.device)
    return torch.log(torch.clamp(torch.matmul(_cache[key], spec.float()), min=1e-5))
