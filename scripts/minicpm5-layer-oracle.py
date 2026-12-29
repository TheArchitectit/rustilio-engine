"""Independent reference for one routed expert transform of MiniCPM5-15B-A2.5B.

stdlib only, no engine code. Reads the GGUF tensor table, dequantizes Q4_K,
Q6_K and F32 ranges per the GGML block layouts, and computes the transform the
engine must reproduce for one layer:

    router 2048 -> 160  (F32)
    sigmoid(logit) + exp_probs_b bias
    top-16 by score, ties toward the lower id
    mixture weights = raw sigmoids normalised over the selection
    gate/up over the selected expert rows (Q4_K 2048x512), silu(gate)*up
    down over the selected rows (Q6_K 512x2048)
    routed sum * expert_weights_scale, then add the shared expert unscaled

Emits the proof JSON the real-range engine test consumes.
"""
import hashlib
import json
import math
import struct
import sys
from pathlib import Path

GEOM = {
    "F32": (1, 4),
    "Q4_K": (256, 144),
    "Q6_K": (256, 210),
}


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
                group[l + 32] = d * sco[2 + l // 16] * (((qlo[l + 32] & 0x0F) | (((q >> 2) & 3) << 4)) - 32)
                group[l + 64] = d * sco[4 + l // 16] * (((qlo[l] >> 4) | (((q >> 4) & 3) << 4)) - 32)
                group[l + 96] = d * sco[6 + l // 16] * (((qlo[l + 32] >> 4) | (((q >> 6) & 3) << 4)) - 32)
            out.extend(group)
    return out


def decode_f32(raw):
    return list(struct.unpack(f"<{len(raw) // 4}f", raw))


DECODE = {"F32": decode_f32, "Q4_K": dequant_q4_k, "Q6_K": dequant_q6_k}


class Gguf:
    def __init__(self, path):
        self.b = path.read_bytes()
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
        per_value, per_block = GEOM[kind][0], GEOM[kind][1]
        if first_value % per_value or count_values % per_value:
            raise SystemExit(f"{name}: range not block aligned")
        start = self.data_offset + off + first_value // per_value * per_block
        size = count_values // per_value * per_block
        raw = self.b[start : start + size]
        if len(raw) != size:
            raise SystemExit(f"{name}: short range")
        fn = DECODE[kind]
        return raw if fn is None else fn(raw)


def sigmoid(x):
    if x >= 0:
        return 1.0 / (1.0 + math.exp(-x))
    z = math.exp(x)
    return z / (1.0 + z)


def silu(x):
    return x * sigmoid(x)


def main(path, layer):
    g = Gguf(Path(path))
    pre = f"blk.{layer}."
    hidden = g.meta["minicpm5_moe.embedding_length"]
    n_expert = g.meta["minicpm5_moe.expert_count"]
    n_used = g.meta["minicpm5_moe.expert_used_count"]
    scale = g.meta["minicpm5_moe.expert_weights_scale"]
    inner = g.meta["minicpm5_moe.expert_feed_forward_length"]

    state = 0x2545F4914F6CDD1D
    h = []
    for _ in range(hidden):
        state ^= state >> 12
        state ^= state << 25 & 0xFFFFFFFFFFFFFFFF
        state ^= state >> 27
        h.append((state * 0x2545F4914F6CDD1D & 0xFFFFFFFFFFFFFFFF) / 2**64 - 0.5)
    # Scaled so the router logits stay inside about +-8: the 4..250 bias
    # carries most of the selection while unsaturated sigmoids keep the
    # mixture weights graded, so both halves of the gating are exercised.
    h = [x * 5.0 for x in h]

    def dot(x, row):
        return math.fsum(a * b for a, b in zip(x, row))

    w_router = g.range(pre + "ffn_gate_inp.weight", 0, n_expert * hidden)
    bias = g.range(pre + "exp_probs_b.bias", 0, n_expert)
    logits = [dot(h, w_router[e * hidden : (e + 1) * hidden]) for e in range(n_expert)]
    probs = [sigmoid(x) for x in logits]
    scores = [p + bias[e] for e, p in enumerate(probs)]
    top = sorted(range(n_expert), key=lambda e: (-scores[e], e))[:n_used]
    total = math.fsum(probs[e] for e in top)
    weights = [probs[e] / total for e in top]

    out = [0.0] * hidden
    span = hidden * inner
    for e, w in zip(top, weights):
        gate = g.range(pre + "ffn_gate_exps.weight", e * span, span)
        up = g.range(pre + "ffn_up_exps.weight", e * span, span)
        gated = []
        for r in range(inner):
            gr = dot(h, gate[r * hidden : (r + 1) * hidden])
            ur = dot(h, up[r * hidden : (r + 1) * hidden])
            gated.append(silu(gr) * ur)
        down = g.range(pre + "ffn_down_exps.weight", e * span, span)
        for i in range(hidden):
            out[i] += w * dot(gated, down[i * inner : (i + 1) * inner])

    sgate = g.range(pre + "ffn_gate_shexp.weight", 0, span)
    sup = g.range(pre + "ffn_up_shexp.weight", 0, span)
    sdown = g.range(pre + "ffn_down_shexp.weight", 0, span)
    shared = []
    for r in range(inner):
        gr = dot(h, sgate[r * hidden : (r + 1) * hidden])
        ur = dot(h, sup[r * hidden : (r + 1) * hidden])
        shared.append(silu(gr) * ur)
    out = [x * scale for x in out]
    for i in range(hidden):
        out[i] += dot(shared, sdown[i * inner : (i + 1) * inner])

    names = ["ffn_gate_inp.weight", "exp_probs_b.bias",
             "ffn_gate_exps.weight", "ffn_up_exps.weight", "ffn_down_exps.weight",
             "ffn_gate_shexp.weight", "ffn_up_shexp.weight", "ffn_down_shexp.weight"]
    tensors = {}
    ranges = []
    for n in names:
        dims, kind, off, nbytes = g.info(pre + n)
        tensors[pre + n] = [dims, {"F32": 0, "Q4_K": 12, "Q6_K": 14}[kind], g.data_offset + off, nbytes]
        ranges.append([g.data_offset + off, g.data_offset + off + nbytes])
    ranges.sort()
    r0, r1 = ranges[0]
    merged = []
    for a, b in ranges:
        if a <= r1:
            r1 = max(r1, b)
        else:
            merged.append([r0, r1])
            r0, r1 = a, b
    merged.append([r0, r1])

    print(json.dumps({
        "tensors": tensors,
        "data_offset": g.data_offset,
        "ranges": merged,
        "input": h,
        "logits": logits,
        "ids": top,
        "weights": weights,
        "values": out,
        "out_sha256": hashlib.sha256(struct.pack(f"<{hidden}f", *out)).hexdigest(),
    }))


if __name__ == "__main__":
    main(sys.argv[1], int(sys.argv[2]))
