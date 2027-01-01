#!/usr/bin/env python3
"""Independent reference for the MiniCPM5 device lane's routed-layer transform.

stdlib only, no engine code, no third-party libraries. It carries its own GGUF
reader: the tensor table is parsed here and the Q4_K, Q6_K and F32 block layouts
are dequantized here, so the only thing this file shares with the engine is the
file on disk.

What it computes, for a named set of (layer, position) cases:

    router   2048 -> 160          (F32)
    sigmoid(logit) + exp_probs_b
    top-16 by score, ties toward the lower id
    mixture weights = the raw sigmoids normalised over the selection
    gate/up  over the selected expert rows (Q4_K 2048x512), silu(gate) * up
    down     over the selected rows   (Q6_K 512x2048, or Q4_K where stored)
    routed sum * expert_weights_scale, then the shared expert added unscaled

The case input is a declared fixture: a xorshift64 stream seeded from
(layer, position), scaled so the router logits land inside about +-8. The
routed transform itself takes no position argument, so the position is part of
the case's name and of its input seed, and nothing else. Saying it that way is
the point: each case is one point of a named grid, and the grid is not evidence
of anything the transform does with time.

Emits the proof JSON the device comparison test consumes.
"""
import hashlib
import json
import math
import struct
import sys
from pathlib import Path

GEOM = {"F32": (1, 4), "Q4_K": (256, 144), "Q6_K": (256, 210)}
SEED = 0x2545F4914F6CDD1D
MASK = 0xFFFFFFFFFFFFFFFF

# The named grid. Layer 1 is the first routed block, layer 27 the last; both are
# routed in the pack's 28-block layout. The positions are case names and input
# seeds, as the module docstring says.
CASES = [(layer, position) for layer in (1, 27) for position in (0, 1, 2)]

TENSORS = (
    "ffn_gate_inp.weight",
    "exp_probs_b.bias",
    "ffn_gate_exps.weight",
    "ffn_up_exps.weight",
    "ffn_down_exps.weight",
    "ffn_gate_shexp.weight",
    "ffn_up_shexp.weight",
    "ffn_down_shexp.weight",
)
KIND_ID = {"F32": 0, "Q4_K": 12, "Q6_K": 14}


def f16(b, off):
    return struct.unpack_from("<e", b, off)[0]


def q4_k_scale_min(scale, j):
    if j < 4:
        return scale[j] & 0x3F, scale[j + 4] & 0x3F
    return (scale[j + 4] & 0x0F) | ((scale[j - 4] >> 6) << 4), (
        scale[j + 4] >> 4
    ) | ((scale[j] >> 6) << 4)


def dequant_q4_k(raw):
    out = []
    for base in range(0, len(raw), 144):
        block = raw[base : base + 144]
        d = f16(block, 0)
        dmin = f16(block, 2)
        scales = block[4:16]
        quants = block[16:144]
        for j in range(0, 8, 2):
            sc1, mn1 = q4_k_scale_min(scales, j)
            sc2, mn2 = q4_k_scale_min(scales, j + 1)
            d1, m1 = d * sc1, dmin * mn1
            d2, m2 = d * sc2, dmin * mn2
            chunk = quants[(j // 2) * 32 : (j // 2 + 1) * 32]
            out.extend(d1 * (p & 0x0F) - m1 for p in chunk)
            out.extend(d2 * (p >> 4) - m2 for p in chunk)
    return out


def dequant_q6_k(raw):
    out = []
    for base in range(0, len(raw), 210):
        block = raw[base : base + 210]
        d = f16(block, 208)
        ql = block[0:128]
        qh = block[128:192]
        sc = struct.unpack_from("<16b", block, 192)
        for half in range(2):
            qlo = ql[half * 64 : (half + 1) * 64]
            qho = qh[half * 32 : (half + 1) * 32]
            sco = sc[half * 8 : (half + 1) * 8]
            group = [0.0] * 128
            for l in range(32):
                q = qho[l]
                group[l] = d * sco[l // 16] * (((qlo[l] & 0x0F) | ((q & 3) << 4)) - 32)
                group[l + 32] = d * sco[2 + l // 16] * (
                    ((qlo[l + 32] & 0x0F) | (((q >> 2) & 3) << 4)) - 32
                )
                group[l + 64] = d * sco[4 + l // 16] * (
                    ((qlo[l] >> 4) | (((q >> 4) & 3) << 4)) - 32
                )
                group[l + 96] = d * sco[6 + l // 16] * (
                    ((qlo[l + 32] >> 4) | (((q >> 6) & 3) << 4)) - 32
                )
            out.extend(group)
    return out


def decode_f32(raw):
    return list(struct.unpack(f"<{len(raw) // 4}f", raw))


DECODE = {"F32": decode_f32, "Q4_K": dequant_q4_k, "Q6_K": dequant_q6_k}


class Gguf:
    def __init__(self, path):
        self.b = Path(path).read_bytes()
        self.meta = {}
        self.tensors = {}
        self._parse()

    def _parse(self):
        b = self.b
        assert b[:4] == b"GGUF", b[:4]
        version, n_tensors, n_meta = struct.unpack_from("<IQQ", b, 4)
        assert version == 3, version
        pos = 24
        types = {0: "<B", 1: "<b", 2: "<H", 3: "<h", 4: "<I", 5: "<i", 6: "<f",
                 7: "<?", 10: "<Q", 11: "<q", 12: "<d"}

        def string(p):
            (n,) = struct.unpack_from("<Q", b, p)
            return b[p + 8 : p + 8 + n].decode(), p + 8 + n

        def value(p, kind):
            if kind in types:
                fmt = types[kind]
                (v,) = struct.unpack_from(fmt, b, p)
                return v, p + struct.calcsize(fmt)
            if kind == 8:
                return string(p)
            if kind == 9:
                (sub,) = struct.unpack_from("<I", b, p)
                (n,) = struct.unpack_from("<Q", b, p + 4)
                p += 12
                out = []
                for _ in range(n):
                    v, p = value(p, sub)
                    out.append(v)
                return out, p
            raise SystemExit(f"meta type {kind}")

        for _ in range(n_meta):
            k, pos = string(pos)
            (kind,) = struct.unpack_from("<I", b, pos)
            v, pos = value(pos + 4, kind)
            self.meta[k] = v
        desc = []
        for _ in range(n_tensors):
            name, pos = string(pos)
            (n_dims,) = struct.unpack_from("<I", b, pos)
            dims = struct.unpack_from(f"<{n_dims}Q", b, pos + 4)
            (kind,) = struct.unpack_from("<I", b, pos + 4 + 8 * n_dims)
            (offset,) = struct.unpack_from("<Q", b, pos + 8 + 8 * n_dims)
            pos += 16 + 8 * n_dims
            desc.append((name, dims, kind, offset))
        align = self.meta.get("general.alignment", 32)
        self.data_offset = (pos + align - 1) // align * align
        kinds = {0: "F32", 12: "Q4_K", 14: "Q6_K"}
        for name, dims, kind, offset in desc:
            if kind not in kinds:
                raise SystemExit(f"{name}: unsupported ggml type {kind}")
            self.tensors[name] = (kinds[kind], list(dims), offset)

    def info(self, name):
        kind, dims, off = self.tensors[name]
        per_value, per_block = GEOM[kind]
        return dims, kind, off, math.prod(dims) * per_block // per_value

    def range(self, name, first_value, count_values):
        kind, dims, off = self.tensors[name]
        total = math.prod(dims)
        if first_value < 0 or count_values < 0 or first_value + count_values > total:
            raise SystemExit(f"{name}: range past declared extent")
        per_value, per_block = GEOM[kind]
        if first_value % per_value or count_values % per_value:
            raise SystemExit(f"{name}: range not block aligned")
        start = self.data_offset + off + first_value // per_value * per_block
        size = count_values // per_value * per_block
        raw = self.b[start : start + size]
        if len(raw) != size:
            raise SystemExit(f"{name}: short range")
        return DECODE[kind](raw)


def sigmoid(x):
    if x >= 0:
        return 1.0 / (1.0 + math.exp(-x))
    z = math.exp(x)
    return z / (1.0 + z)


def silu(x):
    return x * sigmoid(x)


def fixture(layer, position, width):
    """The case input, derived only from the case name."""
    state = (SEED ^ ((layer << 32) | position)) & MASK
    out = []
    for _ in range(width):
        state ^= state >> 12
        state ^= (state << 25) & MASK
        state ^= state >> 27
        raw = (state * SEED) & MASK
        out.append((raw / 2.0**64 - 0.5) * 5.0)
    return out


def main(path, out):
    g = Gguf(path)
    hidden = g.meta["minicpm5_moe.embedding_length"]
    n_expert = g.meta["minicpm5_moe.expert_count"]
    n_used = g.meta["minicpm5_moe.expert_used_count"]
    scale = g.meta["minicpm5_moe.expert_weights_scale"]
    inner = g.meta["minicpm5_moe.expert_feed_forward_length"]
    span = hidden * inner

    # One dequantized copy per range: the three positions of a layer carry the
    # same weights, so the second and third case must not pay for them again.
    cache = {}

    def rows(name, first, count):
        key = (name, first, count)
        if key not in cache:
            cache[key] = g.range(name, first, count)
        return cache[key]

    def dot(x, row, at, n):
        return math.fsum(a * b for a, b in zip(x, row[at : at + n]))

    cases = []
    for layer, position in CASES:
        pre = f"blk.{layer}."
        h = fixture(layer, position, hidden)
        w_router = rows(pre + "ffn_gate_inp.weight", 0, n_expert * hidden)
        bias = rows(pre + "exp_probs_b.bias", 0, n_expert)
        logits = [dot(h, w_router, e * hidden, hidden) for e in range(n_expert)]
        probs = [sigmoid(x) for x in logits]
        scores = [p + bias[e] for e, p in enumerate(probs)]
        top = sorted(range(n_expert), key=lambda e: (-scores[e], e))[:n_used]
        total = math.fsum(probs[e] for e in top)
        weights = [probs[e] / total for e in top]
        out_values = [0.0] * hidden
        for e, w in zip(top, weights):
            gate = rows(pre + "ffn_gate_exps.weight", e * span, span)
            up = rows(pre + "ffn_up_exps.weight", e * span, span)
            gated = []
            for r in range(inner):
                gr = dot(h, gate, r * hidden, hidden)
                ur = dot(h, up, r * hidden, hidden)
                gated.append(silu(gr) * ur)
            down = rows(pre + "ffn_down_exps.weight", e * span, span)
            for i in range(hidden):
                out_values[i] += w * dot(gated, down, i * inner, inner)
        sgate = rows(pre + "ffn_gate_shexp.weight", 0, span)
        sup = rows(pre + "ffn_up_shexp.weight", 0, span)
        sdown = rows(pre + "ffn_down_shexp.weight", 0, span)
        shared = []
        for r in range(inner):
            gr = dot(h, sgate, r * hidden, hidden)
            ur = dot(h, sup, r * hidden, hidden)
            shared.append(silu(gr) * ur)
        out_values = [x * scale for x in out_values]
        for i in range(hidden):
            out_values[i] += dot(shared, sdown, i * inner, inner)
        packed = struct.pack(f"<{hidden}f", *out_values)
        cases.append({
            "layer": layer,
            "position": position,
            "input": h,
            "logits": logits,
            "ids": top,
            "weights": weights,
            "values": out_values,
            "out_sha256": hashlib.sha256(packed).hexdigest(),
        })

    tensors = {}
    ranges = []
    for layer in sorted({layer for layer, _ in CASES}):
        for name in TENSORS:
            full = f"blk.{layer}.{name}"
            dims, kind, off, nbytes = g.info(full)
            tensors[full] = [dims, KIND_ID[kind], g.data_offset + off, nbytes]
            ranges.append([g.data_offset + off, g.data_offset + off + nbytes])
    ranges.sort()
    merged = []
    r0, r1 = ranges[0]
    for a, b in ranges:
        if a <= r1:
            r1 = max(r1, b)
        else:
            merged.append([r0, r1])
            r0, r1 = a, b
    merged.append([r0, r1])

    Path(out).write_text(json.dumps({
        "scope": "minicpm5_device_layer_cases",
        "data_offset": g.data_offset,
        "tensors": tensors,
        "ranges": merged,
        "cases": cases,
    }))
    covered = sum(b - a for a, b in merged)
    print(f"oracle: {len(cases)} cases, {len(tensors)} tensors, {covered} covered bytes -> {out}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: minicpm5-device-oracle.py <pack.gguf> <oracle.json>")
    main(sys.argv[1], sys.argv[2])
