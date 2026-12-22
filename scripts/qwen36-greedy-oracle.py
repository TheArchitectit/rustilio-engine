#!/usr/bin/env python3
"""Independent real raw-path greedy continuation using checked compact packed ranges."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import runpy
import tempfile

from gguf import GGUFReader
import numpy as np
from tokenizers import Tokenizer

ROOT=Path(__file__).parent
BASE=runpy.run_path(str(ROOT/'qwen36-base-oracle.py'))
HEAD=runpy.run_path(str(ROOT/'qwen36-head-oracle.py'))
SRC, MIXER=BASE['SOURCE'],BASE['MIXER']
FETCH,VERIFY,MATRIX=(SRC[k] for k in ('fetch','verify','matrix'))
RMS,SILU,SIGMOID=(BASE[k] for k in ('RMS','SILU','SIGMOID'))
WRITE=BASE['write_json']
MAX_NEW=3

@dataclass
class Span:
    name:str
    data_offset:int
    n_bytes:int
    shape:tuple
    tensor_type:object

def indexes(prefix,folder):
    # Python's independent GGUF parser expects the original logical length.
    # Only its header is backed here. Copy descriptor metadata, then unlink.
    with tempfile.NamedTemporaryFile(dir=folder) as header:
        header.write(prefix);header.truncate(SRC['FILE_BYTES']);header.flush()
        r=GGUFReader(header.name)
        arch=r.fields['general.architecture'].contents()
        if arch!='qwen35moe' or r.data_offset>len(prefix): raise ValueError('unexpected GGUF layout')
        vocab=r.fields['tokenizer.ggml.tokens']
        decode_labels={i:vocab.parts[j].tobytes().decode('utf-8') for i,j in enumerate(vocab.data)}
        return ({t.name:Span(t.name,t.data_offset,t.n_bytes,tuple(t.shape),t.tensor_type) for t in r.tensors},
                r.fields[arch+'.attention.layer_norm_rms_epsilon'].contents(),r.fields[arch+'.rope.freq_base'].contents(),
                r.fields['tokenizer.ggml.eos_token_id'].contents(),decode_labels)

def enum_pins():
    known={f'{n}:0':h for n,h in MIXER['PINS'].items()}
    known.update({f'{n}:{k}':h for (n,k),h in SRC['MOE_PINS'].items()})
    known.update({f'{n}:{k}':h for (n,k),h in BASE['FIRST']['PINS'].items()})
    for name in ('qwen36-stack-ranges.tsv','qwen36-base-ranges.tsv','qwen36-greedy-ranges.tsv'):
        p=ROOT/name
        if p.exists(): known.update({n:x[0] for n,x in BASE['spec_pins'](p).items()})
    for line in (ROOT/'qwen36-head-ranges.tsv').read_text(encoding='ascii').splitlines():
        if not line.startswith('#'):
            start,_,digest=line.split('\t');known[f'output.weight:{start}']=digest
    return known

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('root',type=Path)
    p.add_argument('--derive',action='store_true')
    p.add_argument('--through',type=int,default=40)
    p.add_argument('--seed-sparse',action='store_true')
    p.add_argument('--audit',action='store_true',help='verify every packed span and both coordinate systems')
    args=p.parse_args(); root=args.root
    if not 1<=args.through<=40: p.error('--through must be between 1 and 40')
    known=enum_pins()
    payload=root/'ranges-compact.bin'
    checked_map=root/'ranges-compact.json'
    if args.seed_sparse:
        pack=root/'range-backed.gguf'
        if payload.exists() or checked_map.exists(): raise ValueError('refusing to replace compact proof')
        with (root/'progress.json').open(encoding='utf-8') as f: base=json.load(f)['coverage']
        with (root/'head-oracle.json').open(encoding='utf-8') as f: fresh=json.load(f)
        head_pins=[l.split('\t') for l in (ROOT/'qwen36-head-ranges.tsv').read_text().splitlines() if not l.startswith('#')]
        for (start,_,digest),(a,b) in zip(head_pins,fresh['coverage'],strict=True): base[f'output.weight:{start}']=[a,b,digest]
        records=[]
        with pack.open('rb') as inp,payload.open('xb') as out:
            data=inp.read(SRC['PREFIX_BYTES']);VERIFY(data,SRC['PREFIX_SHA'],'prefix');out.write(data)
            for key,(a,b,digest) in sorted(base.items(),key=lambda pair:pair[1][0]):
                if known.get(key)!=digest: raise ValueError(f'missing production prior proof pin {key}')
                inp.seek(a);data=inp.read(b-a);VERIFY(data,digest,key)
                records.append((out.tell(),a,b-a,key,digest));out.write(data)
        WRITE(checked_map,records)
        pack.unlink()
    with payload.open('rb') as f: prefix=f.read(SRC['PREFIX_BYTES'])
    VERIFY(prefix,SRC['PREFIX_SHA'],'index prefix')
    tensors,eps,rope,eos,labels=indexes(prefix,root)
    if eos!=248046 or labels[eos]!='<|im_end|>': raise ValueError('unexpected packed primary EOS')
    raw_tokenizer=(root/'tokenizer.json').read_bytes()
    VERIFY(raw_tokenizer,HEAD['TOKENIZER_SHA'],'tokenizer.json')
    tokenizer=Tokenizer.from_buffer(raw_tokenizer)
    prompt=HEAD['PROMPT']; prompt_ids=tokenizer.encode(prompt,add_special_tokens=False).ids
    if prompt_ids!=[760,6511]: raise ValueError('unexpected raw prompt IDs')
    progress=root/'greedy-progress.json'
    state=json.loads(progress.read_text(encoding='utf-8')) if progress.exists() else dict(tokens=[],new_logits=[],round=0,layers=0,hidden=None,margins=[],eos=False)
    records=json.loads(checked_map.read_text(encoding='utf-8'))
    cache={key:(start,off,count,digest) for start,off,count,key,digest in records}
    offset=payload.stat().st_size
    def check_tensor(key,h):
        pin=known.get(key)
        if pin is None and not args.derive: raise ValueError(f'unpinned generation range {key}')
        if pin is not None and pin!=h: raise ValueError(f'identity mismatch {key}')
    def get(req):
        name,first,rows=req;t=tensors[name]
        if rows is None: rows=int(np.prod(t.shape[1:],dtype=np.int64))
        at,n,cols,stride=SRC['row_range'](t,first,rows)
        key=f'{name}:{first}'
        old=cache.get(key)
        if old is None:
            if key not in known and not args.derive: raise ValueError(f'unpinned continuation range {key}')
            data=FETCH(at,n);h=known.get(key) or hashlib.sha256(data).hexdigest()
        else:
            start,old_at,old_n,h=old
            if (at,n)!=(old_at,old_n): raise ValueError(f'cached range extent mismatch {key}')
            with payload.open('rb') as f:f.seek(start);data=f.read(n)
        check_tensor(key,h);VERIFY(data,h,key)
        return key,at,data,MATRIX(t,data,rows,cols,stride).astype(np.float32,copy=False),h,old
    def save(write,chunk):
        key,at,data,matrix,digest,old=chunk
        if old is None:
            start=write.tell();write.write(data)
            cache[key]=(start,at,len(data),digest)
            records.append((start,at,len(data),key,digest))
        return key,matrix
    next_compact=SRC['PREFIX_BYTES']
    if len(cache)!=len(records): raise ValueError('duplicate packed record key')
    physical_end=0
    for start,at,n,key,digest in sorted(records,key=lambda r:r[1]):
        if at<physical_end or n<=0 or at+n>SRC['FILE_BYTES']: raise ValueError('overlapping or empty logical range')
        physical_end=at+n
    with payload.open('rb') as src:
        for start,at,n,key,digest in records:
            if start!=next_compact: raise ValueError('noncontiguous compact range')
            check_tensor(key,digest)
            name,first=key.rsplit(':',1);tensor=tensors[name]
            _,_,_,stride=SRC['row_range'](tensor,0,1)
            count,remain=divmod(n,stride)
            if remain or SRC['row_range'](tensor,int(first),count)[:2]!=(at,n): raise ValueError('invalid logical range extent')
            if args.audit:
                src.seek(start);data=src.read(n);VERIFY(data,digest,key)
                overlap=max(0,min(n,len(prefix)-at))
                if data[:overlap]!=prefix[at:at+overlap]: raise ValueError("conflicting pack prefix overlap")
            next_compact+=n
    if next_compact>offset: raise ValueError('compact index exceeds packed file')
    if next_compact<offset:
        if args.audit: raise ValueError('unindexed trailing compact data')
        # Recover only a local interrupted append, never overlapping live ranges.
        with payload.open('r+b') as src: src.truncate(next_compact)
    if args.audit:
        print(f'Verified prefix and {len(records)} exact packed spans; compact bytes={offset}',flush=True)
        return

    # Start from raw prompt IDs. All three predictions are computed by this
    # evaluator. Future inputs come from its own argmax, never from RUSTILIO.
    def finish():
        for i in prompt_ids+state['tokens']:
            if labels[i]!=tokenizer.id_to_token(i): raise ValueError('raw tokenizer and GGUF disagree on exact generated path')
        text=tokenizer.decode(state['tokens'],skip_special_tokens=False)
        WRITE(root/'generation-oracle.json',dict(ids=prompt_ids,tokens=state['tokens'], prompt=prompt,text=text,stop='Eos' if state['eos'] else 'TokenLimit',context_tokens=state['tokens'][:2],context_stop='ContextLimit',logits=state['new_logits'],gaps=state['margins'],eos=eos))
        print('Complete greedy reference:',repr(text),state['tokens'],len(records),'compact spans',payload.stat().st_size,flush=True)
    if state['eos'] or len(state['tokens'])>=MAX_NEW:
        finish()
        return
    ids=prompt_ids+state['tokens']
    with ThreadPoolExecutor(6) as pool,payload.open('ab') as out:
        def load(requests):
            result=dict(save(out,item) for item in pool.map(get,requests));out.flush();return result
        if state['hidden'] is None:
            em=load([('token_embd.weight',i,1) for i in sorted(set(ids))])
            x=np.asarray([em[f'token_embd.weight:{i}'][0] for i in ids],dtype=np.float64)
        else:x=np.asarray(state['hidden'],dtype=np.float64)
        for l in range(state['layers'],args.through):
            stem=f'blk.{l}.';a=l%4==3
            suffixes=MIXER['ATTENTION' if a else 'GDN']
            required=[(stem+n,0,None) for n in suffixes]+[(stem+'attn_norm.weight',0,1),(stem+'post_attention_norm.weight',0,1),(stem+'ffn_gate_inp.weight',0,256)]
            required.extend((stem+n,i,r) for n,i,r in BASE['SHARED'])
            w=load(required)
            mix={'blk.'+('3.' if a else '0.')+n:w.pop(stem+n+':0') for n in suffixes}
            raw=RMS(x,w[stem+'attn_norm.weight:0'][0],eps)
            mixed=MIXER['attention'](raw,mix,eps,rope) if a else MIXER['recurrent'](raw,mix,eps)
            del mix
            y=x+np.asarray(mixed['output'])
            h=RMS(y,w[stem+'post_attention_norm.weight:0'][0],eps)
            score=h @ w[stem+'ffn_gate_inp.weight:0'].T
            order=np.argsort(-score,axis=1,kind='stable');rank=np.take_along_axis(score,order,axis=1)
            if min(rank[:,7]-rank[:,8])<1e-4: raise ValueError(f'unstable expert cutoff at layer {l}')
            top=order[:,:8];prob=np.exp(rank[:,:8]-rank[:,:1]);prob/=prob.sum(axis=1,keepdims=True)
            w.update(load([(stem+n,int(i)*r,r) for i in np.unique(top) for n,r in BASE['ROUTED']]))
            def ffn(keys,v):
                wg,wu,wd=(w[k] for k in keys)
                return wd @ (SILU(wg @ v)*(wu @ v))
            result=[]
            for j,row in enumerate(h):
                g=float(SIGMOID(w[stem+'ffn_gate_inp_shexp.weight:0'][0] @ row))
                mo=g*ffn([stem+n+':0' for n,_,_ in BASE['SHARED'][:3]],row)
                for i,f in zip(top[j],prob[j]):mo+=f*ffn([f'{stem}{n}:{int(i)*r}' for n,r in BASE['ROUTED']],row)
                result.append(mo+y[j])
            x=np.asarray(result,dtype=np.float64); state['layers']=l+1;state['hidden']=x.tolist();
            WRITE(checked_map,records); WRITE(progress,state)
            print(f'feedback position {len(ids)} layer {l:02}',flush=True)
        if state['layers']==40:
            gamma=load([('output_norm.weight',0,1)])['output_norm.weight:0'][0]
            h=RMS(x[-1],gamma,eps)
            def score(first):
                key,_,_,w,_,old=get(('output.weight',first,min(HEAD['ROWS'],248320-first)))
                if old is None: raise ValueError(f'head tile not in verified seed {key}')
                return w @ h
            logits=np.concatenate(list(pool.map(score,range(0,248320,HEAD['ROWS']))))
            if not np.isfinite(logits).all(): raise ValueError('nonfinite head score')
            first,second=np.argsort(-logits,kind='stable')[:2]
            gap=float(logits[first]-logits[second]);first=int(first)
            if gap<=1e-4: raise ValueError('reference greedy margin too small')
            state['new_logits'].append(logits.tolist());state['margins'].append(gap)
            state.update(round=state['round']+1,layers=0,hidden=None,eos=first==eos)
            if not state['eos']: state['tokens'].append(first)
            WRITE(checked_map,records);WRITE(progress,state)
            print('Independent emitted so far:',state['tokens'],'gap',gap,flush=True)
    if state['eos'] or len(state['tokens'])>=MAX_NEW:
        finish()
    if args.derive:
        lines=['# Tensor\tFirst row\tSHA-256\tEncoded bytes']
        for key,(_,_,n,digest) in sorted(cache.items()):
            if key not in known:
                name,start=key.rsplit(':',1);lines.append(f'{name}\t{start}\t{digest}\t{n}')
        (root/'greedy-new-pins.tsv').write_text('\n'.join(lines)+'\n',encoding='ascii')

if __name__=='__main__': main()
