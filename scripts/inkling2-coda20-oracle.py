#!/usr/bin/env python3
"""Independent packed layer-20 SWA + MoE coda continuation on controlled layer-19 coda banks."""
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
PINS=Path(__file__).with_name('inkling2-coda20-ranges.tsv')
CODA19_SHA = 'd68ea55bce03271bfa42f218da09ba022173a1f38e01ac8b45a97685825bff2d'


def mix(states,query):
    normalized=first.rms(np.stack(states)); scores=normalized @ query / np.sqrt(H)
    weights=np.exp(scores-scores.max());weights/=weights.sum()
    return weights, weights @ normalized


def run(physical, prior_sha, pins, prior_dir, output_dir, retained_dir=None):
    """Evaluate one Q8_0 interior visit against an earlier pinned oracle."""
    if physical not in (20, 21, 22, 23):
        raise ValueError('unsupported unscaled coda visit')
    prior=prior_dir.resolve(strict=True); out=output_dir.resolve()
    retained_dir=retained_dir.resolve(strict=True) if retained_dir else None
    if out == prior or (retained_dir and out == retained_dir):
        raise ValueError('output must not replace prior or retained proof inputs')
    if out.exists() and (not out.is_dir() or any(out.iterdir())):
        raise ValueError('output must be a new or empty directory')
    prefix=(prior/'prefix.bin').read_bytes(); ix=swa.index(prefix); out.mkdir(parents=True,exist_ok=True)
    (out/'prefix.bin').write_bytes(prefix)
    pinned={(int(s),int(n)):sha for text in pins.read_text().splitlines() if text and not text.startswith('#') for s,n,sha in [text.split()]}
    raw=(prior/'oracle.json').read_bytes(); swa.pin.pin(raw,prior_sha,f'independent layer {physical-1}')
    trace=json.loads(raw)
    if trace['ids']!=swa.IDS or trace['physical_layer']!=physical-1: raise ValueError('incorrect preceding coda proof')
    states=[]
    for row in trace['paths']:
        states.append(np.asarray([*row['depth_states'][:4],row['hidden']],np.float32).astype(np.float64))
    def desc(name,begin=0,size=None):
        (cols,*shape),kind,start,extent=ix[f'blk.{physical}.{name}']; rows=int(np.prod(shape)); stride,rem=divmod(extent,rows); size=rows if size is None else size
        assert not rem and size > 0 and begin + size <= rows
        return (start+begin*stride,size*stride,kind,size,stride,cols)
    def acquire(req):
        at,n,*_=req
        if retained_dir:
            off=retained[at,n]
            with (retained_dir/'ranges.bin').open('rb') as f: f.seek(off); raw=f.read(n)
        else:
            raw=swa.pin.fetch(at,n)
        assert len(raw)==n
        swa.pin.pin(raw,pinned[at,n],(at,n))
        return raw
    retained={(at,n):off for at,n,off,_ in json.loads((retained_dir/'oracle.json').read_text())['ranges']} if retained_dir else {}
    assertions = ('attn_res_query.weight','ffn_res_query.weight','ffn_norm.weight','ffn_post_conv.weight','ffn_gate_inp.weight',
                  'exp_probs_b.bias')
    is_global = physical == 23
    attention_names = swa.NAMES
    if is_global:
        attention_names = tuple(n for n in attention_names if n != 'attn_norm.weight') + (
            'attn_q_inp_norm.weight','attn_k_inp_norm.weight','attn_v_inp_norm.weight',
            'attn_k_conv_proj.weight','attn_v_conv_proj.weight',
        )
    names=[*attention_names,*assertions]; ranges=[]
    with (out/'ranges.bin').open('wb') as f, ThreadPoolExecutor(max_workers=6) as ex:
        def decode(req,raw,*,expert=False):
            at,n,kind,rows,stride,cols=req
            ranges.append((at,n,f.tell(),hashlib.sha256(raw).hexdigest())); f.write(raw)
            data=dequantize(np.frombuffer(raw,np.uint8).reshape(rows,stride),kind).reshape(rows,cols)
            return swa.bf16(data) if kind==swa.KINDS.Q8_0 and not expert else data.astype(np.float64)
        requests=[desc(n) for n in names]; w={n:decode(r,b) for n,r,b in zip(names,requests,ex.map(acquire,requests),strict=True)}
        if is_global:
            queries = w['attn_res_query.weight']
            assert queries.shape == (3,H)
            mixes = [[mix(row,query) for query in queries] for row in states]
            attn_weights = [np.stack([weights for weights,_ in cases]) for cases in mixes]
            attn_input = [np.stack([vector for _,vector in cases]) for cases in mixes]
            global_trace = stack.global_attention(attn_input,w,trace_raw_value=True)
            after_attention = [row['attention'] for row in global_trace]
        else:
            attn_weights,attn_input=zip(*(mix(row,w['attn_res_query.weight'][0]) for row in states),strict=True)
            after_attention=stack.attention(attn_input,w)
        paths=[]; experts={}
        for pos,(incoming,attn) in enumerate(zip(states,after_attention,strict=True)):
            bank=incoming[:4]; residual=incoming[4]+attn
            weights,mixed=mix([*bank,residual],w['ffn_res_query.weight'][0]); inp=first.rms(mixed)*w['ffn_norm.weight'][0]
            logits=w['ffn_gate_inp.weight'] @ inp
            prob=first.sig(logits); scores=prob+w['exp_probs_b.bias'][0]; order=np.argsort(-scores,kind='stable')
            ids=order[:K]; route=8*prob[ids]/(prob[ids].sum()+1e-20)
            for e, gain in zip(ids,route,strict=True): experts.setdefault(int(e),[]).append((pos,gain))
            paths.append(dict(depth_states=incoming, attention_mix=attn_weights[pos], attention_in=attn_input[pos], attention=attn, attention_residual=residual,
                              mlp_mix=weights, mlp_in=inp, router=logits, experts=ids, route=route, moe=np.zeros(H),
                              cutoff=float(scores[order[K-1]]-scores[order[K]])))
            if is_global:
                row = global_trace[pos]
                paths[-1].update({k: value for k,value in row.items() if k != 'attention'})
        req=[desc(name,e*rows,rows) for e in sorted(experts) for name,rows in [('ffn_gate_up_exps.weight',2*F),('ffn_down_exps.weight',H)]]
        weights=iter(decode(r,raw,expert=True) for r,raw in zip(req,ex.map(acquire,req),strict=True))
        for e,slots in sorted(experts.items()):
            gu,dn=next(weights),next(weights)
            inps=np.stack([paths[pos]['mlp_in'] for pos,_ in slots],axis=1)
            g,u=np.split(gu@inps,2,axis=0)
            act=4*np.tanh(g/4)*first.sig(g)*(25*np.tanh(u/25)); y=dn@act
            for j,(pos,gain) in enumerate(slots): paths[pos]['moe']+=y[:,j]*gain
        hist=[]
        for path in paths:
            path['post']=stack.conv(path['moe'],hist,w['ffn_post_conv.weight'])
            path['hidden']=path['attention_residual']+path['post']
            for k,v in path.items():
                if isinstance(v,np.ndarray): path[k]=v.tolist()
    ranges.sort(); table={(at,n):sha for at,n,_,sha in ranges}
    if pinned!=table or len(table)!=len(ranges):
        raise ValueError('actual coverage does not match the pin table')
    obj={'ids':swa.IDS,'physical_layer':physical,'paths':paths,'ranges':ranges}
    raw=(json.dumps(obj,allow_nan=False,separators=(',',':'))+'\n').encode(); (out/'oracle.json').write_bytes(raw)
    print(f'layer {physical} / {len(paths)} controlled positions / {len(experts)} distinct experts / {len(ranges)} exact spans / {sum(n for _,n,_,_ in ranges)} bytes / SHA-256 {hashlib.sha256(raw).hexdigest()}')

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('prior',type=Path);p.add_argument('output',type=Path)
    p.add_argument('--retained',type=Path); a=p.parse_args()
    try:
        run(20,CODA19_SHA,PINS,a.prior,a.output,a.retained)
    except ValueError as err:
        p.error(str(err))


if __name__=='__main__':
    main()
