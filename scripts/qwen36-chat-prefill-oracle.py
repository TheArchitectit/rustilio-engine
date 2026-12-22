#!/usr/bin/env python3
"""Independent real Qwen3.6 text-chat prefix; append new verified source spans separately."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import runpy

import numpy as np
from tokenizers import Tokenizer

ROOT = Path(__file__).parent
REF = runpy.run_path(str(ROOT/'qwen36-greedy-oracle.py'))
SRC, BASE, MIXER, HEAD = (REF[x] for x in ('SRC','BASE','MIXER','HEAD'))
RMS, SILU, SIGMOID, WRITE = (REF[x] for x in ('RMS','SILU','SIGMOID','WRITE'))
FETCH, VERIFY, MATRIX = (SRC[x] for x in ('fetch','verify','matrix'))


def run(args):
    folder = args.root
    pins = REF['enum_pins']()
    span_pins = ROOT/'qwen36-chat-prefill-ranges.tsv'
    if span_pins.exists():
        extra = {k:x[0] for k,x in BASE['spec_pins'](span_pins).items()}
        if pins.keys() & extra.keys():
            raise ValueError('duplicate prior pin')
        pins.update(extra)
    compact = folder/'ranges-compact.bin'
    overlay = folder/'ranges-chat.bin'
    manifest = folder/'ranges-chat.json'
    progress = folder/'chat-prefill-progress.json'
    prior_rows = json.loads((folder/'ranges-compact.json').read_text())
    new_rows = json.loads(manifest.read_text()) if manifest.exists() else []
    expected_end = new_rows[-1][0]+new_rows[-1][2] if new_rows else 0
    overlay.touch(exist_ok=True)
    with overlay.open('r+b') as out:
        if out.seek(0,2)<expected_end:
            raise ValueError('overlay truncated')
        if out.tell()>expected_end:
            if args.audit:
                raise ValueError('overlay contains unindexed trailing data')
            out.truncate(expected_end)
    cache = {key:(f,start,logical,n,h) for f,rows in [(compact,prior_rows),(overlay,new_rows)] for start,logical,n,key,h in rows}
    if len(cache)!=len(prior_rows)+len(new_rows):
        raise ValueError('duplicate range key')
    with compact.open('rb') as src:
        prefix=src.read(SRC['PREFIX_BYTES'])
    VERIFY(prefix,SRC['PREFIX_SHA'],'prefix')
    tensors,eps,rope,eos,_=REF['indexes'](prefix,folder)
    logical_end=0
    for _,logical,n,key,h in sorted(prior_rows+new_rows,key=lambda r:r[1]):
        if n<=0 or logical<logical_end or logical+n>SRC['FILE_BYTES']:
            raise ValueError(f'overlapping or out-of-range packed spans: {key}')
        logical_end=logical+n
        if h!=pins.get(key) and not (args.derive and key not in pins):
            raise ValueError(f'missing exact proof pin {key}')
    cursor=0
    with overlay.open('rb') as f:
        for start,logical,n,key,h in new_rows:
            name,first=key.rsplit(':',1)
            _,_,_,stride=SRC['row_range'](tensors[name],0,1)
            count,remain=divmod(n,stride)
            if remain or start!=cursor or SRC['row_range'](tensors[name],int(first),count)[:2]!=(logical,n):
                raise ValueError(f'invalid overlay extent: {key}')
            if args.audit:
                f.seek(start); VERIFY(f.read(n),h,key)
            cursor+=n
    if args.audit:
        print(f'Verified {len(new_rows)} exact new overlay spans, {cursor} packed bytes',flush=True)
        return
    chat=json.loads((folder/'chat-oracle.json').read_text())
    ids=next(c['ids'] for c in chat['cases'] if c['name']=='first-thinking')
    if ids!=[248045,846,198,12675,248046,198,248045,74455,198,248068,198]:
        raise ValueError('unexpected independent first-chat input')
    if eos!=chat['stop_ids'][0]:
        raise ValueError('wrong primary EOS')
    state = json.loads(progress.read_text()) if progress.exists() else dict(ids=ids, layers=0, hidden=None, logits=None)
    if state['ids']!=ids:
        raise ValueError('reference progress predates exact prompt')
    def get(req):
        name,first,rows=req
        t=tensors[name]
        if rows is None:
            rows=int(np.prod(t.shape[1:],dtype=np.int64))
        at,n,cols,stride=SRC['row_range'](t,first,rows)
        key=f'{name}:{first}'
        old=cache.get(key)
        if old is None:
            if key not in pins and not args.derive:
                raise ValueError(f'unpinned chat range {key}')
            packed=FETCH(at,n)
            h=pins.get(key) or hashlib.sha256(packed).hexdigest()
        else:
            file,start,logical,length,h=old
            if (at,n)!=(logical,length) or (h!=pins.get(key) and not (args.derive and file==overlay and key not in pins)):
                raise ValueError(f'unverified cached span {key}')
            with file.open('rb') as src:
                src.seek(start)
                packed=src.read(n)
        VERIFY(packed,h,key)
        return key,at,packed,h,MATRIX(t,packed,rows,cols,stride).astype(np.float32,copy=False),old

    if state['logits'] is None:
        with ThreadPoolExecutor(6) as pool,overlay.open('ab') as out:
            def load(reqs):
                w={}
                for key,at,packed,h,m,old in pool.map(get,reqs):
                    w[key]=m
                    if old is None:
                        start=out.tell()
                        out.write(packed)
                        new_rows.append((start,at,len(packed),key,h))
                        cache[key]=(overlay,start,at,len(packed),h)
                out.flush()
                return w
            if state['hidden'] is None:
                em=load([('token_embd.weight',i,1) for i in sorted(set(ids))])
                x=np.asarray([em[f'token_embd.weight:{i}'][0] for i in ids],dtype=np.float64)
            else:
                x=np.asarray(state['hidden'],dtype=np.float64)
            for l in range(state['layers'],args.through):
                stem=f'blk.{l}.'
                a=l%4==3
                suffixes=MIXER['ATTENTION' if a else 'GDN']
                required=[(stem+n,0,None) for n in suffixes]+[(stem+'attn_norm.weight',0,1),(stem+'post_attention_norm.weight',0,1),(stem+'ffn_gate_inp.weight',0,256)]
                required.extend((stem+n,i,r) for n,i,r in BASE['SHARED'])
                w=load(required)
                mix={'blk.'+('3.' if a else '0.')+n:w.pop(stem+n+':0') for n in suffixes}
                raw=RMS(x,w[stem+'attn_norm.weight:0'][0],eps)
                y=x+np.asarray((MIXER['attention'](raw,mix,eps,rope) if a else MIXER['recurrent'](raw,mix,eps))['output'])
                del mix
                h=RMS(y,w[stem+'post_attention_norm.weight:0'][0],eps)
                score=h @ w[stem+'ffn_gate_inp.weight:0'].T
                order=np.argsort(-score,axis=1,kind='stable')
                rank=np.take_along_axis(score,order,axis=1)
                if min(rank[:,7]-rank[:,8])<1e-4:
                    raise ValueError(f'near tied selection at layer {l}')
                top=order[:,:8]
                prob=np.exp(rank[:,:8]-rank[:,:1]);prob/=prob.sum(axis=1,keepdims=True)
                w.update(load([(stem+n,int(e)*r,r) for e in np.unique(top) for n,r in BASE['ROUTED']]))
                def expert(names,v):
                    gate,up,down=(w[k] for k in names)
                    return down @ (SILU(gate @ v)*(up @ v))
                result=[]
                for j,row in enumerate(h):
                    shared=float(SIGMOID(w[stem+'ffn_gate_inp_shexp.weight:0'][0] @ row))
                    mo=shared*expert([stem+n+':0' for n,_,_ in BASE['SHARED'][:3]],row)
                    for e,f in zip(top[j],prob[j]):
                        mo+=f*expert([f'{stem}{n}:{int(e)*r}' for n,r in BASE['ROUTED']],row)
                    result.append(y[j]+mo)
                x=np.asarray(result,dtype=np.float64)
                state.update(layers=l+1,hidden=x.tolist())
                WRITE(manifest,new_rows);WRITE(progress,state)
                print(f'Chat prefix, layer {l:02}, {len(new_rows)} added exact spans',flush=True)
            if state['layers']==40:
                norm=load([('output_norm.weight',0,1)])['output_norm.weight:0'][0]
                hidden=RMS(x[-1],norm,eps)
                def score(first):
                    _,_,_,_,matrix,old=get(('output.weight',first,min(HEAD['ROWS'],248320-first)))
                    if old is None:
                        raise ValueError('output tile absent from prior verified proof')
                    return matrix @ hidden
                values=np.concatenate(list(pool.map(score,range(0,248320,HEAD['ROWS']))))
                order=np.argsort(-values,kind='stable')[:5]
                if not np.isfinite(values).all():
                    raise ValueError('nonfinite head')
                state.update(logits=values.tolist(), winner=int(order[0]), ranking=order.tolist(),gap=float(values[order[0]]-values[order[1]]))
                WRITE(progress,state)
                print('Real chat prefix prediction:',state['winner'],'gap',state['gap'],flush=True)
    if state['logits'] is not None:
        tokenizer=Tokenizer.from_file(str(folder/'tokenizer.json'))
        winner=state['winner']
        stop='Eos' if winner in chat['stop_ids'] else 'TokenLimit'
        WRITE(folder/'chat-prefill-oracle.json',dict(state,text=tokenizer.decode([] if stop=='Eos' else [winner],skip_special_tokens=False),stop=stop))
    if args.derive:
        lines=['# Tensor\tFirst row\tSHA-256\tEncoded bytes']
        for _,_,n,key,h in sorted(new_rows,key=lambda r:r[3]):
            if key not in pins:
                name,start=key.rsplit(':',1)
                lines.append(f'{name}\t{start}\t{h}\t{n}')
        (folder/'chat-prefill-new-pins.tsv').write_text('\n'.join(lines)+'\n',encoding='ascii')


if __name__ == '__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('root',type=Path)
    p.add_argument('--through',type=int,default=40)
    mode=p.add_mutually_exclusive_group()
    mode.add_argument('--derive',action='store_true')
    mode.add_argument('--audit',action='store_true')
    a=p.parse_args()
    if not 1<=a.through<=40:
        p.error('--through must be between 1 and 40')
    run(a)
