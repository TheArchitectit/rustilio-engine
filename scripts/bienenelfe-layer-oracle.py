"""Independent reference for one expert layer of the Bienenelfe-Mini research model.

stdlib only, no engine code. Reads the GGUF tensor table, dequantizes Q4_K,
Q5_0, Q6_K, Q8_0 and F32 ranges per the GGML block layouts, and computes
the expert transform the engine must reproduce for one layer:

    router 1024 -> 384  (F32)
    softmax over the unbiased logits
    selection = logits + exp_probs_b bias, top-6 by score, ties toward the
    lower id
    mixture weights = the unbiased softmax probabilities, never normalised
    gate/up over the selected expert rows (Q4_K 1024x192), silu(gate)*up
    down over the selected rows (Q5_0 or Q8_0 192x1024, per layer)
    routed sum, then add the shared expert

Emits the proof JSON an engine test consumes. The model is Apache 2.0. This
project is research, any internal use is for research, and all use of the
model is subject to the end user's licence agreement with the model's creator.
"""
import hashlib
import json
import math
import struct
import sys
from pathlib import Path

# (values per block, bytes per block)
GEOM = {
    "F32": (1, 4),
    "Q4_K": (256, 144),
    "Q5_0": (32, 22),
    "Q6_K": (256, 210),
    "Q8_0": (32, 34),
}
KINDS = {0: "F32", 6: "Q5_0", 8: "Q8_0", 12: "Q4_K", 14: "Q6_K"}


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


def dequant_q5_0(raw):
    # A block is 32 values in 22 bytes: an f16 delta, a 4-byte high-bit
    # mask, then 16 bytes holding the low 4 bits of two values each. The
    # first 16 values take the mask's low 16 bits and the second 16 its
    # high 16 bits; byte i holds the low nibble of value i and of value
    # i+16. (The GGML layout, confirmed against the engine's decode of one
    # block: a 2i / 2i+1 interleaving orders the same values wrongly.)
    out = []
    for base in range(0, len(raw), 22):
        block = raw[base : base + 22]
        d = f16(block, 0)
        (qh,) = struct.unpack_from("<I", block, 2)
        ql = block[6:22]
        for i in range(16):
            b = ql[i]
            lo_lo, hi_lo = b & 0x0F, b >> 4
            out.append(d * ((lo_lo | (((qh >> i) & 1) << 4)) - 16))
            out.append(d * ((hi_lo | (((qh >> (i + 16)) & 1) << 4)) - 16))
        # The loop above interleaves the halves; reorder to value order:
        # values 0..15 then 16..31.
        first, second = out[-32::2], out[-31::2]
        out[-32:] = first + second
    return out


def dequant_q8_0(raw):
    # 32 values: f16 delta, then 32 signed bytes.
    out = []
    for base in range(0, len(raw), 34):
        block = raw[base : base + 34]
        d = f16(block, 0)
        qs = struct.unpack_from("<32b", block, 2)
        out.extend(d * q for q in qs)
    return out


def decode_f32(raw):
    return list(struct.unpack(f"<{len(raw) // 4}f", raw))


DECODE = {
    "F32": decode_f32,
    "Q4_K": dequant_q4_k,
    "Q5_0": dequant_q5_0,
    "Q6_K": dequant_q6_k,
    "Q8_0": dequant_q8_0,
}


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
        for name, dims, kind, offset in desc:
            self.tensors[name] = (KINDS[kind], list(dims), offset)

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
    hidden = g.meta["bienenelfe1.embedding_length"]
    n_expert = g.meta["bienenelfe1.expert_count"]
    n_used = g.meta["bienenelfe1.expert_used_count"]
    inner = g.meta["bienenelfe1.expert_feed_forward_length"]

    # A deterministic input with the same generator the other oracles use.
    state = 0x2545F4914F6CDD1D
    h = []
    for _ in range(hidden):
        state ^= state >> 12
        state ^= state << 25 & 0xFFFFFFFFFFFFFFFF
        state ^= state >> 27
        h.append((state * 0x2545F4914F6CDD1D & 0xFFFFFFFFFFFFFFFF) / 2**64 - 0.5)
    h = [x * 5.0 for x in h]

    def dot(x, row):
        return math.fsum(a * b for a, b in zip(x, row))

    w_router = g.range(pre + "ffn_gate_inp.weight", 0, n_expert * hidden)
    bias = g.range(pre + "exp_probs_b.bias", 0, n_expert)
    logits = [dot(h, w_router[e * hidden : (e + 1) * hidden]) for e in range(n_expert)]
    # Softmax over the unbiased logits gives the weights; the bias only picks.
    peak = max(logits)
    exps = [math.exp(x - peak) for x in logits]
    total = math.fsum(exps)
    probs = [x / total for x in exps]
    scores = [logits[e] + bias[e] for e in range(n_expert)]
    top = sorted(range(n_expert), key=lambda e: (-scores[e], e))[:n_used]
    weights = [probs[e] for e in top]

    span = hidden * inner
    out = [0.0] * hidden
    for e, w in zip(top, weights):
        gate = g.range(pre + "ffn_gate_exps.weight", e * span, span)
        up = g.range(pre + "ffn_up_exps.weight", e * span, span)
        gated = []
        for r in range(inner):
            gr = dot(h, gate[r * hidden : (r + 1) * hidden])
            ur = dot(h, up[r * hidden : (r + 1) * hidden])
            gated.append(silu(gr) * ur)
        # The down tensor is [inner, hidden, experts]: one expert's slab is
        # inner*hidden values, at expert e's offset.
        dspan = inner * hidden
        down = g.range(pre + "ffn_down_exps.weight", e * dspan, dspan)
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
    for i in range(hidden):
        out[i] += dot(shared, sdown[i * inner : (i + 1) * inner])

    names = ["ffn_gate_inp.weight", "exp_probs_b.bias",
             "ffn_gate_exps.weight", "ffn_up_exps.weight", "ffn_down_exps.weight",
             "ffn_gate_shexp.weight", "ffn_up_shexp.weight", "ffn_down_shexp.weight"]
    tensors = {}
    ranges = []
    for n in names:
        dims, kind, off, nbytes = g.info(pre + n)
        tensors[pre + n] = [dims, {v: k for k, v in KINDS.items()}[kind], g.data_offset + off, nbytes]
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
