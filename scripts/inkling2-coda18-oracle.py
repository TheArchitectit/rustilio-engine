#!/usr/bin/env python3
"""Independent packed layer-18 SWA + MoE coda entry on explicit controlled banks."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib.util
import json
from pathlib import Path
from gguf import dequantize
import numpy as np

spec = importlib.util.spec_from_file_location('inkling_stack',Path(__file__).with_name('inkling2-static-oracle.py'))
stack=importlib.util.module_from_spec(spec); spec.loader.exec_module(stack)
swa=stack.swa; first=stack.first; H,F,K=stack.H,stack.F,stack.K
PINS=Path(__file__).with_name('inkling2-coda18-ranges.tsv')
FIXTURE = {
    'layer':'f3cdec71ead8b464d60be067a435334b66d579124fb7476bc0dc35132e2c8470',
    'global':'59a7e67f04729198c44c44600eebd5e51f2762905aded4ebb54c05962ca5a1a7',
    'core-global':'1c7db3ea1087e02202f8583b5e4ee79c5f4f6a1eabaa5bf7f7fb9833d5a38eb4',
    'final-global':'a09e2d786dfad706d681f6b159372992f5ded8e7c1b93b77079e60d527099474',
}


def mix(states,query):
    normalized=first.rms(np.stack(states)); scores=normalized @ query / np.sqrt(H)
    weights=np.exp(scores-scores.max());weights/=weights.sum()
    return weights, weights @ normalized


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('prior',type=Path);p.add_argument('output',type=Path)
    p.add_argument('--retained',type=Path); a=p.parse_args()
    prior=a.prior.resolve(strict=True); out=a.output.resolve()
    prior_dirs={prior, *((prior/key).resolve() for key in ('swa',*FIXTURE))}
    if out in prior_dirs or (a.retained and out==a.retained.resolve(strict=True)):
        p.error('output must not replace prior or retained proof inputs')
    if out.exists() and (not out.is_dir() or any(out.iterdir())):
        p.error('output must be a new or empty directory')
    prefix=(prior/'swa/prefix.bin').read_bytes(); ix=swa.index(prefix); out.mkdir(parents=True,exist_ok=True)
    (out/'prefix.bin').write_bytes(prefix)
    pinned={(int(s),int(n)):sha for text in PINS.read_text().splitlines() if text and not text.startswith('#') for s,n,sha in [text.split()]}
    earlier={}
    for key,sha in FIXTURE.items():
        body=(a.prior/key/'oracle.json').read_bytes(); swa.pin.pin(body,sha,key); earlier[key]=json.loads(body)
        if earlier[key]['ids']!=swa.IDS: raise ValueError('incorrect controlled positions')
    states=[]
    for i,row in enumerate(earlier['layer']['paths']):
        v=[row['embedding'],*[earlier[name]['layers'][0][i]['hidden'] for name in ('global','core-global','final-global')]]
        states.append(np.asarray(v,np.float32).astype(np.float64))
    def desc(name,begin=0,size=None):
        (cols,*shape),kind,start,extent=ix['blk.18.'+name]; rows=int(np.prod(shape)); stride,rem=divmod(extent,rows); size=rows if size is None else size
        assert not rem and size > 0 and begin + size <= rows
        return (start+begin*stride,size*stride,kind,size,stride,cols)
    def acquire(req):
        at,n,*_=req
        if a.retained:
            off=retained[at,n]
            with (a.retained/'ranges.bin').open('rb') as f: f.seek(off); raw=f.read(n)
        else:
            raw=swa.pin.fetch(at,n)
        assert len(raw)==n
        swa.pin.pin(raw,pinned[at,n],(at,n))
        return raw
    retained={(at,n):off for at,n,off,_ in json.loads((a.retained/'oracle.json').read_text())['ranges']} if a.retained else {}
    assertions = ('attn_res_query.weight','ffn_res_query.weight','ffn_norm.weight','ffn_post_conv.weight','ffn_gate_inp.weight',
                  'exp_probs_b.bias','ffn_gate_up_exps.scale','ffn_down_exps.scale')
    names=[*swa.NAMES,*assertions]; ranges=[]
    with (out/'ranges.bin').open('wb') as f, ThreadPoolExecutor(max_workers=6) as ex:
        def decode(req,raw):
            at,n,kind,rows,stride,cols=req
            ranges.append((at,n,f.tell(),hashlib.sha256(raw).hexdigest())); f.write(raw)
            data=dequantize(np.frombuffer(raw,np.uint8).reshape(rows,stride),kind).reshape(rows,cols)
            return swa.bf16(data) if kind==swa.KINDS.Q8_0 else data.astype(np.float64)
        requests=[desc(n) for n in names]; w={n:decode(r,b) for n,r,b in zip(names,requests,ex.map(acquire,requests),strict=True)}
        attn_weights,attn_input=zip(*(mix(row,w['attn_res_query.weight'][0]) for row in states),strict=True)
        after_attention=stack.attention(attn_input,w)
        paths=[]; experts={}
        for pos,(bank,attn) in enumerate(zip(states,after_attention,strict=True)):
            weights,mixed=mix([*bank,attn],w['ffn_res_query.weight'][0]); inp=first.rms(mixed)*w['ffn_norm.weight'][0]
            logits=w['ffn_gate_inp.weight'] @ inp
            prob=first.sig(logits); scores=prob+w['exp_probs_b.bias'][0]; order=np.argsort(-scores,kind='stable')
            ids=order[:K]; route=8*prob[ids]/(prob[ids].sum()+1e-20)
            for e, gain in zip(ids,route,strict=True): experts.setdefault(int(e),[]).append((pos,gain))
            paths.append(dict(depth_states=bank, attention_mix=attn_weights[pos], attention_in=attn_input[pos], attention=attn,
                              mlp_mix=weights, mlp_in=inp, router=logits, experts=ids, route=route, moe=np.zeros(H),
                              cutoff=float(scores[order[K-1]]-scores[order[K]])))
        req=[desc(name,e*rows,rows) for e in sorted(experts) for name,rows in [('ffn_gate_up_exps.weight',2*F),('ffn_down_exps.weight',H)]]
        weights=iter(decode(r,raw) for r,raw in zip(req,ex.map(acquire,req),strict=True))
        for e,slots in sorted(experts.items()):
            gu,dn=next(weights),next(weights)
            inps=np.stack([paths[pos]['mlp_in'] for pos,_ in slots],axis=1)
            g,u=np.split((gu@inps)*w['ffn_gate_up_exps.scale'][0,e],2,axis=0)
            act=4*np.tanh(g/4)*first.sig(g)*(25*np.tanh(u/25)); y=(dn@act)*w['ffn_down_exps.scale'][0,e]
            for j,(pos,gain) in enumerate(slots): paths[pos]['moe']+=y[:,j]*gain
        hist=[]
        for path in paths:
            path['post']=stack.conv(path['moe'],hist,w['ffn_post_conv.weight'])
            path['hidden']=path['attention']+path['post']
            for k,v in path.items():
                if isinstance(v,np.ndarray): path[k]=v.tolist()
    ranges.sort(); table={(at,n):sha for at,n,_,sha in ranges}
    if pinned!=table or len(table)!=len(ranges):
        raise ValueError('actual coverage does not match the pin table')
    obj={'ids':swa.IDS,'physical_layer':18,'paths':paths,'ranges':ranges}
    raw=(json.dumps(obj,allow_nan=False,separators=(',',':'))+'\n').encode(); (out/'oracle.json').write_bytes(raw)
    print(f'layer 18 / {len(paths)} controlled positions / {len(experts)} distinct experts / {len(ranges)} exact spans / {sum(n for _,n,_,_ in ranges)} bytes / SHA-256 {hashlib.sha256(raw).hexdigest()}')

if __name__=='__main__':
    main()
