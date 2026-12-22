#!/usr/bin/env python3
"""Qwen3.6 pinned GGUF operator oracle, independent NumPy FP64 mixer computations."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import runpy

from gguf import GGUFReader
import numpy as np

SOURCE = runpy.run_path(str(Path(__file__).with_name('qwen36-gguf-oracle.py')))
FETCH, VERIFY, MATRIX = (SOURCE[x] for x in ('fetch', 'verify', 'matrix'))
PINS = {
    'blk.0.attn_gate.weight': '179de4ea3eaa159fa9984da241c23c0962f6b018f69b6bfbb5ae5bce163c1675',
    'blk.0.ssm_alpha.weight': '5f3c2bd0e0b246a06c1e2c7927ec0fd7776164f06e844607c9a05a98dec5a072',
    'blk.0.attn_qkv.weight': 'ea76f5f82dd23081f0ded7cf30cd834c80159025b869327541275a1f9c3852db',
    'blk.0.ssm_a': '9f7ba1bb4cd1279b23e5e64a6b9fc64cb2530f9f7790c3376eaa77f90f5946ad',
    'blk.0.ssm_beta.weight': '81cf1d00fd2ec265e53c814c1f19378514f0a202c1dd0f5ae3812b87a6b46d65',
    'blk.0.ssm_dt.bias': '29c9394e85df2ad2fb5e7aaa18c1c0e2dc3b0b39f775640b85554f5e69ea80a6',
    'blk.0.ssm_norm.weight': '8b51ece7e812b72c556fa4540e4ce46ead78c137b11c2dbdace07f238f85b36c',
    'blk.0.ssm_conv1d.weight': '86a4640cfc294de8dd913421a3670a679032dc73324984ac16ccd37a99ba807b',
    'blk.0.ssm_out.weight': 'c88f5bd1bb94131ed5136d19bab9e53f65ffacf6144b227e0044caaf7aad774b',
    'blk.3.attn_k.weight': 'f982a09769ad26a983159a09049e20464a35df4bee12a610a85f41cb091348d2',
    'blk.3.attn_q.weight': '5e376877f505efba2f2382103a6b6a614715cb8a9f6649255453bcd065f79c24',
    'blk.3.attn_q_norm.weight': '5fcde32a0447477e2ee5abab51c9f7c61aab2d3abc51d7153bbeb5dce452acb9',
    'blk.3.attn_v.weight': '8a8101a76989dc1f5a3e092faa5b56fc68da11fca622fc310fd4c47b30185d31',
    'blk.3.attn_k_norm.weight': 'd50d149bd840708117471d1533498f249bb9bd04e24115da9950a13d3a606c49',
    'blk.3.attn_output.weight': '382cf8df51281a223a59fd7aaee48782ddeb8cefba7369f14603c8aa1a2786b7',
}
GDN = ['attn_qkv.weight', 'attn_gate.weight', 'ssm_alpha.weight', 'ssm_beta.weight',
       'ssm_dt.bias', 'ssm_a', 'ssm_conv1d.weight', 'ssm_norm.weight', 'ssm_out.weight']
ATTENTION = ['attn_q.weight', 'attn_k.weight', 'attn_v.weight',
             'attn_q_norm.weight', 'attn_k_norm.weight', 'attn_output.weight']
TESTS = [(5, 19), (3, 73)]


def sigmoid(y):
    return 1 / (1 + np.exp(-y))


def silu(y):
    return y * sigmoid(y)


def rms(y, w, eps):
    return y * w / np.sqrt(np.mean(np.square(y), axis=-1, keepdims=True) + eps)


def recurrent(x, tensors, eps):
    # Independently construct a convolution over the whole zero-padded sequence.
    w = lambda n: tensors['blk.0.' + n]
    raw = x @ w('attn_qkv.weight').T
    conv = np.pad(raw, ((3, 0), (0, 0)))
    windows = np.lib.stride_tricks.sliding_window_view(conv, 4, axis=0)
    q, k, v = np.split(silu(np.einsum('tck,ck->tc', windows, w('ssm_conv1d.weight'))), [2048,4096],1)
    # Match the documented GGUF tiling, not the original HF checkpoint interleaving.
    q = np.tile(q.reshape((-1,16,128)),(1,2,1))
    k = np.tile(k.reshape((-1,16,128)),(1,2,1))
    q /= np.sqrt(np.sum(q*q,axis=-1,keepdims=True)+eps)*np.sqrt(128)
    k /= np.sqrt(np.sum(k*k,axis=-1,keepdims=True)+eps)
    v = v.reshape((-1,32,128))
    z = (x @ w('attn_gate.weight').T).reshape((-1,32,128))
    decays = np.exp(np.logaddexp(0, x @ w('ssm_alpha.weight').T + w('ssm_dt.bias')[0])*w('ssm_a')[0])
    beta = sigmoid(x @ w('ssm_beta.weight').T)
    state = np.zeros((32,128,128), dtype=np.float64)
    output, state_values = [], []
    for t in range(len(x)):
        state = state * decays[t,:,None,None]
        delta = (v[t]-np.einsum('hkv,hk->hv',state,k[t]))*beta[t,:,None]
        state = state + np.einsum('hk,hv->hkv',k[t],delta)
        head = np.einsum('hkv,hk->hv',state,q[t])
        gated = (rms(head,w('ssm_norm.weight')[0],eps)*silu(z[t])).ravel()
        output.append((w('ssm_out.weight') @ gated).tolist())
        state_values.append(state.ravel()[np.arange(731,len(state.ravel()),2593)].tolist())
    return dict(output=output, state=state_values,
                history=[conv[t+1:t+4].ravel()[np.arange(113,24576,357)].tolist() for t in range(len(x))])


def attention(x,tensors,eps,rope_base):
    # Oracle uses a whole-prefix causal attention matrix, not incremental KV.
    w = lambda n: tensors['blk.3.' + n]
    q,gate = np.split((x @ w('attn_q.weight').T).reshape((-1,16,512)),2,-1)
    k=(x @ w('attn_k.weight').T).reshape((-1,2,256))
    v=(x @ w('attn_v.weight').T).reshape((-1,2,256))
    phase=np.arange(len(x))[:,None]*(rope_base ** (-np.arange(0,64,2)/64))[None,:]
    def rotate(y,gamma):
        y = rms(y,gamma[0],eps)
        unit = (y[:,:,:32] + 1j*y[:,:,32:64])*np.exp(1j*phase[:,None,:])
        return np.concatenate([unit.real,unit.imag,y[:,:,64:]],axis=-1)
    q=rotate(q,w('attn_q_norm.weight'))
    k=rotate(k,w('attn_k_norm.weight'))
    ke=np.repeat(k,8,axis=1)
    ve=np.repeat(v,8,axis=1)
    scores=np.einsum('thd,shd->hts',q,ke)/np.sqrt(256)
    scores=np.where(np.arange(len(x))[:,None]>=np.arange(len(x))[None,:],scores,-np.inf)
    weights=np.exp(scores-np.max(scores,axis=-1,keepdims=True))
    weights /= weights.sum(axis=-1,keepdims=True)
    out=np.einsum('hts,shd->thd',weights,ve)*sigmoid(gate)
    return dict(output=(out.reshape((-1,4096)) @ w('attn_output.weight').T).tolist(),
                key=k.reshape((-1,512)).tolist(),value=v.reshape((-1,512)).tolist())


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('output', type=Path)
    args=p.parse_args()
    args.output.mkdir()
    model=args.output/'range-backed.gguf'
    prefix=FETCH(0,SOURCE['PREFIX_BYTES'])
    VERIFY(prefix,SOURCE['PREFIX_SHA'],'GGUF header')
    with model.open('xb') as f:
        f.write(prefix)
        f.truncate(SOURCE['FILE_BYTES'])
    reader=GGUFReader(model)
    if reader.data_offset>len(prefix) or reader.fields['general.architecture'].contents()!='qwen35moe':
        raise ValueError('unexpected or incomplete independently checked GGUF manifest')
    names={t.name:t for t in reader.tensors}
    items=[names[f'blk.{layer}.{suffix}'] for layer, suffixes in ((0,GDN),(3,ATTENTION)) for suffix in suffixes]
    def load(t):
        cols=int(t.shape[0]); rows=int(np.prod(t.shape[1:],dtype=np.int64))
        data=FETCH(t.data_offset,t.n_bytes)
        VERIFY(data,PINS[t.name],t.name)
        return t,data,rows,cols
    decoded={}
    coverage=[]
    with ThreadPoolExecutor(3) as pool, model.open('r+b') as out:
        for t,data,rows,cols in pool.map(load,items):
            out.seek(t.data_offset); out.write(data)
            coverage.append([t.data_offset,t.data_offset+t.n_bytes])
            decoded[t.name]=MATRIX(t,data,rows,cols,t.n_bytes//rows).astype(np.float64)
    eps=reader.fields['qwen35moe.attention.layer_norm_rms_epsilon'].contents()
    rope_base=reader.fields['qwen35moe.rope.freq_base'].contents()
    cases=[]
    for count, seed in TESTS:
        x=np.array([ [((i*(53+2*t)+19+seed+t*13)%127-63)/128 for i in range(2048)] for t in range(count)],dtype=np.float64)
        cases.append(dict(input=x.tolist(),gdn=recurrent(x,decoded,eps),attention=attention(x,decoded,eps,rope_base)))
    with (args.output/'oracle.json').open('x',encoding='utf-8') as out:
        json.dump(dict(coverage=coverage,cases=cases),out,separators=(',', ':'),allow_nan=False)
    print('Recurrent and causal attention oracle generated:',len(decoded),'pinned tensor spans;',sum(b-a for a,b in coverage),'bytes excluding prefix; sequences',[n for n,_ in TESTS],flush=True)


if __name__=='__main__':
    main()
