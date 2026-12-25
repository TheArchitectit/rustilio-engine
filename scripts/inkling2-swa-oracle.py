#!/usr/bin/env python3
"""Independently compute causal Inkling-2 static attention from pinned byte ranges."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile

from gguf import GGUFReader, GGMLQuantizationType, dequantize, quantize
import numpy as np

spec = importlib.util.spec_from_file_location('inkling_pin', Path(__file__).with_name('inkling2-gguf-oracle.py'))
pin = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pin)
PINS = Path(__file__).with_name('inkling2-swa-ranges.tsv')
IDS = [10, 50, 4096, 8901, 50]
H, HEAD, REL, QH, KH = 2304, 128, 16, 24, 8
EPS = 1e-6
KINDS = GGMLQuantizationType
NAMES = ('attn_norm.weight', 'attn_q.weight', 'attn_k.weight', 'attn_v.weight',
         'attn_rel.weight', 'attn_sink_proj.weight', 'attn_gate.weight', 'attn_output.weight',
         'attn_q_clip.weight', 'attn_rel_clip.weight', 'attn_rel_bias.weight',
         'attn_k_conv.weight', 'attn_v_conv.weight', 'attn_post_conv.weight')


def index(prefix):
    pin.pin(prefix, pin.PREFIX_SHA, 'independent GGUF prefix')
    if len(prefix) != pin.PREFIX_SIZE:
        raise ValueError('bad prefix length')
    # This sparse file exists only while GGUFReader checks the independent layout.
    with tempfile.NamedTemporaryFile() as f:
        f.write(prefix)
        f.flush()
        f.truncate(pin.SIZE)
        r = GGUFReader(f.name)
        return {t.name: (t.shape.tolist(), t.tensor_type, int(t.data_offset), t.n_bytes) for t in r.tensors}


def bf16(v):
    return dequantize(quantize(v.astype(np.float32), KINDS.BF16), KINDS.BF16).astype(np.float64)


def oracle(directory, prefix, acquire):
    t = index(prefix)
    directory.mkdir(parents=True, exist_ok=True)
    (directory / 'prefix.bin').write_bytes(prefix)
    requests = [(f'embedding-{i}', 'token_embd.weight', i, 1) for i in sorted(set(IDS))]
    requests += [('emb_norm', 'token_embd_norm.weight', 0, 1)]
    requests += [(n, f'blk.0.{n}', 0, int(np.prod(t[f'blk.0.{n}'][0][1:]))) for n in NAMES]

    def get(req):
        alias, name, first, n = req
        (cols, *outer), kind, offset, total = t[name]
        rows = int(np.prod(outer))
        stride, rem = divmod(total, rows)
        if rem or first + n > rows:
            raise ValueError(f'bad independent row extent {name}')
        start = offset + first * stride
        raw = acquire(start, stride * n)
        data = dequantize(np.frombuffer(raw, np.uint8).reshape(n, stride), kind).reshape(n, cols)
        values = bf16(data) if kind == KINDS.Q8_0 else data.astype(np.float64)
        return alias, values, start, raw

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(get, requests))
    w = {name: vals for name, vals, _, _ in results}
    ranges = []
    with (directory / 'ranges.bin').open('wb') as f:
        for _, _, start, raw in sorted(results, key=lambda v: v[2]):
            ranges.append([start, len(raw), f.tell(), hashlib.sha256(raw).hexdigest()])
            f.write(raw)

    def rms(v, scale=1):
        return scale * v / np.sqrt(np.mean(v**2, axis=-1, keepdims=True) + EPS)

    def clip(v, size, limit, scale=1):
        m = v.reshape(-1, size) * scale
        norm = np.linalg.norm(m, axis=1, keepdims=True) + EPS
        return m * np.minimum(1, limit / norm)

    def conv(current, history, key):
        taps = w[key]
        padded = [np.zeros_like(current)] * (3 - len(history)) + history + [current]
        output = (current + np.sum(np.stack(padded, axis=-1) * taps, axis=1)) / np.sqrt(5)
        history[:] = (history + [bf16(current)])[1:] if len(history) == 3 else history + [bf16(current)]
        return output

    keys, values, k_history, v_history, o_history, trace = [], [], [], [], [], []
    for token in IDS:
        emb = rms(w[f'embedding-{token}'][0], w['emb_norm'][0])
        h = rms(emb, w['attn_norm.weight'][0])
        q = clip(w['attn_q.weight'] @ h, HEAD, 22.627416610717773, w['attn_q_clip.weight'])
        rel = clip(w['attn_rel.weight'] @ h, REL, 8, w['attn_rel_clip.weight'])
        sinks = w['attn_sink_proj.weight'] @ h
        gates = 1 / (1 + np.exp(-(w['attn_gate.weight'] @ h)))
        raw_k = conv(w['attn_k.weight'] @ h, k_history, 'attn_k_conv.weight')
        raw_v = conv(w['attn_v.weight'] @ h, v_history, 'attn_v_conv.weight')
        keys.append(clip(raw_k, HEAD, 22.627416610717773).astype(np.float16).astype(np.float64))
        values.append(rms(raw_v.reshape(KH, HEAD)).astype(np.float16).astype(np.float64))
        key = np.repeat(np.stack(keys[-1024:]), QH // KH, axis=1)
        value = np.repeat(np.stack(values[-1024:]), QH // KH, axis=1)
        lags = np.arange(len(key) - 1, -1, -1)
        scores = (np.einsum('phd,hd->ph', key, q) / np.sqrt(HEAD)
                  + (w['attn_rel_bias.weight'][lags] @ rel.T))
        scores = np.concatenate([sinks[np.newaxis, :], scores], axis=0)
        probs = np.exp(scores - np.max(scores, axis=0))
        probs /= probs.sum(axis=0)
        attended = gates * np.einsum('ph,phd->hd', probs[1:], value).ravel()
        projection = w['attn_output.weight'] @ attended
        branch = conv(projection, o_history, 'attn_post_conv.weight')
        trace.append([v.tolist() for v in (emb, raw_k, raw_v, attended, projection, branch)])
    result = dict(ids=IDS, ranges=ranges, trace=trace)
    (directory / 'oracle.json').write_text(json.dumps(result, allow_nan=False))
    return result


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('directory', type=Path)
    ap.add_argument('--prefix', type=Path)
    a = ap.parse_args()
    expected = {(int(s), int(n)): d for line in PINS.read_text().splitlines()
                if line and not line.startswith('#') for s, n, d in [line.split()]}

    def acquire(start, count):
        digest = expected[(start, count)]
        raw = pin.fetch(start, count)
        pin.pin(raw, digest, (start, count))
        return raw

    r = oracle(a.directory, a.prefix.read_bytes() if a.prefix else pin.fetch(0, pin.PREFIX_SIZE), acquire)
    if len(expected) != 19 or {(s, n) for s, n, _, _ in r['ranges']} != expected.keys():
        raise ValueError('unexpected coverage')
    print(f"{len(expected)} payload spans and {len(r['ids'])} causal positions")


if __name__ == '__main__':
    main()
