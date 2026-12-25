#!/usr/bin/env python3
"""Independent exact packed layer-6 first repeat-entry controller operators."""
import argparse
import hashlib
import importlib.util
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

spec = importlib.util.spec_from_file_location('inkling_stack', Path(__file__).with_name('inkling2-static-oracle.py'))
stack = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stack)
PINS = Path(__file__).with_name('inkling2-repeat-entry-ranges.tsv')
H, RANK = stack.H, 64
BRANCHES = ('q', 'k', 'v', 'ffn')


def replay(directory, earlier, acquire):
    swa, first, prelude, core, previous_block, final = earlier
    tensors = stack.swa.index((swa / 'prefix.bin').read_bytes())
    paths = json.loads((first / 'oracle.json').read_text())
    prelude = json.loads((prelude / 'oracle.json').read_text())
    core_path = core / 'oracle.json'
    core_trace = json.loads(core_path.read_text())
    previous_block = json.loads((previous_block / 'oracle.json').read_text())
    final = json.loads((final / 'oracle.json').read_text())
    for group in [paths, prelude, core_trace, previous_block, final]:
        if group['ids'] != stack.swa.IDS:
            raise ValueError('mismatched causal IDs')

    def desc(key, shape):
        dims, kind, offset, size = tensors['blk.6.' + key]
        if tuple(dims) != shape or kind != stack.swa.KINDS.F32 or size != 4 * np.prod(shape):
            raise ValueError(f'wrong folded controller tensor descriptor: {key}')
        return offset, size

    pos, size = desc('attn_res_query.weight', (H,))
    _, _, blob_offset, digest = next(r for r in core_trace['ranges'] if r[:2] == [pos, size])
    with (core / 'ranges.bin').open('rb') as blob:
        blob.seek(blob_offset)
        raw = blob.read(size)
        stack.swa.pin.pin(raw, digest, (pos, size))
        q = np.frombuffer(raw, dtype='<f4').astype(np.float64)

    specs = {'loop_msg_query.weight': (H, 4)}
    for branch in BRANCHES:
        specs.update({f'loop_{branch}_ctrl_down.weight': (2 * H, RANK),
                      f'loop_{branch}_ctrl_gain.weight': (RANK, H),
                      f'loop_{branch}_ctrl_forget.weight': (RANK, H)})

    def fetch(item):
        key, shape = item
        pos, size = desc(key, shape)
        return key, shape, pos, size, acquire(pos, size)

    directory.mkdir(parents=True, exist_ok=True)
    ranges, weights = [], {}
    with (directory / 'ranges.bin').open('wb') as store, ThreadPoolExecutor(max_workers=8) as pool:
        for key, shape, pos, size, raw in pool.map(fetch, specs.items()):
            if len(raw) != size:
                raise ValueError('short controller payload')
            ranges.append([pos, size, store.tell(), hashlib.sha256(raw).hexdigest()])
            store.write(raw)
            weights[key] = np.frombuffer(raw, dtype='<f4').reshape(shape[::-1]).astype(np.float64)

    rows = []
    for i, path in enumerate(paths['paths']):
        block = np.asarray(previous_block['layers'][0][i]['hidden'])
        out = np.asarray(final['layers'][0][i]['hidden'])
        _, attn_input = stack.mix(path['embedding'], prelude['layers'][0][i]['hidden'], q)
        # This earlier first-pass value is a controlled FFN input, not a repeated-layer activation.
        controlled_ffn = np.asarray(core_trace['layers'][0][i]['mlp_input'])
        branches = []
        for j, branch in enumerate(BRANCHES):
            depths, msg = stack.mix(block, out, weights['loop_msg_query.weight'][j])
            cur = controlled_ffn if branch == 'ffn' else attn_input
            n = np.concatenate([stack.first.rms(cur), stack.first.rms(msg)])
            prefix = f'loop_{branch}_ctrl_'
            gate = weights[prefix + 'down.weight'] @ n
            gain = np.tanh(weights[prefix + 'gain.weight'] @ gate)
            forget = np.tanh(weights[prefix + 'forget.weight'] @ gate)
            result = (1 - forget) * cur + gain * msg
            branches.append({k: v.tolist() for k, v in dict(depths=depths, msg=msg, cur=cur, gate=gate,
                                                           gain=gain, forget=forget, result=result).items()})
        rows.append(branches)
    obj = dict(ids=paths['ids'], ranges=sorted(ranges), rows=rows)
    (directory / 'oracle.json').write_text(json.dumps(obj, allow_nan=False))
    return obj


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    p.add_argument('earlier', nargs=6, type=Path, metavar='EARLIER')
    a = p.parse_args()
    pins = {(int(s), int(n)): sha for line in PINS.read_text().splitlines()
            if line and not line.startswith('#') for s, n, sha in [line.split()]}

    def get(pos, size):
        raw = stack.swa.pin.fetch(pos, size)
        stack.swa.pin.pin(raw, pins[(pos, size)], (pos, size))
        return raw

    obj = replay(a.directory, a.earlier, get)
    if {(p, n) for p, n, _, _ in obj['ranges']} != pins.keys():
        raise ValueError('unexpected repeat-entry range coverage')


if __name__ == '__main__':
    main()
