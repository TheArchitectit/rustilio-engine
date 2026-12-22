#!/usr/bin/env python3
"""Resumable independent FP64 oracle for the 40 Qwen3.6 base decoder blocks."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import runpy
import time

from gguf import GGUFReader
import numpy as np

ROOT=Path(__file__).parent
FIRST=runpy.run_path(str(ROOT/'qwen36-block-oracle.py'))
MIXER=FIRST['MIXER']
SOURCE=FIRST['SOURCE']
FETCH,VERIFY,MATRIX=(SOURCE[x] for x in ('fetch','verify','matrix'))
RMS,RECURRENCE,SILU,SIGMOID=(FIRST[x] for x in ('RMS','RECURRENCE','SILU','SIGMOID'))
SHARED,ROUTED=(FIRST[x] for x in ('SHARED','ROUTED'))
TOKENS=[760,6511]

def write_json(path,obj):
    tmp=path.with_name(path.name+'.tmp')
    with tmp.open('w',encoding='utf-8') as f:
        json.dump(obj,f,separators=(',',':'),allow_nan=False)
    tmp.replace(path)

def spec_pins(path):
    result={}
    if not path.is_file(): raise ValueError(f'missing span pin manifest {path.name}')
    for line in path.read_text(encoding='ascii').splitlines():
        if line.startswith('#'): continue
        name,i,digest,n=line.split('\t'); key=f'{name}:{i}'
        if key in result or len(digest)!=64 or int(n)<1: raise ValueError(f'bad pin {key}')
        result[key]=(digest,int(n))
    return result

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('dir',type=Path)
    parser.add_argument('--through',type=int,default=40,help='number of completed layers desired')
    parser.add_argument('--audit-ranges',action='store_true',help='verify every cached range before a replay')
    args=parser.parse_args()
    if not 0<=args.through<=40: parser.error('through must be between 0 and 40')
    path=args.dir
    carrier=path/'range-backed.gguf'
    progress=path/'progress.json'
    manifest=spec_pins(ROOT/'qwen36-base-ranges.tsv')
    known={f'{name}:0':h for name,h in MIXER['PINS'].items()}
    known.update({f'{name}:{first}':h for (name,first),h in SOURCE['MOE_PINS'].items()})
    known.update({f'{name}:{first}':h for (name,first),h in FIRST['PINS'].items()})
    known.update({key:val[0] for key,val in spec_pins(ROOT/'qwen36-stack-ranges.tsv').items()})
    # The full-base pin file adds only spans absent from established exact proofs.
    if known.keys() & manifest.keys(): raise ValueError('base pin file overlaps prior proof pins')
    known.update({key:value[0] for key,value in manifest.items()})
    first=not carrier.exists()
    if first:
        path.mkdir(exist_ok=True)
        prefix=FETCH(0,SOURCE['PREFIX_BYTES']); VERIFY(prefix,SOURCE['PREFIX_SHA'],'header')
        with carrier.open('xb') as f: f.write(prefix); f.truncate(SOURCE['FILE_BYTES'])
        state=dict(blocks=[],coverage={},mat=None)
    else:
        with carrier.open('rb') as f: prefix=f.read(SOURCE['PREFIX_BYTES'])
        VERIFY(prefix,SOURCE['PREFIX_SHA'],'header')
        with progress.open(encoding='utf-8') as f: state=json.load(f)
    reader=GGUFReader(carrier)
    arch=reader.fields['general.architecture'].contents()
    if arch!='qwen35moe' or reader.data_offset>len(prefix): raise ValueError('wrong architecture or index')
    eps=reader.fields[arch+'.attention.layer_norm_rms_epsilon'].contents()
    rope=reader.fields[arch+'.rope.freq_base'].contents()
    tensors={t.name:t for t in reader.tensors}
    coverage=state['coverage']
    if args.audit_ranges:
        if first or len(state['blocks'])!=40 or not manifest.keys() <= coverage.keys():
            raise ValueError('the full cached proof and pinned spans are required')
        with (path/'oracle.json').open(encoding='utf-8') as fh: oracle=json.load(fh)
        if oracle['coverage'] != [v[:2] for v in coverage.values()] or oracle['blocks']!=state['blocks'] or oracle['ids']!=TOKENS:
            raise ValueError('cached range attestation and oracle journal differ')
        with carrier.open('rb') as fh:
            for label,(a,b,digest) in coverage.items():
                name,first_row=label.rsplit(':',1); t=tensors[name]
                stride=t.n_bytes//int(np.prod(t.shape[1:],dtype=np.int64))
                if (known.get(label)!=digest or a!=t.data_offset+int(first_row)*stride or b<=a or
                    (b-a)%stride or b>t.data_offset+t.n_bytes or (label in manifest and manifest[label][1]!=b-a)):
                    raise ValueError(f'cached verification mismatch {label}')
                fh.seek(a); VERIFY(fh.read(b-a),digest,label)
        print('Audited pinned prefix and',len(coverage),'real cached ranges;',sum(b-a for a,b,_ in coverage.values()),'packed bytes',flush=True)
        return
    def get(req):
        name,start,rows=req; t=tensors[name]
        if rows is None: rows=int(np.prod(t.shape[1:],dtype=np.int64))
        offset,n,cols,stride=SOURCE['row_range'](t,start,rows)
        label=f'{name}:{start}'; pin=known.get(label)
        if label in manifest and n!=manifest[label][1]: raise ValueError(f'bad packed span length {label}')
        if not pin: raise ValueError(f'no independently pinned range {label}')
        for attempt in range(3):
            try:
                packed=FETCH(offset,n)
            except (OSError,ValueError):
                if attempt==2: raise
                time.sleep(attempt+1)
            else: break
        digest=pin
        VERIFY(packed,digest,label)
        arr=MATRIX(t,packed,rows,cols,stride).astype(np.float32,copy=False)
        return (label,offset,packed,arr,digest)
    def install(f,item):
        key,offset,packed,arr,digest=item
        if key in coverage: raise ValueError(f'duplicate payload {key}')
        f.seek(offset); f.write(packed)
        coverage[key]=(offset,offset+len(packed),digest)
        return (key,arr)
    with ThreadPoolExecutor(6) as pool,carrier.open('r+b') as f:
        def load(reqs): return dict(install(f,item) for item in pool.map(get,reqs))
        if first:
            w=load([('token_embd.weight',token,1) for token in TOKENS]); x=np.asarray([w[f'token_embd.weight:{i}'][0] for i in TOKENS],dtype=np.float64)
            state['mat']=x.tolist(); write_json(progress,state)
        else: x=np.asarray(state['mat'],dtype=np.float64)
        for layer in range(len(state['blocks']),args.through):
            stem=f'blk.{layer}.'
            attention=(layer%4==3)
            suffixes=MIXER['ATTENTION' if attention else 'GDN']
            fixed=[(stem+name,0,None) for name in suffixes]
            fixed.extend((stem+name,0,1) for name in ('attn_norm.weight','post_attention_norm.weight'))
            fixed.append((stem+'ffn_gate_inp.weight',0,256))
            fixed.extend((stem+name,start,rows) for name,start,rows in SHARED)
            w=load(fixed)
            prefix_for_oracle='blk.3.' if attention else 'blk.0.'
            mix={prefix_for_oracle+name:w.pop(f'{stem}{name}:0') for name in suffixes}
            z=RMS(x,w[stem+'attn_norm.weight:0'][0],eps)
            mixed=MIXER['attention'](z,mix,eps,rope) if attention else RECURRENCE(z,mix,eps)
            residual=x+np.asarray(mixed['output'])
            del mix
            h=RMS(residual,w[stem+'post_attention_norm.weight:0'][0],eps)
            logit=h @ w[stem+'ffn_gate_inp.weight:0'].T
            ordering=np.argsort(-logit,axis=1,kind='stable')
            ordered_logits=np.take_along_axis(logit,ordering,axis=1)
            margins=ordered_logits[:,7]-ordered_logits[:,8]
            if min(margins)<1e-4: raise ValueError(f'too-small independent route cutoff {margins} at layer {layer}')
            top=ordering[:,:8]
            chosen=np.take_along_axis(logit,top,axis=1)
            route=np.exp(chosen-chosen.max(axis=1,keepdims=True));route/=route.sum(axis=1,keepdims=True)
            w.update(load([(stem+name,int(i)*r,r) for i in np.unique(top) for name,r in ROUTED]))
            def ffn(keys,y):
                a,b,c=(w[key] for key in keys)
                return c @ (SILU(a @ y)*(b @ y))
            outputs=[]
            for j,row in enumerate(h):
                shared=float(SIGMOID(w[stem+'ffn_gate_inp_shexp.weight:0'][0] @ row))
                values=shared*ffn([f'{stem}{name}:0' for name,_,_ in SHARED[:3]],row)
                for i,p in zip(top[j],route[j]):
                    values+=p*ffn([f'{stem}{name}:{int(i)*r}' for name,r in ROUTED],row)
                outputs.append(values+residual[j])
            x=np.asarray(outputs,dtype=np.float64)
            denied=coverage[f'{stem}ffn_down_exps.weight:{int(top[-1,-1])*2048}'][:2]
            witness=dict(output=x.tolist(),ids=top.tolist(),weights=route.tolist(),margins=margins.tolist(),denied=denied)
            state['blocks'].append(witness);state['mat']=x.tolist()
            f.flush();write_json(progress,state)
            print(f'layer {layer:02}: {len(np.unique(top))} experts cutoff {min(margins):.9g}',flush=True)
        if len(state['blocks'])==40:
            name='output_norm.weight:0'
            if name in coverage:
                lo,hi,d=coverage[name];f.seek(lo);norm=f.read(hi-lo);VERIFY(norm,d,name)
                gamma=MATRIX(tensors['output_norm.weight'],norm,1,2048,len(norm))[0]
            else: gamma=load([('output_norm.weight',0,1)])[name][0]
            normalized=RMS(x,gamma,eps).tolist()
            f.flush();write_json(progress,state)
            if not manifest.keys() <= coverage.keys(): raise ValueError('unused packed range from base proof pin file')
            write_json(path/'oracle.json',dict(ids=TOKENS,blocks=state['blocks'],normalized=normalized,coverage=[v[:2] for v in coverage.values()]))
            print('Base oracle complete',len(coverage),'ranges',sum(hi-lo for lo,hi,_ in coverage.values()),'packed bytes; physically allocated',carrier.stat().st_blocks*512,flush=True)
if __name__=='__main__': main()
