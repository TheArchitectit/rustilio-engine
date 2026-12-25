#!/usr/bin/env python3
"""Resume the independent exact Qwen3.6 chat reference through genuine feedback IDs."""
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
REF, SRC, BASE, HEAD, WRITE = (CHAT[x] for x in ('REF','SRC','BASE','HEAD','WRITE'))
VERIFY, FETCH, MATRIX = (CHAT[x] for x in ('VERIFY','FETCH','MATRIX'))
MAX_NEW=3


def read(path):
    return json.loads(path.read_text(encoding='utf-8'))


def run(args):
    root=args.root
    pins=REF['enum_pins']()
    for pin_file in ('qwen36-chat-prefill-ranges.tsv','qwen36-chat-continuation-ranges.tsv'):
        manifest=ROOT/pin_file
        if manifest.exists():
            data={k:v[0] for k,v in BASE['spec_pins'](manifest).items()}
            if pins.keys() & data.keys():
                raise ValueError(f'overlap in {pin_file}')
            pins.update(data)
    compact=root/'ranges-compact.bin'
    chat=root/'ranges-chat.bin'
    overlay=root/'ranges-chat-feedback.bin'
    mapfile=root/'ranges-chat-feedback.json'
    progress=root/'chat-feedback-progress.json'
    overlay.touch(exist_ok=True)
    old=read(root/'ranges-compact.json'); middle=read(root/'ranges-chat.json'); new=read(mapfile) if mapfile.exists() else []
    with compact.open('rb') as f:
        prefix=f.read(SRC['PREFIX_BYTES'])
    VERIFY(prefix,SRC['PREFIX_SHA'],'packed prefix')
    tensors,eps,rope,eos,labels=REF['indexes'](prefix,root)
    cache={}
    logical=[]
    for path,records,cursor in [(compact,old,SRC['PREFIX_BYTES']),(chat,middle,0),(overlay,new,0)]:
        with path.open('rb') as f:
            for p,a,n,k,digest in records:
                if p!=cursor or n<=0 or a<0 or a+n>SRC['FILE_BYTES'] or k in cache:
                    raise ValueError(f'invalid compact range {k}')
                name,first=k.rsplit(':',1)
                _,_,_,stride=SRC['row_range'](tensors[name],0,1)
                count,rem=divmod(n,stride)
                if rem or SRC['row_range'](tensors[name],int(first),count)[:2]!=(a,n):
                    raise ValueError(f'logical range disagrees with GGUF {k}')
                if pins.get(k)!=digest and not (args.derive and k not in pins and path==overlay):
                    raise ValueError(f'unpinned range {k}')
                if args.audit and path==overlay:
                    f.seek(p); VERIFY(f.read(n),digest,k)
                cursor+=n
                cache[k]=(path,p,a,n,digest)
                logical.append((a,a+n))
        size=path.stat().st_size
        if size!=cursor:
            if path==overlay and size>cursor and not args.audit:
                with path.open('r+b') as f:
                    f.truncate(cursor)
            else:
                raise ValueError(f'wrong checked physical length for {path.name}')
    logical.sort()
    if any(b[0]<a[1] for a,b in zip(logical,logical[1:])):
        raise ValueError('overlapping verified logical extents')
    if args.audit:
        print(f'Verified {len(new)} exact chat feedback ranges, {overlay.stat().st_size} added packed bytes',flush=True)
        return

    known_chat=read(root/'chat-oracle.json')
    seed=read(root/'chat-prefill-oracle.json')
    raw=next(c for c in known_chat['cases'] if c['name']=='first-thinking')
    raw_tokenizer=(root/'tokenizer.json').read_bytes()
    VERIFY(raw_tokenizer,HEAD['TOKENIZER_SHA'],'official tokenizer')
    tokenizer=Tokenizer.from_buffer(raw_tokenizer)
    ids=tokenizer.encode(raw['rendered'],add_special_tokens=False).ids
    stops=known_chat['stop_ids']
    if ids!=seed['ids'] or len(ids)!=11 or stops!=[eos,248044]:
        raise ValueError('chat case does not match independently checked template/packed stop policy')
    scores=np.asarray(seed['logits'])
    if scores.shape!=(248320,) or not np.isfinite(scores).all() or seed['layers']!=40 or int(np.argmax(scores))!=seed['winner']:
        raise ValueError('missing independent all-layer chat seed')
    guessed=seed['winner']
    state=read(progress) if progress.exists() else dict(prompt=ids,tokens=[] if guessed in stops else [guessed],layers=0,hidden=None,reached_eos=guessed in stops,predictions=[dict(logits=seed['logits'],winner=guessed,ranking=seed['ranking'],gap=seed['gap'])])
    if state['prompt']!=ids:
        raise ValueError('progress does not match fixed chat case')

    def finish():
        tokens=state['tokens']
        for i in tokens:
            if labels[i]!=tokenizer.id_to_token(i):
                raise ValueError(f'raw tokenizer disagrees with pack for token {i}')
        text=tokenizer.decode(tokens,skip_special_tokens=False)
        stop='Eos' if state['reached_eos'] else 'TokenLimit'
        short=tokens[:2]
        short_stop='Eos' if state['reached_eos'] and len(tokens)<2 else 'ContextLimit'
        WRITE(root/'chat-feedback-oracle.json',dict(ids=ids,tokens=tokens,text=text,stop=stop,context_tokens=short,context_text=tokenizer.decode(short,skip_special_tokens=False),context_stop=short_stop, predictions=state['predictions'],stop_ids=stops))
        print('Actual independent chat continuation:',tokens,repr(text),stop,flush=True)
    if state['reached_eos'] or len(state['tokens'])>=MAX_NEW:
        finish()
        return

    def get(req):
        name,first,num=req; t=tensors[name]
        if num is None:
            num=int(np.prod(t.shape[1:],dtype=np.int64))
        at,n,cols,stride=SRC['row_range'](t,first,num)
        k=f'{name}:{first}'
        seen=cache.get(k)
        if seen is None:
            if k not in pins and not args.derive:
                raise ValueError(f'unpinned feedback range {k}')
            packed=FETCH(at,n); digest=pins.get(k) or hashlib.sha256(packed).hexdigest()
        else:
            path,p,a,nn,digest=seen
            if (a,nn)!=(at,n):
                raise ValueError(f'wrong feedback span size {k}')
            with path.open('rb') as f:
                f.seek(p);packed=f.read(n)
        VERIFY(packed,digest,k)
        return k,at,packed,digest,MATRIX(t,packed,num,cols,stride).astype(np.float32,copy=False),seen

    with ThreadPoolExecutor(6) as pool, overlay.open('ab') as out:
        def load(requests):
            result={}
            for k,a,b,d,m,seen in pool.map(get,requests):
                if seen is None:
                    p=out.tell();out.write(b)
                    cache[k]=(overlay,p,a,len(b),d)
                    new.append((p,a,len(b),k,d))
                result[k]=m
            out.flush()
            return result
        def checkpoint(layer,h):
            state.update(layers=layer,hidden=h.tolist())
            WRITE(mapfile,new);WRITE(progress,state)
            print(f'Chat feedback {len(state["tokens"])} layer {layer-1:02}; {len(new)} added exact spans',flush=True)
        x=CHAT['prefix_hidden'](ids+state['tokens'],state['layers'],state['hidden'],args.through,eps,rope,load,checkpoint)
        if state['layers']==40:
            values,rank=CHAT['full_logits'](x,eps,load,get,pool)
            token=int(rank[0]); gap=float(values[token]-values[rank[1]])
            if gap<=1e-4:
                raise ValueError('greedy winner not numerically stable')
            state['predictions'].append(dict(logits=values.tolist(),winner=token,ranking=rank.tolist(),gap=gap))
            state.update(layers=0,hidden=None,reached_eos=token in stops)
            if not state['reached_eos']:
                state['tokens'].append(token)
            WRITE(mapfile,new);WRITE(progress,state)
            print('Independent feedback winner:',token,'gap',gap,flush=True)  # guardrails-allow PREVENT-003: false positive — the variable name "token" next to quoted args matches the credential regex; no credential here
    if args.derive:
        lines=['# Tensor\tFirst row\tSHA-256\tEncoded bytes']
        for _,_,n,key,h in sorted(new,key=lambda r:r[3]):
            if key not in pins:
                name,start=key.rsplit(':',1)
                lines.append(f'{name}\t{start}\t{h}\t{n}')
        (root/'chat-feedback-new-pins.tsv').write_text('\n'.join(lines)+'\n',encoding='ascii')
    if state['reached_eos'] or len(state['tokens'])>=MAX_NEW:
        finish()


if __name__=='__main__':
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument('root',type=Path)
    cli.add_argument('--through',type=int,default=40)
    mode=cli.add_mutually_exclusive_group()
    mode.add_argument('--audit',action='store_true')
    mode.add_argument('--derive',action='store_true')
    args=cli.parse_args()
    if not 1<=args.through<=40:
        cli.error('--through must be between 1 and 40')
    run(args)
