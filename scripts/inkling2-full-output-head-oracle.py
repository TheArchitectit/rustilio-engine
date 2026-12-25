#!/usr/bin/env python3
"""Independent complete Inkling unpadded CPU vocabulary scores on controlled input rows."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
from gguf.quants import dequantize
import numpy as np

root = Path(__file__).parent
spec = importlib.util.spec_from_file_location('swa',root/'inkling2-swa-oracle.py')
swa = importlib.util.module_from_spec(spec); spec.loader.exec_module(swa)
PINS = root/'inkling2-full-output-head-ranges.tsv'
FIXTURE = '831a4296e73fad3dd80909159f50203a6aaf19c5e055095fb9ca2261f370ad9f'
COUNT, H = 200058, 2304
PICKS = (0, 4)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('sampled_proof',type=Path)
    parser.add_argument('output',type=Path)
    parser.add_argument('--retained-ranges',type=Path)
    a=parser.parse_args()
    prefix=(a.sampled_proof/'prefix.bin').read_bytes()
    shape, kind, start, width=swa.index(prefix)['output.weight']
    stride,r=divmod(width,shape[1]); assert shape==[H,201024] and kind==swa.KINDS.Q8_0 and not r and stride==2448
    fixture=(a.sampled_proof/'oracle.json').read_bytes(); swa.pin.pin(fixture,FIXTURE,'controlled inputs provenance')
    before=json.loads(fixture)
    x=np.asarray([before['cases'][i]['normalized'] for i in PICKS],np.float32)
    assert x.shape==(len(PICKS),H) and np.isfinite(x).all()
    table=[(int(at),int(n),sha) for line in PINS.read_text().splitlines() if line and not line.startswith('#') for at,n,sha in [line.split()]]
    assert [(at,n) for at,n,_ in table] == [(start+i*stride,min(4096,COUNT-i)*stride) for i in range(0,COUNT,4096)]
    a.output.mkdir(parents=True,exist_ok=True)
    (a.output/'prefix.bin').write_bytes(prefix)
    weights_hash=hashlib.sha256(); y=np.empty((len(PICKS),COUNT),np.float32)
    with (a.output/'output-rows.gguf-region').open('wb') as carrier:
        for at,n,sha in table:
            raw=swa.pin.fetch(at,n) if a.retained_ranges is None else (a.retained_ranges/f'{at}-{n}.bin').read_bytes()
            assert len(raw)==n; swa.pin.pin(raw,sha,(at,n)); weights_hash.update(raw)
            carrier.seek(at); carrier.write(raw)
            i=(at-start)//stride; rows=n//stride
            dense=swa.bf16(dequantize(np.frombuffer(raw,np.uint8).reshape(rows,stride),kind))
            products=x.astype(np.float64) @ dense.T
            y[:,i:i+rows]=30*np.tanh(products/30)
    assert np.isfinite(y).all()
    serial={}
    for name,array in [('input.f32le',x),('scores.f32le',y)]:
        raw=array.astype('<f4').tobytes(); (a.output/name).write_bytes(raw); serial[name]=hashlib.sha256(raw).hexdigest()
    tops = np.argsort(-y, axis=1,kind='stable')[:,:2]
    ans={'picks':PICKS,'vocab':COUNT,'cols':H,'top':tops.tolist(),'margin':[float(row[ids[0]]-row[ids[1]]) for row,ids in zip(y,tops,strict=True)],'digest':serial,'packed_output_sha256':weights_hash.hexdigest()}
    (a.output/'oracle.json').write_text(json.dumps(ans,sort_keys=True,indent=2)+'\n'); print(json.dumps(ans,sort_keys=True))

if __name__=='__main__':
    main()
