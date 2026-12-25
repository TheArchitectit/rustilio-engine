#!/usr/bin/env python3
"""Independent packed Inkling static stack oracle, continuing physical layer zero."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib.util
import json
from pathlib import Path

from gguf import dequantize
import numpy as np

spec = importlib.util.spec_from_file_location('inkling_first_layer', Path(__file__).with_name('inkling2-layer-oracle.py'))
first = importlib.util.module_from_spec(spec)
spec.loader.exec_module(first)
swa = first.swa
PINS = Path(__file__).with_name('inkling2-static-ranges.tsv')
H, F, E, K = first.H, first.F, first.E, first.K
HEAD, REL, QH, KH = swa.HEAD, swa.REL, swa.QH, swa.KH


def mix(a, b, query):
    depth = first.rms(np.stack([a, b]))
    logits = depth @ query / np.sqrt(H)
    mix_weights = np.exp(logits - logits.max())
    mix_weights /= mix_weights.sum()
    return mix_weights, mix_weights @ depth


def mix_three(first_bank, second_bank, current, query):
    depth = first.rms(np.stack([first_bank, second_bank, current]))
    logits = depth @ query / np.sqrt(H)
    weights = np.exp(logits - logits.max())
    weights /= weights.sum()
    return weights, weights @ depth


def mix_four(first_bank, second_bank, third_bank, current, query):
    depth = first.rms(np.stack([first_bank, second_bank, third_bank, current]))
    logits = depth @ query / np.sqrt(H)
    weights = np.exp(logits - logits.max())
    weights /= weights.sum()
    return weights, weights @ depth


def conv(current, history, taps):
    rows = [np.zeros_like(current)] * (3 - len(history)) + history + [current]
    output = (np.sum(np.stack(rows, axis=1) * taps, axis=1) + current) / np.sqrt(5)
    history[:] = (history + [swa.bf16(current)])[-3:]
    return output


def clip(x, width, threshold, weight=1):
    x = x.reshape(-1, width) * weight
    return x * np.minimum(1, threshold / (np.linalg.norm(x, axis=1, keepdims=True) + 1e-6))


def attention(inputs, w):
    k_lags, v_lags, out_lags, keys, values = [], [], [], [], []
    branches = []
    for state in inputs:
        x = first.rms(state) * w['attn_norm.weight'][0]
        q = clip(w['attn_q.weight'] @ x, HEAD, 22.627416610717773, w['attn_q_clip.weight'])
        r = clip(w['attn_rel.weight'] @ x, REL, 8.0, w['attn_rel_clip.weight'])
        k = conv(w['attn_k.weight'] @ x, k_lags, w['attn_k_conv.weight'])
        v = conv(w['attn_v.weight'] @ x, v_lags, w['attn_v_conv.weight'])
        keys.append(clip(k, HEAD, 22.627416610717773).astype(np.float16).astype(np.float64))
        values.append(first.rms(v.reshape(KH, HEAD)).astype(np.float16).astype(np.float64))
        grouped_k = np.repeat(np.stack(keys[-1024:]), QH // KH, axis=1)
        grouped_v = np.repeat(np.stack(values[-1024:]), QH // KH, axis=1)
        lags = np.arange(len(grouped_k) - 1, -1, -1)
        scores = (np.einsum('phd,hd->ph', grouped_k, q) / np.sqrt(HEAD)
                  + w['attn_rel_bias.weight'][lags] @ r.T)
        scores = np.concatenate([(w['attn_sink_proj.weight'] @ x)[None, :], scores], axis=0)
        prob = np.exp(scores - np.max(scores, axis=0))
        prob /= np.sum(prob, axis=0)
        result = np.einsum('ph,phd->hd', prob[1:, :], grouped_v).ravel()
        result *= first.sig(w['attn_gate.weight'] @ x)
        branches.append(conv(w['attn_output.weight'] @ result, out_lags, w['attn_post_conv.weight']))
    return branches


def global_attention(inputs, w, trace_raw_value=False):
    k_lags, v_lags, out_lags, keys, values = [], [], [], [], []
    traces = []

    def dynamic_conv(current, history, static, head_taps):
        chronological = np.stack([np.zeros_like(current)] * (3 - len(history)) + history + [current], axis=1)
        taps = np.repeat(head_taps.reshape(KH, 4), HEAD, axis=0)
        out = (current + np.sum(chronological * static, axis=1)
               + np.sum(chronological[:, ::-1] * taps, axis=1)) / 3
        history[:] = (history + [swa.bf16(current)])[-3:]
        return out

    for pos, (qi, ki, vi) in enumerate(inputs):
        qi, ki, vi = [first.rms(x) * w[f'attn_{n}_inp_norm.weight'][0]
                      for n, x in zip('qkv', (qi, ki, vi), strict=True)]
        k_taps = w['attn_k_conv_proj.weight'] @ ki
        v_taps = w['attn_v_conv_proj.weight'] @ vi
        k_raw = w['attn_k.weight'] @ ki
        k = dynamic_conv(k_raw, k_lags, w['attn_k_conv.weight'], k_taps)
        v_raw = w['attn_v.weight'] @ vi
        v = dynamic_conv(v_raw, v_lags, w['attn_v_conv.weight'], v_taps)
        tau = 1.0 + 0.1 * np.log(max(1.0, (pos + 1.0) / 8192.0))
        q = tau * clip(w['attn_q.weight'] @ qi, HEAD, 22.627416610717773, w['attn_q_clip.weight'])
        r = tau * clip(w['attn_rel.weight'] @ qi, REL, 8, w['attn_rel_clip.weight'])
        keys.append(clip(k, HEAD, 22.627416610717773).astype(np.float16).astype(np.float64))
        values.append(first.rms(v.reshape(KH, HEAD)).astype(np.float16).astype(np.float64))
        grouped_k = np.repeat(np.stack(keys), QH // KH, axis=1)
        grouped_v = np.repeat(np.stack(values), QH // KH, axis=1)
        lags = np.arange(len(keys) - 1, -1, -1)
        bias = np.zeros((len(lags), QH))
        near = lags < 1024
        bias[near, :] = w['attn_rel_bias.weight'][lags[near], :] @ r.T
        scores = np.einsum('phd,hd->ph', grouped_k, q) / np.sqrt(HEAD) + bias
        scores = np.concatenate([(w['attn_sink_proj.weight'] @ qi)[None, :], scores], axis=0)
        prob = np.exp(scores - scores.max(axis=0))
        prob /= prob.sum(axis=0)
        attended = np.einsum('ph,phd->hd', prob[1:], grouped_v).ravel() * first.sig(w['attn_gate.weight'] @ qi)
        branches = conv(w['attn_output.weight'] @ attended, out_lags, w['attn_post_conv.weight'])
        traces.append(dict(attention=branches, k_tap=k_taps, v_tap=v_taps, k_conv=k, v_conv=v,
                           gated=attended, raw_key=k_raw))
        if trace_raw_value:
            traces[-1]['raw_value'] = v_raw
    return traces


def replay(directory, swa_dir, first_dir, acquire, static_dir=None, global_dir=None, first_core_dir=None, static_core_dir=None, global_core_dir=None, second_static_dir=None):
    earlier = json.loads((first_dir / 'oracle.json').read_text())
    if earlier['ids'] != swa.IDS:
        raise ValueError('unexpected initial reference token IDs')
    tensors = swa.index((swa_dir / 'prefix.bin').read_bytes())
    embeddings = [np.asarray(p['embedding']) for p in earlier['paths']]
    residuals = [np.asarray(p['hidden']) for p in earlier['paths']]
    if static_dir is not None:
        static = json.loads((static_dir / 'oracle.json').read_text())
        if static['ids'] != earlier['ids'] or len(static['layers']) != 4:
            raise ValueError('missing independent static stack reference')
        residuals = [np.asarray(p['hidden']) for p in static['layers'][-1]]
    if global_dir is not None:
        global_trace = json.loads((global_dir / 'oracle.json').read_text())
        if static_dir is None or global_trace['ids'] != earlier['ids'] or len(global_trace['layers']) != 1:
            raise ValueError('missing independent global layer reference')
        residuals = [np.asarray(p['hidden']) for p in global_trace['layers'][0]]
    prelude_bank = residuals
    if first_core_dir is not None:
        core = json.loads((first_core_dir / 'oracle.json').read_text())
        if global_dir is None or core['ids'] != earlier['ids'] or len(core['layers']) != 1:
            raise ValueError('missing independent first core reference')
        residuals = [np.asarray(p['hidden']) for p in core['layers'][0]]
    if static_core_dir is not None:
        core_static = json.loads((static_core_dir / 'oracle.json').read_text())
        if first_core_dir is None or core_static['ids'] != earlier['ids'] or len(core_static['layers']) != 4:
            raise ValueError('missing independent static core reference')
        residuals = [np.asarray(p['hidden']) for p in core_static['layers'][-1]]
    if global_core_dir is not None:
        core_global = json.loads((global_core_dir / 'oracle.json').read_text())
        if static_core_dir is None or core_global['ids'] != earlier['ids'] or len(core_global['layers']) != 1:
            raise ValueError('missing independent global core reference')
        residuals = [np.asarray(p['hidden']) for p in core_global['layers'][0]]
    next_block_bank = residuals
    if second_static_dir is not None:
        second_static = json.loads((second_static_dir / 'oracle.json').read_text())
        if global_core_dir is None or second_static['ids'] != earlier['ids'] or len(second_static['layers']) != 5:
            raise ValueError('missing independent second static core reference')
        residuals = [np.asarray(p['hidden']) for p in second_static['layers'][-1]]
    directory.mkdir(parents=True, exist_ok=True)
    checkpoints, ranges = [], []

    def describe(layer, name, first_row=0, n=None):
        (cols, *outer), kind, offset, size = tensors[f'blk.{layer}.{name}']
        count = int(np.prod(outer))
        stride, rem = divmod(size, count)
        n = count if n is None else n
        if rem or first_row + n > count:
            raise ValueError('invalid independent descriptor span')
        return offset + first_row * stride, n * stride, kind, n, stride, cols

    with (directory / 'ranges.bin').open('wb') as f, ThreadPoolExecutor(max_workers=8) as pool:
        def get(req):
            return acquire(req[0], req[1])

        def dequant(req, raw):
            a, n, kind, rows, stride, cols = req
            if len(raw) != n:
                raise ValueError('wrong exact span length')
            ranges.append([a, n, f.tell(), hashlib.sha256(raw).hexdigest()])
            f.write(raw)
            q = np.frombuffer(raw, dtype=np.uint8).reshape(rows, stride)
            dense = dequantize(q, kind).reshape(rows, cols)
            return swa.bf16(dense) if kind == swa.KINDS.Q8_0 else dense.astype(np.float64)

        if second_static_dir is not None:
            physical = [17]
        elif global_core_dir is not None:
            physical = range(12, 17)
        elif static_core_dir is not None:
            physical = [11]
        elif first_core_dir is not None:
            physical = range(7, 11)
        elif global_dir is not None:
            physical = [6]
        else:
            physical = [5] if static_dir is not None else range(1, 5)
        for layer in physical:
            names = [*swa.NAMES, 'attn_res_query.weight', 'ffn_res_query.weight', 'ffn_norm.weight',
                     'ffn_post_conv.weight', 'ffn_gate_inp.weight', 'exp_probs_b.bias',
                     'ffn_gate_up_exps.scale', 'ffn_down_exps.scale']
            if layer in (5, 11, 17):
                names.remove('attn_norm.weight')
                names.extend([f'attn_{n}_inp_norm.weight' for n in 'qkv'])
                names.extend(['attn_k_conv_proj.weight', 'attn_v_conv_proj.weight'])
            before = len(ranges)
            requests = [describe(layer, n) for n in names]
            weights = {n: dequant(req, raw) for n, req, raw in zip(names, requests, pool.map(get, requests), strict=True)}
            global_trace = None
            if layer in (5, 11, 17):
                probes = weights['attn_res_query.weight']
                if layer == 17:
                    pairs = [[mix_four(a, b, c, cur, probe) for probe in probes]
                             for a, b, c, cur in zip(embeddings, prelude_bank, next_block_bank, residuals, strict=True)]
                elif layer == 11:
                    pairs = [[mix_three(a, b, cur, probe) for probe in probes]
                             for a, b, cur in zip(embeddings, prelude_bank, residuals, strict=True)]
                else:
                    pairs = [[mix(bank, cur, probe) for probe in probes]
                             for bank, cur in zip(embeddings, residuals, strict=True)]
                mixes = [np.stack([m[0] for m in pos]) for pos in pairs]
                ins = [np.stack([m[1] for m in pos]) for pos in pairs]
                global_trace = global_attention(ins, weights, trace_raw_value=layer in (11, 17))
                branches = [row['attention'] for row in global_trace]
            elif layer >= 13:
                mixes, ins = zip(*(mix_four(a, b, c, cur, weights['attn_res_query.weight'][0])
                                   for a, b, c, cur in zip(embeddings, prelude_bank, next_block_bank, residuals, strict=True)), strict=True)
                branches = attention(ins, weights)
            elif layer >= 7:
                mixes, ins = zip(*(mix_three(a, b, cur, weights['attn_res_query.weight'][0])
                                   for a, b, cur in zip(embeddings, prelude_bank, residuals, strict=True)), strict=True)
                branches = attention(ins, weights)
            else:
                mixes, ins = zip(*(mix(bank, cur, weights['attn_res_query.weight'][0])
                                   for bank, cur in zip(embeddings, residuals, strict=True)), strict=True)
                branches = attention(ins, weights)
            next_residual = branches if layer in (6, 12) else [c + b for c, b in zip(residuals, branches, strict=True)]
            paths, selected = [], {}
            for i, (bank, current, attn_mix) in enumerate(zip(embeddings, next_residual, mixes, strict=True)):
                if layer >= 12:
                    mlp_mix, mixed = mix_four(bank, prelude_bank[i], next_block_bank[i], current, weights['ffn_res_query.weight'][0])
                elif layer >= 6:
                    previous_bank = residuals[i] if layer == 6 else prelude_bank[i]
                    mlp_mix, mixed = mix_three(bank, previous_bank, current, weights['ffn_res_query.weight'][0])
                else:
                    mlp_mix, mixed = mix(bank, current, weights['ffn_res_query.weight'][0])
                x = first.rms(mixed) * weights['ffn_norm.weight'][0]
                logits = weights['ffn_gate_inp.weight'] @ x
                probs = first.sig(logits)
                scores = probs + weights['exp_probs_b.bias'][0]
                order = np.argsort(-scores, kind='stable')
                ids = order[:K]
                route = 8 * probs[ids] / (probs[ids].sum() + 1e-20)
                for e, gain in zip(ids, route, strict=True):
                    selected.setdefault(int(e), []).append((i, gain))
                paths.append(dict(attention=branches[i], attention_mix=attn_mix,
                                  attention_residual=current, mlp_mix=mlp_mix, mlp_input=x,
                                  logits=logits, ids=ids, route=route, moe=np.zeros(H),
                                  cutoff=float(scores[order[K-1]] - scores[order[K]])))
                if global_trace is not None:
                    paths[-1].update(global_trace[i])

            specs = [describe(layer, name, e * rows, rows) for e in sorted(selected)
                     for name, rows in [('ffn_gate_up_exps.weight', 2 * F), ('ffn_down_exps.weight', H)]]
            requests = iter(specs)
            raws = iter(pool.map(get, specs))
            for e, slots in sorted(selected.items()):
                gu = dequant(next(requests), next(raws))
                dn = dequant(next(requests), next(raws))
                x = np.stack([paths[i]['mlp_input'] for i, _ in slots], axis=-1)
                gate, up = np.split((gu @ x) * weights['ffn_gate_up_exps.scale'][0, e], 2, axis=0)
                act = 4 * np.tanh(gate / 4) * first.sig(gate) * (25 * np.tanh(up / 25))
                out = (dn @ act) * weights['ffn_down_exps.scale'][0, e]
                for j, (i, gain) in enumerate(slots):
                    paths[i]['moe'] += gain * out[:, j]
            hist, residuals = [], []
            for path in paths:
                path['post'] = conv(path['moe'], hist, weights['ffn_post_conv.weight'])
                path['hidden'] = path['attention_residual'] + path['post']
                residuals.append(path['hidden'])
                for key, value in path.items():
                    if isinstance(value, np.ndarray):
                        path[key] = value.tolist()
            checkpoints.append(paths)
            print(f"physical layer {layer}: {len(ranges) - before} spans, {len(selected)} distinct experts", flush=True)
    obj = dict(ids=earlier['ids'], layers=checkpoints, ranges=sorted(ranges))
    (directory / 'oracle.json').write_text(json.dumps(obj, allow_nan=False))
    return obj


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    p.add_argument('swa_directory', type=Path)
    p.add_argument('first_directory', type=Path)
    a = p.parse_args()
    pins = {(int(s), int(n)): sha for line in PINS.read_text().splitlines()
            if line and not line.startswith('#') for s, n, sha in [line.split()]}

    def get(s, n):
        digest = pins[(s, n)]
        data = swa.pin.fetch(s, n)
        swa.pin.pin(data, digest, (s, n))
        return data

    result = replay(a.directory, a.swa_directory, a.first_directory, get)
    if {(s, n) for s, n, _, _ in result['ranges']} != pins.keys():
        raise ValueError('unexpected static stack coverage')


if __name__ == '__main__':
    main()
