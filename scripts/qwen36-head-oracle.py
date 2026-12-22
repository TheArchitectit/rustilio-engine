#!/usr/bin/env python3
"""Full FP64 vocabulary head reference from the verified Qwen3.6 base-prefix case."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import runpy
import urllib.request

from gguf import GGUFReader
import numpy as np
from tokenizers import Tokenizer

ROOT=Path(__file__).parent
SOURCE=runpy.run_path(str(ROOT/'qwen36-gguf-oracle.py'))
FETCH,VERIFY,MATRIX=(SOURCE[x] for x in ('fetch','verify','matrix'))
ROWS=4096
PROMPT='The capital'
TOKENIZER_URL='https://huggingface.co/Qwen/Qwen3.6-35B-A3B/resolve/345d467b117d1fd5eda9b879a5988de9ae5f47a7/tokenizer.json'
TOKENIZER_SHA='5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42'
TOKENIZER_BYTES=12_807_982

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('root',type=Path)
    p.add_argument('--cached',action='store_true',help='use previously fetched but reverified output tiles')
    args=p.parse_args()
    root=args.root
    PINS={}
    for line in (ROOT/'qwen36-head-ranges.tsv').read_text(encoding='ascii').splitlines():
        if line.startswith('#'): continue
        start,count,digest=line.split('\t');start=int(start)
        if start in PINS or len(digest)!=64: raise ValueError('duplicate or invalid output row pin')
        PINS[start]=(int(count),digest)
    with (root/'oracle.json').open(encoding='utf-8') as f: base=json.load(f)
    if len(base['blocks'])!=40 or base['ids']!=[760,6511]: raise ValueError('missing exact base-prefix source')
    hidden=np.asarray(base['normalized'],dtype=np.float64)
    tfile=root/'tokenizer.json'
    if not tfile.exists():
        with urllib.request.urlopen(TOKENIZER_URL,timeout=55) as response:
            if response.status!=200: raise ValueError('tokenizer fetch failed')
            data=response.read(TOKENIZER_BYTES+1)
        if len(data)!=TOKENIZER_BYTES: raise ValueError('tokenizer asset length mismatch')
        VERIFY(data,TOKENIZER_SHA,'tokenizer.json')
        tfile.write_bytes(data)
    pay=tfile.read_bytes()
    if len(pay)!=TOKENIZER_BYTES: raise ValueError('tokenizer asset length mismatch')
    VERIFY(pay,TOKENIZER_SHA,'tokenizer.json')
    tokenizer=Tokenizer.from_file(str(tfile))
    tokens=tokenizer.encode(PROMPT,add_special_tokens=False).ids
    if tokens!=base['ids'] or tokenizer.get_vocab_size()!=248070:
        raise ValueError('tokenizer input differs from checked base prefix')
    pack=root/'range-backed.gguf'
    with pack.open('rb') as f: prefix=f.read(SOURCE['PREFIX_BYTES'])
    VERIFY(prefix,SOURCE['PREFIX_SHA'],'GGUF header')
    reader=GGUFReader(pack)
    tensor=next(t for t in reader.tensors if t.name=='output.weight')
    if list(tensor.shape)!=[2048,248320]: raise ValueError('unexpected output matrix shape')
    token_field=reader.fields['tokenizer.ggml.tokens']
    def gguf_token(i): return token_field.parts[token_field.data[i]].tobytes().decode('utf-8')
    if any(gguf_token(i)!=tokenizer.id_to_token(i) for i in tokens): raise ValueError('input token does not match GGUF table')
    def tile(first):
        count=min(ROWS,248320-first)
        at,n,cols,stride=SOURCE['row_range'](tensor,first,count)
        if args.cached:
            with pack.open('rb') as source:
                source.seek(at);packed=source.read(n)
        else: packed=FETCH(at,n)
        checked_count,digest=PINS[first]
        if checked_count!=count or len(packed)!=n: raise ValueError('incorrect packed output row count')
        VERIFY(packed,digest,f'output rows {first}..{first+count}')
        weights=MATRIX(tensor,packed,count,cols,stride).astype(np.float64)
        return first,count,at,packed,(weights @ hidden.T).T
    all_logits=np.empty((2,248320),dtype=np.float64)
    spans=[]
    starts=list(range(0,248320,ROWS))
    if set(starts)!=set(PINS): raise ValueError('missing or extra output row tile pin')
    with ThreadPoolExecutor(5) as pool,pack.open('r+b') as out:
        for first,count,at,packed,logits in pool.map(tile,starts):
            if not args.cached:
                out.seek(at);out.write(packed)
            spans.append((at,at+len(packed)))
            all_logits[:,first:first+count]=logits
    if not np.isfinite(all_logits).all(): raise ValueError('nonfinite vocabulary logit')
    ranking=np.argsort(-all_logits,axis=1,kind='stable')[:,:5]
    ids=ranking[:,0].tolist()
    for i in ids:
        if not tokenizer.id_to_token(i) or gguf_token(i)!=tokenizer.id_to_token(i): raise ValueError('greedy winner is not matching raw token text')
    top_vals=np.take_along_axis(all_logits,ranking,axis=1)
    gaps=(top_vals[:,0]-top_vals[:,1]).tolist()
    decoded=[tokenizer.decode([i],skip_special_tokens=False) for i in ids]
    print('Prompt',repr(PROMPT),tokens,'greedy IDs',ids,'pieces',decoded,'top gaps',gaps,'head packed bytes',sum(b-a for a,b in spans),flush=True)
    with (root/'head-oracle.json').open('w',encoding='utf-8') as out:
        json.dump(dict(prompt=PROMPT,tokens=tokens,ids=ids,decoded=decoded,logits=all_logits.tolist(),ranking=ranking.tolist(),gaps=gaps,coverage=spans),out,separators=(',',':'),allow_nan=False)
if __name__=='__main__': main()
