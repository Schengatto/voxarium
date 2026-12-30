"""Monotonic alignment search, without anything to compile: one step per frame, on a whole batch at once."""

import numpy as np
import torch


def maximum_path(neg_cent, mask):
    """neg_cent, mask: [batch, frames, symbols]. Returns the best monotonic path, with ones and zeros."""
    value = neg_cent.detach().float().cpu().numpy().astype(np.float64)
    m = mask.detach().cpu().numpy().astype(bool)
    b, t_y, t_x = value.shape
    frames, symbols = m[:, :, 0].sum(1), m[:, 0, :].sum(1)
    best = np.full((b, t_x), -1e30)
    best[:, 0] = 0.0
    stay = np.zeros((b, t_y, t_x), dtype=bool)
    for y in range(t_y):
        before = np.concatenate([np.full((b, 1), -1e30), best[:, :-1]], axis=1) if y else np.full((b, t_x), -1e30)
        same = best if y else np.where(np.arange(t_x) == 0, 0.0, -1e30)[None].repeat(b, 0)
        stay[:, y] = same >= before
        best = np.maximum(same, before) + value[:, y]
    path = np.zeros((b, t_y, t_x), dtype=np.float32)
    at = symbols - 1
    rows = np.arange(b)
    for y in range(t_y - 1, -1, -1):
        on = y < frames
        path[rows[on], y, at[on]] = 1.0
        move = on & (at > 0) & ~stay[rows, y, at]
        at = at - move.astype(at.dtype)
    return torch.from_numpy(path).to(device=neg_cent.device, dtype=neg_cent.dtype)
