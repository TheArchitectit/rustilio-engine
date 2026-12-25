#!/usr/bin/env python3
"""Real answer-only packed Qwen prefix, evaluated independently of the HTTP adapter."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import runpy

import numpy as np
from tokenizers import Tokenizer

ROOT=Path(__file__).parent
CHAT=runpy.run_path(str(ROOT/'qwen36-chat-prefill-oracle.py'))
REF,SRC,BASE,HEAD,WRITE=(CHAT[k] for k in ('REF','SRC','BASE','HEAD','WRITE'))
VERIFY,FETCH,MATRIX=(CHAT[k] for k in ('VERIFY','FETCH','MATRIX'))


def read(file):
    return json.loads(file.read_text(encoding='utf-8'))


def main(args):
    root=args.root
    pins=REF['enum_pins']()
    purpose='answer-stream' if args.feedback else 'answer'
    for name in ('qwen36-chat-prefill','qwen36-chat-continuation','qwen36-answer','qwen36-answer-stream'):
        manifest=ROOT/f'{name}-ranges.tsv'
        if manifest.exists():
            data={k:v[0] for k,v in BASE['spec_pins'](manifest).items()}
            if pins.keys() & data.keys():
                raise ValueError(f'overlapping pin table: {manifest.name}')
            pins.update(data)
    sources=[('compact',SRC['PREFIX_BYTES']),('chat',0),('chat-feedback',0),('answer',0)]
    if args.feedback:
        sources.append((purpose,0))
    overlay=root/f'ranges-{purpose}.bin'
    spanmap=root/f'ranges-{purpose}.json'
    overlay.touch(exist_ok=True)
    cache={}; logical=[]; extra=[]
    with (root/'ranges-compact.bin').open('rb') as src:
        prefix=src.read(SRC['PREFIX_BYTES'])
    VERIFY(prefix,SRC['PREFIX_SHA'],'packed prefix')
    tensors,eps,rope,eos,labels=REF['indexes'](prefix,root)
    for name,cursor in sources:
        path=root/f'ranges-{name}.bin'
        rows=read(root/f'ranges-{name}.json') if name!=purpose or spanmap.exists() else []
        if name==purpose:
            extra=rows
        with path.open('rb') as f:
            for p,a,n,key,digest in rows:
                if p!=cursor or n<=0 or a<0 or a+n>SRC['FILE_BYTES'] or key in cache:
                    raise ValueError(f'invalid compact coordinates {key}')
                tensor,row=key.rsplit(':',1)
                stride=SRC['row_range'](tensors[tensor],0,1)[3]
                count,remain=divmod(n,stride)
                if remain or SRC['row_range'](tensors[tensor],int(row),count)[:2]!=(a,n):
                    raise ValueError(f'wrong logical span {key}')
                if pins.get(key)!=digest and not (args.derive and key not in pins and path==overlay):
                    raise ValueError(f'unpinned compact range {key}')
                if args.audit and path==overlay:
                    f.seek(p);VERIFY(f.read(n),digest,key)
                cache[key]=(path,p,a,n,digest)
                logical.append((a,a+n))
                cursor+=n
        size=path.stat().st_size
        if size!=cursor:
            if path==overlay and size>cursor and not args.audit:
                with path.open('r+b') as f:f.truncate(cursor)
            else:
                raise ValueError(f'wrong length {path.name}')
    logical.sort()
    if any(b[0]<a[1] for a,b in zip(logical,logical[1:])):
        raise ValueError('overlapping logical ranges')
    if args.audit:
        print(f'Verified {len(extra)} answer-only spans; overlay bytes={overlay.stat().st_size}',flush=True)
        return
    data=read(root/'chat-oracle.json')
    case=next(c for c in data['cases'] if c['name']=='first-no-thinking')
    raw_tokenizer=(root/'tokenizer.json').read_bytes()
    VERIFY(raw_tokenizer,HEAD['TOKENIZER_SHA'],'official tokenizer')
    tok=Tokenizer.from_buffer(raw_tokenizer)
    ids=tok.encode(case['rendered'],add_special_tokens=False).ids
    if ids!=case['ids'] or len(ids)!=13 or data['stop_ids']!=[eos,248044] or case['enable_thinking']:
        raise ValueError('wrong independently rendered no-thinking prompt')
    seed=read(root/'answer-oracle.json') if args.feedback else None
    if seed and (seed['ids']!=ids or seed['layers']!=40 or seed['winner'] in data['stop_ids'] or seed['winner']!=int(np.argmax(seed['logits']))):
        raise ValueError('missing independently computed answer-only first token')
    path_ids=ids+([seed['winner']] if seed else [])
    progress=root/f'{purpose}-progress.json'
    state=read(progress) if progress.exists() else dict(ids=ids,input_ids=path_ids,layers=0,hidden=None,logits=None)
    if state['ids']!=ids or state.get('input_ids',ids)!=path_ids:
        raise ValueError('stale answer case')

    def get(req):
        name,first,rows=req;t=tensors[name]
        if rows is None: rows=int(np.prod(t.shape[1:],dtype=np.int64))
        a,n,cols,stride=SRC['row_range'](t,first,rows);key=f'{name}:{first}'
        old=cache.get(key)
        if old is None:
            if key not in pins and not args.derive:
                raise ValueError(f'unpinned answer-only range {key}')
            b=FETCH(a,n); h=pins.get(key) or hashlib.sha256(b).hexdigest()
        else:
            path,p,where,length,h=old
            if (where,length)!=(a,n):
                raise ValueError(f'wrong answer-only span size {key}')
            with path.open('rb') as f:
                f.seek(p);b=f.read(n)
        VERIFY(b,h,key)
        return key,a,b,h,MATRIX(t,b,rows,cols,stride).astype(np.float32,copy=False),old

    if state['logits'] is None:
        with ThreadPoolExecutor(6) as pool,overlay.open('ab') as out:
            def load(requests):
                loaded={}
                for key,a,b,h,m,old in pool.map(get,requests):
                    if old is None:
                        p=out.tell();out.write(b)
                        extra.append((p,a,len(b),key,h));cache[key]=(overlay,p,a,len(b),h)
                    loaded[key]=m
                out.flush()
                return loaded
            def checkpoint(layer,x):
                state.update(layers=layer,hidden=x.tolist())
                WRITE(spanmap,extra);WRITE(progress,state)
                print(f'Answer-only prefix layer {layer-1:02}: {len(extra)} new spans',flush=True)
            last=CHAT['prefix_hidden'](path_ids,state['layers'],state['hidden'],args.through,eps,rope,load,checkpoint)
            if state['layers']==40:
                logits,order=CHAT['full_logits'](last,eps,load,get,pool)
                winner=int(order[0]); gap=float(logits[winner]-logits[order[1]])
                if gap<=1e-4 or labels[winner]!=tok.id_to_token(winner):
                    raise ValueError('uncertain independent answer token')
                ended=winner in data['stop_ids']
                tokens=([seed['winner']] if seed else [])+([] if ended else [winner])
                state.update(logits=logits.tolist(),ranking=order.tolist(),winner=winner,gap=gap,tokens=tokens,text=tok.decode(tokens,skip_special_tokens=False),finish_reason='stop' if ended else 'length',completion_tokens=len(tokens))
                WRITE(progress,state)
                print('Independent answer-only token:',winner,repr(state['text']),state['finish_reason'],'gap',gap,flush=True)  # guardrails-allow PREVENT-003: false positive — the print label word "token" matches the credential regex across string boundaries; no credential here
    if state['logits'] is not None:
        WRITE(root/f'{purpose}-oracle.json',state)
    if args.derive:
        lines=['# Tensor\tFirst row\tSHA-256\tEncoded bytes']
        for _,_,n,k,h in sorted(extra,key=lambda r:r[3]):
            if k not in pins:
                name,row=k.rsplit(':',1)
                lines.append(f'{name}\t{row}\t{h}\t{n}')
        (root/f'{purpose}-new-pins.tsv').write_text('\n'.join(lines)+'\n',encoding='ascii')


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('root',type=Path)
    p.add_argument('--through',type=int,default=40)
    p.add_argument('--feedback',action='store_true',help='use the independent first answer prediction as the second-step input')
    m=p.add_mutually_exclusive_group()
    m.add_argument('--derive',action='store_true')
    m.add_argument('--audit',action='store_true')
    args=p.parse_args()
    if not 1<=args.through<=40:
        p.error('--through must be between 1 and 40')
    main(args)
