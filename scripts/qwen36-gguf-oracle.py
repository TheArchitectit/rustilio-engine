#!/usr/bin/env python3
"""Build an independent GGUF and CPU projection oracle from exact public byte ranges."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import urllib.request

from gguf import GGMLQuantizationType, GGUFReader, dequantize
import numpy as np

URL = 'https://huggingface.co/unsloth/Qwen3.6-35B-A3B-MTP-GGUF/resolve/5bc3e238d916f48a861bac2f8a1990a0e9b7e98d/Qwen3.6-35B-A3B-UD-Q4_K_XL.gguf'
FILE_BYTES = 22_853_663_008
PREFIX_BYTES = 16 * 1024 * 1024
PREFIX_SHA = 'c459e3b583bcc17a3492b19802bc681623b91243e329bc0e864bbd52363ba59f'
# Include representative types actually present in the checkpoint; selected expert rows cross expert boundaries.
SAMPLES = [
    ('output.weight', 127, 4),
    ('blk.0.ssm_alpha.weight', 4, 4),
    ('blk.0.ffn_gate_exps.weight', 511, 4),
    ('blk.0.ffn_down_exps.weight', 2047, 4),
    ('blk.34.ffn_down_exps.weight', 2047, 4),
    ('blk.40.ffn_gate_inp.weight', 13, 4),
]
SAMPLE_DIGESTS = {
    'output.weight': '594fd93d4994e20f28384b3d1e930ff601b5b5fd211b3adff904fd540e8e88ef',
    'blk.0.ssm_alpha.weight': '14aaf3d3b4676e79e85326aeb82e144c884b7e4012e94284f8dd61422c691d56',
    'blk.0.ffn_gate_exps.weight': 'c9059887ddc609b7f2aa4e640964651228eb865a7ddb02627557a1d7909fcc79',
    'blk.0.ffn_down_exps.weight': '5b7417793f394231fe7d95421cc24c5bfad581d990a98708c65e0ba4225227b9',
    'blk.34.ffn_down_exps.weight': '1386b68993f5c93913cbff3baeac237f11b5bc225fccc69c9fdf4333ee2d48c8',
    'blk.40.ffn_gate_inp.weight': '3749185616b2e0de44fb90b371b6edae4c1ea9d64bbc6a80157eb804308f9b41',
}
META = [
    'general.architecture', 'general.name', 'general.license', 'general.quantization_version',
    'qwen35moe.block_count', 'qwen35moe.context_length', 'qwen35moe.embedding_length',
    'qwen35moe.expert_count', 'qwen35moe.expert_used_count', 'qwen35moe.nextn_predict_layers',
    'qwen35moe.full_attention_interval', 'tokenizer.ggml.model', 'tokenizer.ggml.pre',
    'tokenizer.ggml.eos_token_id', 'tokenizer.ggml.bos_token_id', 'tokenizer.ggml.padding_token_id',
]
ARRAYS = ['tokenizer.ggml.tokens', 'tokenizer.ggml.merges', 'tokenizer.ggml.token_type']


def fetch(start, count):
    end = start + count - 1
    req = urllib.request.Request(URL + '?download=true', headers={
        'Range': f'bytes={start}-{end}', 'Accept-Encoding': 'identity',
    })
    with urllib.request.urlopen(req, timeout=55) as response:
        if response.status != 206 or response.headers.get('Content-Range') != f'bytes {start}-{end}/{FILE_BYTES}':
            raise ValueError('provider did not serve the exact pinned-object byte range')
        if response.headers.get('Content-Encoding', 'identity').lower() != 'identity':
            raise ValueError('unexpected content transformation in range response')
        contents = response.read(count + 1)
    if len(contents) != count:
        raise ValueError('truncated or oversized range response')
    return contents


def verify(data, digest, label):
    actual = hashlib.sha256(data).hexdigest()
    if actual != digest:
        raise ValueError(f'{label} range mismatch: {actual}')


MOE_PINS = {
    ('blk.0.ffn_down_exps.weight', 69632): 'f72fbdf83472c5b3ea1eff2b2af3379b57739707af2ca866089fd1d2ab516284',
    ('blk.0.ffn_down_exps.weight', 151552): '804a72dcfb9bb415fc073e8e02d8f7edd7439dde863990919302a217a1c9027a',
    ('blk.0.ffn_down_exps.weight', 206848): '59e27d7e54c51456c3c341507da27bb13927418032f96fa1e082ab38298f4528',
    ('blk.0.ffn_down_exps.weight', 215040): 'ec544d74c2035a795b33bc0cb53156489d956ad5de2e036792bc32c5aa369547',
    ('blk.0.ffn_down_exps.weight', 223232): '6ff7afa8e2ecd119685cc735a0c49a744089853694a915981207d61d4947587b',
    ('blk.0.ffn_down_exps.weight', 401408): '0ce96de8fe1b1de5eb3bab1f13ad92d76af274e452d64fbf35acc0efa4e16dde',
    ('blk.0.ffn_down_exps.weight', 442368): '6523448d69af60a53d341562b7bbf45bcd7e6d099987f8179e824690c10df44e',
    ('blk.0.ffn_down_exps.weight', 468992): '931f9a617c674da9dc8886b5f43bb27cd827f0b1ad51f2b5c43f74be5d3ccef4',
    ('blk.0.ffn_down_shexp.weight', 0): '63aceca25a621944b847e64cb8fbd6ee8413623b5f64ee1d8c755d702d3d6da9',
    ('blk.0.ffn_gate_exps.weight', 17408): 'e4569f3852b360a1ed16ff86d9d56d90bc6f62c513f5cb6fcd3625b9be89f33a',
    ('blk.0.ffn_gate_exps.weight', 37888): 'cc9cce2db9ed18e6f078462fe48b98e240491e3105ec12880c34082c04245e51',
    ('blk.0.ffn_gate_exps.weight', 51712): 'a7a9d395a45359f5c7d5d7ea8ac63f568dd6806f9aeda84cbb8f678451cd1e46',
    ('blk.0.ffn_gate_exps.weight', 53760): '7dc7440b282b4c0df226c350c8d1300a41ac31464a7bdfff92f9b10963164f1c',
    ('blk.0.ffn_gate_exps.weight', 55808): 'b76056a3dabc2910a4f38eaa39b5a838815c62c1abe14b474b880de04ee19d08',
    ('blk.0.ffn_gate_exps.weight', 100352): '0f43e4ec9e1297c40976dad37e46a88dfb7a00c82466dbd95d65eac25540f3d0',
    ('blk.0.ffn_gate_exps.weight', 110592): 'f5aed1e15a3a9b8c96fc5c42c9eb8f2c9aeaa48ccdb84cb19386900e65b82218',
    ('blk.0.ffn_gate_exps.weight', 117248): 'bb112873fefbf03473610c597400600d8a9a437d5ca8717349caf9959b5d70f0',
    ('blk.0.ffn_gate_inp.weight', 0): 'b07fb695bd8ed184fba6e13c43d21ef4fb0c29b76d3cca7b0ece67b7def85222',
    ('blk.0.ffn_gate_inp_shexp.weight', 0): 'b79f587c6837e413617b7c1a1569b96880aacbdaed0599521e8b4f7580474932',
    ('blk.0.ffn_gate_shexp.weight', 0): 'ede4eebf4ee5ab689359578e8f133cb75a3d332e731ad0cf6e09a26fbb067352',
    ('blk.0.ffn_up_exps.weight', 17408): '2362cd71bba5ab89b5f1941694a577ccc14eb6ca6d4eb0140eafa2a5a8667b18',
    ('blk.0.ffn_up_exps.weight', 37888): 'f6f05998199f4ae1b460945585afac1be65d1eb4632cb59579d6a5b451197c3d',
    ('blk.0.ffn_up_exps.weight', 51712): '7854706ea0634684d0358e77052f5d0ea60fe6818015d36a3b1821a4c67269ec',
    ('blk.0.ffn_up_exps.weight', 53760): '575fd30b30b1780b122a21ca2258d82649c3b751f4e4d48703aed53282549a64',
    ('blk.0.ffn_up_exps.weight', 55808): '96bffc17f2c72cf5d5d5fe7c2772e8eef47954890bc4d8f8199fdef87a8c2551',
    ('blk.0.ffn_up_exps.weight', 100352): '6ed0b9f9f2c6dd6849e3084ee9befcd44068dc31c70ff8f31f40308c42453a82',
    ('blk.0.ffn_up_exps.weight', 110592): '303dc4e39c529e02f6b46e3a181de6533bcb7b6b25b5cbe05a80371a8c38b16f',
    ('blk.0.ffn_up_exps.weight', 117248): '7e0969524e09d38cf64fc01e6ed6092e00d8028aaafbba41c565586da603551c',
    ('blk.0.ffn_up_shexp.weight', 0): '603845fbb38bcf2686edf7019d9bd25721dc1445e53450ef4f3d7d73c1b019c7',
}


def row_range(t, first, rows):
    cols = int(t.shape[0])
    row_count = int(np.prod(t.shape[1:], dtype=np.int64))
    if first+rows > row_count or t.n_bytes % row_count != 0:
        raise ValueError('inconsistent tensor row count or stride')
    stride = t.n_bytes // row_count
    start = t.data_offset + first * stride
    return start, rows * stride, cols, stride


def matrix(t, data, rows, cols, stride):
    if t.tensor_type == GGMLQuantizationType.F32:
        raw = np.frombuffer(data, dtype='<f4').reshape((rows, cols))
    else:
        raw = np.frombuffer(data, dtype=np.uint8).reshape((rows, stride))
    return dequantize(raw, t.tensor_type).reshape((rows, cols))


def moe_reference(tensors, out, coverage):
    def acquire(request):
        name, first, rows = request
        t = tensors[name]
        start, count, cols, stride = row_range(t, first, rows)
        payload = fetch(start, count)
        verify(payload, MOE_PINS[(name, first)], name)
        return start, payload, matrix(t, payload, rows, cols, stride)

    def install(item):
        start, payload, w = item
        out.seek(start)
        out.write(payload)
        coverage.append([start, start+len(payload)])
        return w.astype(np.float64)

    def sigmoid(v):
        return 1 / (1 + np.exp(-v))

    # A deterministic hidden-state vector, not the result of an upstream token forward.
    x = np.array([((i * 53 + 19) % 127 - 63) / 64 for i in range(2048)], dtype=np.float64)
    router = install(acquire(('blk.0.ffn_gate_inp.weight',0,256)))
    logits = router @ x
    all_probs = np.exp(logits - logits.max())
    all_probs /= all_probs.sum()
    ids = np.argsort(-all_probs, kind='stable')[:8]
    weights = all_probs[ids] / all_probs[ids].sum()
    requests = []
    for e in ids:
        requests.extend([
            ('blk.0.ffn_gate_exps.weight', int(e)*512, 512),
            ('blk.0.ffn_up_exps.weight', int(e)*512, 512),
            ('blk.0.ffn_down_exps.weight', int(e)*2048, 2048),
        ])
    requests.extend([
        ('blk.0.ffn_gate_shexp.weight',0,512),('blk.0.ffn_up_shexp.weight',0,512),
        ('blk.0.ffn_down_shexp.weight',0,2048),('blk.0.ffn_gate_inp_shexp.weight',0,1),
    ])
    with ThreadPoolExecutor(4) as pool:
        matrices = [install(item) for item in pool.map(acquire,requests)]
    y = np.zeros_like(x)
    for j, probability in enumerate(weights):
        gate, up, down = matrices[3*j:3*j+3]
        z = gate @ x
        y += probability * (down @ (z * sigmoid(z) * (up @ x)))
    gate, up, down, shared_router = matrices[-4:]
    z = gate @ x
    shared_scale = float(sigmoid((shared_router @ x)[0]))
    y += shared_scale * (down @ (z * sigmoid(z) * (up @ x)))
    top_sorted = np.sort(logits)[::-1]
    print('Block 0 oracle: exact top-8',ids.tolist(),'routing margin',float(top_sorted[7]-top_sorted[8]),'output width',len(y),flush=True)
    return dict(input_vector=x.tolist(), logits=logits.tolist(), expert_ids=ids.tolist(), expert_weights=weights.tolist(),
                shared_gate=shared_scale, values=y.tolist())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='new directory on a sparse-capable local filesystem')
    args = parser.parse_args()
    directory = args.output
    directory.mkdir()
    prefix = fetch(0, PREFIX_BYTES)
    verify(prefix, PREFIX_SHA, 'prefix')
    model = directory / 'range-backed.gguf'
    with model.open('xb') as out:
        out.write(prefix)
        out.truncate(FILE_BYTES)
    reference = GGUFReader(model)
    if not 0 < reference.data_offset <= len(prefix):
        raise ValueError('reference index is outside the physically fetched prefix')
    if reference.fields['general.architecture'].contents() != 'qwen35moe':
        raise ValueError('unexpected GGUF architecture')
    tensors = {t.name: t for t in reference.tensors}
    truth = []
    coverage = [[0, len(prefix)]]
    with model.open('r+b') as out:
        for name, first, rows in SAMPLES:
            t = tensors[name]
            cols = int(t.shape[0]); row_count = int(np.prod(t.shape[1:], dtype=np.int64))
            assert first + rows <= row_count and t.n_bytes % row_count == 0
            stride = t.n_bytes // row_count; offset = t.data_offset + first * stride
            nbytes = rows * stride
            data = prefix[offset:offset+nbytes] if offset+nbytes <= len(prefix) else fetch(offset, nbytes)
            digest = hashlib.sha256(data).hexdigest()
            verify(data, SAMPLE_DIGESTS[name], name)
            out.seek(offset)
            out.write(data)
            coverage.append([offset, offset+nbytes])
            match t.tensor_type:
                case GGMLQuantizationType.F32:
                    encoded = np.frombuffer(data, dtype='<f4').reshape((rows, cols))
                case _:
                    encoded = np.frombuffer(data, dtype=np.uint8).reshape((rows, stride))
            weights = dequantize(encoded, t.tensor_type).reshape((rows, cols))
            input_vec = np.array([((i * 29 + 7) % 103 - 51) / 32 for i in range(cols)], dtype=np.float32)
            projections = [weights.astype(np.float64) @ vec.astype(np.float64) for vec in (input_vec, input_vec[::-1])]
            truth.append(dict(name=name, first=first, rows=rows, encoded_sha256=digest,
                              weights=weights.ravel().tolist(), input_vector=input_vec.tolist(),
                              results=[vec.tolist() for vec in projections]))
            print(name, t.tensor_type.name, (offset, offset + nbytes - 1), digest, flush=True)
        moe = moe_reference(tensors, out, coverage)
    manifest = {t.name: dict(shape=[int(d) for d in t.shape], kind=int(t.tensor_type),
                            offset=t.data_offset, nbytes=t.n_bytes) for t in reference.tensors}
    with (directory / 'oracle.json').open('x', encoding='utf-8') as out:
        json.dump(dict(data_offset=reference.data_offset, alignment=int(reference.alignment),
                       metadata_count=len(reference.fields)-3, tensors=manifest, samples=truth, moe=moe, coverage=coverage,
                       scalar_metadata={key: reference.fields[key].contents() for key in META},
                       array_counts={key: len(reference.fields[key].data) for key in ARRAYS}),
                  out, separators=(',', ':'), allow_nan=False)


if __name__ == '__main__':
    main()
