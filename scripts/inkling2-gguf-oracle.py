#!/usr/bin/env python3
"""Replay the real pinned Inkling GGUF index and one bounded routed-MLP oracle."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import urllib.request

from gguf import GGUFReader, dequantize
import numpy as np

URL = 'https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/resolve/8078d149286eec7193795413b9e0643da6d11fa1/Inkling-2-Mini-UD-Q4_K_XL.gguf'
SIZE = 17_629_760_736
PREFIX_SIZE = 32 * 1024 * 1024
PREFIX_SHA = '4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad'
PINS = Path(__file__).with_name('inkling2-packed-moe-ranges.tsv')
H, F, E, K = 2304, 1152, 128, 8
BASE = 'blk.0.'


def fetch(start, count):
    end = start + count - 1
    request = urllib.request.Request(URL + f'?range={start}-{end}', headers={
        'Range': f'bytes={start}-{end}', 'Accept-Encoding': 'identity',
    })
    with urllib.request.urlopen(request, timeout=45) as response:
        expected = f'bytes {start}-{end}/{SIZE}'
        if response.status != 206 or response.headers.get('Content-Range') != expected:
            raise ValueError(f'provider failed exact range {expected}')
        if response.headers.get('Content-Encoding', 'identity').lower() != 'identity':
            raise ValueError('provider transformed payload')
        data = response.read(count + 1)
    if len(data) != count:
        raise ValueError('provider served a different byte count')
    return data


def pin(data, digest, name):
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f'digest mismatch for {name}')


def oracle(directory, prefix, acquire):
    pin(prefix, PREFIX_SHA, 'exact 32 MiB prefix')
    if len(prefix) != PREFIX_SIZE:
        raise ValueError('unexpected prefix size')
    directory.mkdir(parents=True, exist_ok=True)
    path = directory / 'range-backed.gguf'
    with path.open('wb') as carrier:
        carrier.write(prefix)
        carrier.truncate(SIZE)
    reader = GGUFReader(path)
    tensors = {t.name: t for t in reader.tensors}
    if len(tensors) != len(reader.tensors):
        raise ValueError('duplicate GGUF names')
    descriptors = {n: [t.shape.tolist(), int(t.tensor_type), int(t.data_offset), t.n_bytes]
                   for n, t in tensors.items()}
    if len(tensors) != 744 or reader.data_offset != 11_980_000:
        raise ValueError('unexpected Inkling layout')

    def ranges(suffix, first, rows):
        name = BASE + suffix
        t = tensors[name]
        cols, *outer = t.shape.tolist()
        total = int(np.prod(outer))
        stride, remainder = divmod(t.n_bytes, total)
        if remainder or first < 0 or rows < 1 or first + rows > total:
            raise ValueError(f'inconsistent tensor rows {name}')
        start = int(t.data_offset + first * stride)
        data = acquire(start, rows * stride)
        decoded = dequantize(np.frombuffer(data, np.uint8).reshape(rows, stride), t.tensor_type)
        return start, data, decoded.reshape(rows, cols).astype(np.float64)

    # Deterministic input at the MLP boundary; not an activation produced by a model forward pass.
    x = (((np.arange(H) * 53 + 2) % 127) - 63).astype(np.float64) / 64
    x /= np.sqrt(np.mean(x**2) + 1e-6)
    x = x.astype(np.float32).astype(np.float64)
    coverage = []
    with path.open('r+b') as carrier:
        def install(result):
            start, data, values = result
            carrier.seek(start)
            carrier.write(data)
            coverage.append([start, start + len(data), hashlib.sha256(data).hexdigest()])
            return values

        requests = [('ffn_gate_inp.weight', 0, E), ('exp_probs_b.bias', 0, 1),
                    ('ffn_gate_up_exps.scale', 0, 1), ('ffn_down_exps.scale', 0, 1)]
        with ThreadPoolExecutor(max_workers=4) as pool:
            router, bias, gu_scale, dn_scale = (install(item) for item in pool.map(lambda v: ranges(*v), requests))
            logits = router @ x
            probs = 1 / (1 + np.exp(-logits))
            selected = np.argsort(-(probs + bias[0]), kind='stable')[:K]
            weights = 8 * probs[selected] / (probs[selected].sum() + 1e-20)
            if set(selected) == set(np.argsort(-probs, kind='stable')[:K]):
                raise ValueError('input did not exercise a meaningful selection correction')
            requests = [(suffix, int(e) * rows, rows) for e in sorted(selected)
                        for suffix, rows in [('ffn_gate_up_exps.weight', 2 * F), ('ffn_down_exps.weight', H)]]
            projections = iter(pool.map(lambda v: ranges(*v), requests))
            output = np.zeros(H, dtype=np.float64)
            by_id = dict(zip(selected, weights, strict=True))
            for e in sorted(selected):
                gate, up = ((install(next(projections)) @ x) * gu_scale[0, e]).reshape(2, F)
                activation = 4 * np.tanh(gate / 4) / (1 + np.exp(-gate)) * (25 * np.tanh(up / 25))
                down = (install(next(projections)) @ activation) * dn_scale[0, e]
                output += by_id[e] * down
    coverage.sort()
    if not np.isfinite(output).all():
        raise ValueError('invalid independent result')
    result = dict(tensors=descriptors, data_offset=reader.data_offset, prefix_sha=PREFIX_SHA,
                  ranges=coverage, input=x.tolist(), logits=logits.tolist(), ids=selected.tolist(),
                  weights=weights.tolist(), values=output.tolist())
    (directory / 'oracle.json').write_text(json.dumps(result, allow_nan=False))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--prefix', type=Path, help='reuse exact previously downloaded prefix')
    args = parser.parse_args()
    expected = {(int(start), int(count)): digest for line in PINS.read_text().splitlines()
                if line and not line.startswith('#') for start, count, digest in [line.split()]}

    def acquire(start, count):
        digest = expected[(start, count)]
        data = fetch(start, count)
        pin(data, digest, (start, count))
        return data

    result = oracle(args.directory, args.prefix.read_bytes() if args.prefix else fetch(0, PREFIX_SIZE), acquire)
    if len(expected) != 20 or {(a, b - a) for a, b, _ in result['ranges']} != expected.keys():
        raise ValueError('oracle does not cover precisely the frozen payload pins')
    print(f"744 descriptors; 20 payload ranges; selected experts: {result['ids']}")


if __name__ == '__main__':
    main()
