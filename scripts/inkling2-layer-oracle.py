#!/usr/bin/env python3
"""Real Inkling-2 physical layer zero, composed from independent GGUF and NumPy gates."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib.util
import json
from pathlib import Path

from gguf import dequantize
import numpy as np

spec = importlib.util.spec_from_file_location('inkling_swa', Path(__file__).with_name('inkling2-swa-oracle.py'))
swa = importlib.util.module_from_spec(spec)
spec.loader.exec_module(swa)
PINS = Path(__file__).with_name('inkling2-layer-ranges.tsv')
H, F, E, K = 2304, 1152, 128, 8
BASE = 'blk.0.'


def sig(x):
    return 1 / (1 + np.exp(-x))


def rms(x):
    return x / np.sqrt(np.mean(x**2, axis=-1, keepdims=True) + 1e-6)


def replay(directory, swa_dir, acquire):
    previous = json.loads((swa_dir / 'oracle.json').read_text())
    if previous['ids'] != swa.IDS:
        raise ValueError('unexpected independently generated SWA IDs')
    tensors = swa.index((swa_dir / 'prefix.bin').read_bytes())
    directory.mkdir(parents=True, exist_ok=True)
    coverage = []

    def describe(suffix, first=0, rows=1):
        (cols, *outer), kind, offset, size = tensors[BASE + suffix]
        count = int(np.prod(outer))
        stride, rem = divmod(size, count)
        if rem or first + rows > count:
            raise ValueError('invalid independent expert extent')
        return offset + first * stride, rows * stride, kind, rows, stride, cols

    with (directory / 'ranges.bin').open('wb') as blob:
        def matrix(req, raw):
            a, n, kind, rows, stride, cols = req
            if len(raw) != n:
                raise ValueError('bad independent row response')
            coverage.append([a, n, blob.tell(), hashlib.sha256(raw).hexdigest()])
            blob.write(raw)
            data = np.frombuffer(raw, np.uint8).reshape(rows, stride)
            return dequantize(data, kind).reshape(rows, cols).astype(np.float64)

        with ThreadPoolExecutor(max_workers=6) as pool:
            def get(req):
                return acquire(req[0], req[1])

            requests = [describe('ffn_res_query.weight'), describe('ffn_norm.weight'),
                        describe('ffn_post_conv.weight', 0, H), describe('ffn_gate_inp.weight', 0, E),
                        describe('exp_probs_b.bias'), describe('ffn_gate_up_exps.scale'),
                        describe('ffn_down_exps.scale')]
            query, norm, taps, router, bias, gu_scale, dn_scale = (
                matrix(req, raw) for req, raw in zip(requests, pool.map(get, requests), strict=True))
            paths = []
            active = {}
            for i, row in enumerate(previous['trace']):
                embeddings, branch = np.asarray(row[0]), np.asarray(row[5])
                bank = rms(np.stack([embeddings, branch]))
                scores = bank @ query[0] / np.sqrt(H)
                mixture = np.exp(scores - scores.max())
                mixture /= mixture.sum()
                x = rms(mixture @ bank) * norm[0]
                logits = router @ x
                prob = sig(logits)
                corrected = prob + bias[0]
                order = np.argsort(-corrected, kind='stable')
                selected = order[:K]
                selected_scores = corrected[order]
                gap = selected_scores[K - 1] - selected_scores[K]
                route_weights = 8 * prob[selected] / (prob[selected].sum() + 1e-20)
                for e, w in zip(selected, route_weights, strict=True):
                    active.setdefault(int(e), []).append((i, float(w)))
                paths.append(dict(embedding=embeddings, attention=branch, mixture=mixture,
                                  mlp_input=x, logits=logits, ids=selected, weights=route_weights,
                                  moe=np.zeros(H), cutoff_gap=float(gap)))

            requests = [describe(name, e * rows, rows) for e in sorted(active)
                        for name, rows in [('ffn_gate_up_exps.weight', 2 * F), ('ffn_down_exps.weight', H)]]
            raws = iter(pool.map(get, requests))
            it = iter(requests)
            for e, slots in sorted(active.items()):
                gu = matrix(next(it), next(raws))
                down = matrix(next(it), next(raws))
                inputs = np.stack([paths[i]['mlp_input'] for i, _ in slots], axis=-1)
                up_gate = (gu @ inputs) * gu_scale[0, e]
                gate, up = np.split(up_gate, 2, axis=0)
                act = 4 * np.tanh(gate / 4) * sig(gate) * (25 * np.tanh(up / 25))
                y = (down @ act) * dn_scale[0, e]
                for j, (i, w) in enumerate(slots):
                    paths[i]['moe'] += w * y[:, j]

    lags = []
    for row in paths:
        x = row['moe']
        history = [np.zeros(H)] * (3 - len(lags)) + lags + [x]
        row['post'] = (np.sum(np.stack(history, axis=1) * taps, axis=1) + x) / np.sqrt(5)
        row['hidden'] = row['attention'] + row['post']
        lags = (lags + [swa.bf16(x)])[-3:]
        for k in row:
            if isinstance(row[k], np.ndarray):
                row[k] = row[k].tolist()
    result = dict(ids=previous['ids'], paths=paths, ranges=sorted(coverage))
    (directory / 'oracle.json').write_text(json.dumps(result, allow_nan=False))
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    p.add_argument('swa_directory', type=Path)
    a = p.parse_args()
    expected = {(int(s), int(n)): digest for line in PINS.read_text().splitlines()
                if line and not line.startswith('#') for s, n, digest in [line.split()]}

    def fetch(start, count):
        digest = expected[(start, count)]
        data = swa.pin.fetch(start, count)
        swa.pin.pin(data, digest, (start, count))
        return data

    result = replay(a.directory, a.swa_directory, fetch)
    if {(s, n) for s, n, _, _ in result['ranges']} != expected.keys():
        raise ValueError('unexpected first-layer range coverage')
    print(f"first physical layer: {len(result['ids'])} real positions, {len(expected)} MLP payload spans")


if __name__ == '__main__':
    main()
