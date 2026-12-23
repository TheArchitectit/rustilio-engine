#!/usr/bin/env python3
"""Controlled output-depth states and sampled real packed Inkling-2 CPU head rows."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib.util
import json
from pathlib import Path
import numpy as np
from gguf.quants import dequantize

spec = importlib.util.spec_from_file_location('swa', Path(__file__).with_name('inkling2-swa-oracle.py'))
swa = importlib.util.module_from_spec(spec)
spec.loader.exec_module(swa)
PATH = Path(__file__).with_name('inkling2-output-head-ranges.tsv')
FIXTURES = {
    'layer': 'f3cdec71ead8b464d60be067a435334b66d579124fb7476bc0dc35132e2c8470',
    'global': '59a7e67f04729198c44c44600eebd5e51f2762905aded4ebb54c05962ca5a1a7',
    'core-global': '1c7db3ea1087e02202f8583b5e4ee79c5f4f6a1eabaa5bf7f7fb9833d5a38eb4',
    'final-global': 'a09e2d786dfad706d681f6b159372992f5ded8e7c1b93b77079e60d527099474',
}
TOKEN_IDS = (0, 10, 50, 4096, 8901, 99999, 199999, 200001, 200004, 200006, 200008, 200010, 200057)
PADDED_CONTROLS = (200058, 201023)
H = 2304


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('proof_inputs', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--retained-ranges', type=Path, help='directory named by exact offset-size payloads')
    a = parser.parse_args()
    prefix = (a.proof_inputs/'swa/prefix.bin').read_bytes()
    t = swa.index(prefix)
    raw_inputs = {}
    for rel, sha in FIXTURES.items():
        raw = (a.proof_inputs/rel/'oracle.json').read_bytes()
        swa.pin.pin(raw, sha, rel)
        raw_inputs[rel] = json.loads(raw)
        if raw_inputs[rel]['ids'] != swa.IDS:
            raise ValueError('wrong causal prefix for the controlled inputs')

    (cols, rows), q8, start, extent = t['output.weight']
    stride, remainder = divmod(extent, rows)
    assert (cols, rows, q8, stride, remainder) == (H, 201024, swa.KINDS.Q8_0, 2448, 0)
    req = [(n, start + n * stride, stride) for n in TOKEN_IDS + PADDED_CONTROLS]
    for name in ('output_norm.weight','output_res_query.weight'):
        assert t[name][0] == [H] and t[name][1] == swa.KINDS.F32 and t[name][3] == H*4
        req.append((name, t[name][2], t[name][3]))
    pins = {(int(pos), int(size)): sha for line in PATH.read_text().splitlines() if line and not line.startswith('#')
            for pos, size, sha in [line.split()]}
    if {(pos, size) for _,pos,size in req} != pins.keys():
        raise ValueError('proof range coverage differs from fixed rows')

    def acquire(row):
        _, pos, size = row
        val = swa.pin.fetch(pos, size) if a.retained_ranges is None else (a.retained_ranges/f'{pos}-{size}.bin').read_bytes()
        if len(val) != size:
            raise ValueError(f'bad range length for {pos}')
        swa.pin.pin(val, pins[pos,size], (pos,size))
        return val

    ranges = []; got = {}
    a.output.mkdir(parents=True, exist_ok=True)
    (a.output/'prefix.bin').write_bytes(prefix)
    req.sort(key=lambda item:item[1]);
    with (a.output/'ranges.bin').open('wb') as out, ThreadPoolExecutor(max_workers=5) as executor:
        for (name, pos, size), raw in zip(req, executor.map(acquire, req), strict=True):
            ranges.append((pos, size, out.tell(), pins[pos,size])); out.write(raw); got[name] = raw

    query, norm = [np.frombuffer(got[key], '<f4').astype(np.float64) for key in ('output_res_query.weight','output_norm.weight')]
    packed = np.stack([np.frombuffer(got[i], np.uint8) for i in TOKEN_IDS])
    out_rows = swa.bf16(dequantize(packed, q8))
    def rms(v):
        return v / np.sqrt(np.mean(v*v,axis=-1,keepdims=True) + 1e-6)
    cases=[]
    for i, id in enumerate(swa.IDS):
        # Actual first-pass intermediates with controlled output-like geometry. No coda output was generated.
        l0 = raw_inputs['layer']['paths'][i]
        states = np.asarray([l0['embedding'], raw_inputs['global']['layers'][0][i]['hidden'],
                             raw_inputs['core-global']['layers'][0][i]['hidden'],
                             raw_inputs['final-global']['layers'][0][i]['hidden'], l0['hidden']],dtype=np.float32).astype(np.float64)
        normalized_depth = rms(states)
        depth_scores = normalized_depth @ query / np.sqrt(H)
        depth_weights = np.exp(depth_scores - depth_scores.max()); depth_weights /= depth_weights.sum()
        mixed = depth_weights @ normalized_depth
        normalized = rms(mixed) * norm
        logits = lambda x: 30 * np.tanh((out_rows @ x) / 30)
        cases.append(dict(id=id, states=states.tolist(), depth_weights=depth_weights.tolist(), mixed=mixed.tolist(),
                          normalized=normalized.tolist(), scores=logits(normalized).tolist(), strong_scores=logits(np.asarray(normalized,dtype=np.float32).astype(np.float64)*64).tolist()))
    obj = {'ids':swa.IDS, 'scored_ids':TOKEN_IDS, 'padded_ids':PADDED_CONTROLS, 'ranges':ranges, 'cases':cases}
    blob=(json.dumps(obj,allow_nan=False,separators=(',',':'))+'\n').encode()
    (a.output/'oracle.json').write_bytes(blob)
    print('5 states x 5 causal positions, 13 scored vocabulary IDs plus rejected padding bounds:',hashlib.sha256(blob).hexdigest())

if __name__ == '__main__':
    main()
