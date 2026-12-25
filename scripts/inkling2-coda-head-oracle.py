#!/usr/bin/env python3
"""Independent CPU output depth and full vocabulary on the coda-exit oracle."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path

from gguf.quants import dequantize
import numpy as np

ROOT=Path(__file__).parent
spec=importlib.util.spec_from_file_location('swa',ROOT/'inkling2-swa-oracle.py')
swa=importlib.util.module_from_spec(spec)
spec.loader.exec_module(swa)
EXIT_SHA='24bd0f85d1366185680586b51dec9a2225f514f88357c53b141b7da3da17e28d'
SAMPLE_SHA='831a4296e73fad3dd80909159f50203a6aaf19c5e055095fb9ca2261f370ad9f'
FULL_PACKED_SHA='037a50fdb3ccf855cfcb1b7db59eae14c119bb9b163a9d3316cc3f09821964bc'
COUNT,H=200058,2304
PICKS=(0,4)


def pins(file):
    return {(int(at),int(n)):sha for line in (ROOT/file).read_text().splitlines()
            if line and not line.startswith('#') for at,n,sha in [line.split()]}


def rms(x):
    return x / np.sqrt(np.mean(x*x,axis=-1,keepdims=True)+1e-6)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('coda_exit',type=Path)
    parser.add_argument('sampled_head',type=Path)
    parser.add_argument('full_head',type=Path)
    parser.add_argument('output',type=Path)
    args=parser.parse_args()
    ex,sample,full=(p.resolve(strict=True) for p in (args.coda_exit,args.sampled_head,args.full_head))
    out=args.output.resolve()
    if out in (ex,sample,full) or (out.exists() and (not out.is_dir() or any(out.iterdir()))):
        parser.error('output must be a distinct new or empty directory')
    prefix=(ex/'prefix.bin').read_bytes()
    if any((p/'prefix.bin').read_bytes()!=prefix for p in (sample,full)):
        parser.error('coda and head checkpoint prefixes differ')
    ix=swa.index(prefix)
    exit_raw=(ex/'oracle.json').read_bytes(); swa.pin.pin(exit_raw,EXIT_SHA,'independent coda exit')
    trace=json.loads(exit_raw)
    if trace['ids']!=swa.IDS or trace['physical_layer']!=23 or len(trace['paths'])!=5:
        raise ValueError('incorrect coda exit proof')
    sample_raw=(sample/'oracle.json').read_bytes(); swa.pin.pin(sample_raw,SAMPLE_SHA,'retained sampled output head')
    spans={(at,n):(off,sha) for at,n,off,sha in json.loads(sample_raw)['ranges']}
    sample_pins=pins('inkling2-output-head-ranges.tsv')
    with (sample/'ranges.bin').open('rb') as source:
        def read_small(name):
            shape,kind,at,n=ix[name]
            assert shape==[H] and kind==swa.KINDS.F32 and n==H*4
            off,sha=spans[at,n]; assert sha==sample_pins[at,n]
            source.seek(off); raw=source.read(n); swa.pin.pin(raw,sha,name)
            return np.frombuffer(raw,'<f4').astype(np.float64)
        query,norm=map(read_small,('output_res_query.weight','output_norm.weight'))
    cases=[]
    for row in trace['paths']:
        bank=np.asarray([*row['depth_states'][:4],row['hidden']],np.float32).astype(np.float64)
        normalized_bank=rms(bank)
        pred=normalized_bank @ query / np.sqrt(H)
        weights=np.exp(pred-pred.max()); weights/=weights.sum()
        mixed=weights @ normalized_bank
        x=rms(mixed)*norm
        cases.append(dict(depth_weights=weights.tolist(),mixed=mixed.tolist(),normalized=x.tolist()))
    x=np.asarray([cases[i]['normalized'] for i in PICKS],np.float32).astype(np.float64)
    (cols,rows),kind,start,extent=ix['output.weight']
    stride,rem=divmod(extent,rows)
    assert (cols,rows,kind,stride,rem)==(H,201024,swa.KINDS.Q8_0,2448,0)
    tiles=pins('inkling2-full-output-head-ranges.tsv')
    assert list(tiles)==[(start+i*stride,min(4096,COUNT-i)*stride) for i in range(0,COUNT,4096)]
    score=np.empty((len(PICKS),COUNT),np.float32); packed=hashlib.sha256()
    with (full/'output-rows.gguf-region').open('rb') as source:
        for (at,n),sha in tiles.items():
            source.seek(at); raw=source.read(n); swa.pin.pin(raw,sha,(at,n)); packed.update(raw)
            row=(at-start)//stride; nr=n//stride
            w=swa.bf16(dequantize(np.frombuffer(raw,np.uint8).reshape(nr,stride),kind))
            score[:,row:row+nr]=30*np.tanh((x@w.T)/30)
    assert packed.hexdigest()==FULL_PACKED_SHA and np.isfinite(score).all()
    raw=score.astype('<f4').tobytes()
    top=np.argsort(-score,axis=1,kind='stable')[:,:2]
    meta=dict(source_sha=EXIT_SHA,ids=trace['ids'],picks=PICKS,vocabulary=COUNT,
              full_packed_sha=FULL_PACKED_SHA,scores_sha=hashlib.sha256(raw).hexdigest(),
              top=top.tolist(),margin=[float(row[a]-row[b]) for row,(a,b) in zip(score,top,strict=True)],cases=cases)
    data=(json.dumps(meta,allow_nan=False,separators=(',',':'))+'\n').encode()
    out.mkdir(parents=True,exist_ok=True)
    (out/'scores.f32le').write_bytes(raw)
    (out/'oracle.json').write_bytes(data)
    print(f'Complete vocabulary on positions {PICKS}: {top.tolist()}, margins {meta["margin"]}, oracle SHA-256 {hashlib.sha256(data).hexdigest()}')


if __name__=='__main__':
    main()
