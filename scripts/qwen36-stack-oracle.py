#!/usr/bin/env python3
"""Independent Qwen3.6 prefix [0..3] proof, full CPU reference between every layer."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import runpy

from gguf import GGUFReader
import numpy as np

ROOT = Path(__file__).parent
FIRST = runpy.run_path(str(ROOT / 'qwen36-block-oracle.py'))
MIXER = FIRST['MIXER']
SOURCE = FIRST['SOURCE']
FETCH, VERIFY, MATRIX = (SOURCE[x] for x in ('fetch', 'verify', 'matrix'))
RMS, RECURRENCE, SILU, SIGMOID = (FIRST[x] for x in ('RMS','RECURRENCE','SILU','SIGMOID'))
ATTENTION = MIXER['attention']
SHARED, ROUTED = (FIRST[x] for x in ('SHARED','ROUTED'))
TOKENS = [[760,6511,314],[2010,4138]]


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('output',type=Path)
    args=p.parse_args()
    args.output.mkdir()
    model=args.output/'range-backed.gguf'
    prefix=FETCH(0,SOURCE['PREFIX_BYTES'])
    VERIFY(prefix,SOURCE['PREFIX_SHA'],'GGUF header')
    with model.open('xb') as f:
        f.write(prefix); f.truncate(SOURCE['FILE_BYTES'])
    reader=GGUFReader(model)
    arch=reader.fields['general.architecture'].contents()
    if reader.data_offset>len(prefix) or arch!='qwen35moe': raise ValueError('unexpected manifest')
    eps=reader.fields[arch+'.attention.layer_norm_rms_epsilon'].contents()
    rope_base=reader.fields[arch+'.rope.freq_base'].contents()
    tensors={t.name:t for t in reader.tensors}
    by_kind={}
    for tensor in tensors.values():
        item=by_kind.setdefault(str(int(tensor.tensor_type)),dict(tensors=0,encoded_bytes=0))
        item['tensors']+=1
        item['encoded_bytes']+=tensor.n_bytes
    def dense_mixer_totals(layers):
        matrix_names=({'attn_qkv.weight','attn_gate.weight','ssm_alpha.weight','ssm_beta.weight','ssm_out.weight'},
                      {'attn_q.weight','attn_k.weight','attn_v.weight','attn_output.weight'})
        dense=[t for t in tensors.values() if t.name.startswith('blk.')
               for _,layer,suffix in [t.name.split('.',2)] if int(layer)<layers
               and suffix in matrix_names[int(int(layer)%4==3)]]
        return dict(matrices=len(dense),encoded_bytes=sum(t.n_bytes for t in dense),
                    resident_fp32_weight_bytes=sum(int(np.prod(t.shape,dtype=np.int64))*4 for t in dense))
    accounting=dict(encoded_by_ggml_type=by_kind,logical_object_bytes=SOURCE['FILE_BYTES'],
                    tensor_payload_bytes=sum(t.n_bytes for t in tensors.values()),
                    index_and_header_bytes=reader.data_offset,
                    all_base_dense_mixers=dense_mixer_totals(40),prefix_dense_mixers=dense_mixer_totals(4))
    corpus=[dict(ids=ids, steps=[[] for _ in ids]) for ids in TOKENS]
    known={(n,0):h for n,h in MIXER['PINS'].items()}
    known.update(SOURCE['MOE_PINS']); known.update(FIRST['PINS'])
    extra={}
    for line in (ROOT/'qwen36-stack-ranges.tsv').read_text(encoding='ascii').splitlines():
        if line.startswith('#'): continue
        name,first,digest,count=line.split('\t')
        key=(name,int(first))
        if key in known or key in extra or len(digest)!=64 or int(count)<1:
            raise ValueError(f'invalid or duplicate span pin {key}')
        extra[key]=(digest,int(count))
    coverage={}

    def decode(req):
        name,first,count=req
        t=tensors[name]
        if count is None: count=int(np.prod(t.shape[1:],dtype=np.int64))
        begin,n_bytes,cols,stride=SOURCE['row_range'](t,first,count)
        key=(name,first)
        digest=known.get(key)
        if key in extra:
            digest,expected=extra[key]
            if expected!=n_bytes: raise ValueError(f'packed row length differs for {key}')
        if digest is None: raise ValueError(f'missing range pin {key}')
        data=FETCH(begin,n_bytes)
        VERIFY(data,digest,str(key))
        # All supported decoded weight values are exactly representable as FP32;
        # FP64 inputs promote every projection, without retaining FP64 expert copies.
        return key,begin,data,MATRIX(t,data,count,cols,stride).astype(np.float32,copy=False)

    def install(output,item):
        key,begin,data,mat=item
        if key in coverage: raise ValueError(f'duplicate packed span {key}')
        output.seek(begin); output.write(data)
        coverage[key]=(begin,begin+len(data))
        return (key,mat)

    with ThreadPoolExecutor(6) as pool, model.open('r+b') as f:
        embeddings=dict(install(f,r) for r in pool.map(decode,[('token_embd.weight',t,1) for seq in TOKENS for t in seq]))
        inputs=[np.asarray([embeddings[('token_embd.weight',i)][0] for i in ids],dtype=np.float64) for ids in TOKENS]
        for layer in range(4):
            stem=f'blk.{layer}.'
            mixer_names=MIXER['GDN' if layer<3 else 'ATTENTION']
            fixed=[(stem+name,0,None) for name in mixer_names]
            fixed += [(stem+n,0,1) for n in ('attn_norm.weight','post_attention_norm.weight')]
            fixed += [(stem+'ffn_gate_inp.weight',0,256)]
            fixed += [(stem+name,first,rows) for name,first,rows in SHARED]
            weights=dict(install(f,r) for r in pool.map(decode,fixed))
            # Numeric reference functions express the operator layout via these
            # names; only alias the verified current layer's weight arrays.
            base = 'blk.0.' if layer<3 else 'blk.3.'
            mix_weights={base+name:weights.pop((stem+name,0)) for name in mixer_names}
            router=weights[(stem+'ffn_gate_inp.weight',0)]
            intermediates=[]; experts=set()
            for x in inputs:
                norm=RMS(x,weights[(stem+'attn_norm.weight',0)][0],eps)
                mixed=RECURRENCE(norm,mix_weights,eps) if layer<3 else ATTENTION(norm,mix_weights,eps,rope_base)
                residual=x+np.asarray(mixed['output'])
                hidden=RMS(residual,weights[(stem+'post_attention_norm.weight',0)][0],eps)
                logits=hidden @ router.T
                order=np.argsort(-logits,axis=1,kind='stable')
                rank_values=np.take_along_axis(logits,order,axis=1)
                margins=rank_values[:,7]-rank_values[:,8]
                if min(margins)<1e-4: raise ValueError(f'layer {layer} expert margin too small: {margins}')
                top=order[:,:8]; experts.update(top.ravel().tolist())
                intermediates.append((mixed,hidden,residual,logits,top,margins))
            del mix_weights
            reqs=[(stem+name,expert*rows,rows) for expert in sorted(experts) for name,rows in ROUTED]
            weights.update(install(f,r) for r in pool.map(decode,reqs))
            def apply_expert(keys,x):
                w_gate,w_up,w_down=(weights[k] for k in keys)
                return w_down @ (SILU(w_gate @ x)*(w_up @ x))
            next_inputs=[]
            for case,(mixed,hidden,residual,logits,top,margins) in zip(corpus,intermediates):
                next_x=[]
                for j,x in enumerate(hidden):
                    ids=list(map(int,top[j]))
                    selected=logits[j,ids]; probs=np.exp(selected-max(selected)); probs/=probs.sum()
                    sw=float(SIGMOID(weights[(stem+'ffn_gate_inp_shexp.weight',0)][0] @ x))
                    moe=sw*apply_expert([(stem+name,0) for name,_,_ in SHARED[:3]],x)
                    for i,p in zip(ids,probs):
                        moe+=p*apply_expert([(stem+name,i*r) for name,r in ROUTED],x)
                    out=moe+residual[j]
                    denied=coverage[(stem+'ffn_down_exps.weight',ids[-1]*2048)]
                    state={name:values[j] for name,values in mixed.items() if name!='output'}
                    case['steps'][j].append(dict(output=out.tolist(),mixer=mixed['output'][j],moe=moe.tolist(),
                                                 ids=ids,prob=probs.tolist(),margin=float(margins[j]),denied=denied,**state))
                    next_x.append(out)
                next_inputs.append(np.asarray(next_x))
            inputs=next_inputs
            print(f'Layer {layer} ({"recurrent" if layer<3 else "attention"}): {len(experts)} unique experts, cutoff margin {min(float(min(x[-1])) for x in intermediates):.9g}',flush=True)
            del weights
    if not extra.keys() <= coverage.keys(): raise ValueError('unused stack range pin')
    with (args.output/'oracle.json').open('x',encoding='utf-8') as f:
        json.dump(dict(coverage=list(coverage.values()),cases=corpus,memory=accounting),f,separators=(',',':'),allow_nan=False)
    stat=model.stat()
    if hasattr(stat,'st_blocks'): print('Proof carrier: logical bytes',stat.st_size,'filesystem allocated bytes',stat.st_blocks*512,flush=True)
    print('Four-block proof:',len(coverage),'ranges;',sum(b-a for a,b in coverage.values()),'bytes without prefix',flush=True)


if __name__=='__main__':
    main()
