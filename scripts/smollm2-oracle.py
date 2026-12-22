#!/usr/bin/env python3
"""Offline independent FP32 oracle; use the versions recorded in docs/smollm2.md."""
import argparse
import hashlib
import json
from pathlib import Path

import torch
from transformers import AutoModelForCausalLM, AutoTokenizer

PROMPTS = ["The capital of France is", "Counting in Spanish: uno, dos, tres,"]
STEPS = 6
PINS = {
    'config.json': '8eb740e8bbe4cff95ea7b4588d17a2432deb16e8075bc5828ff7ba9be94d982a',
    'tokenizer.json': '9ca9acddb6525a194ec8ac7a87f24fbba7232a9a15ffa1af0c1224fcd888e47c',
    'tokenizer_config.json': '4ec77d44f62efeb38d7e044a1db318f6a939438425312dfa333b8382dbad98df',
    'model.safetensors': '5af571cbf074e6d21a03528d2330792e532ca608f24ac70a143f6b369968ab8c',
}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('checkpoint', type=Path)
    p.add_argument('output', type=Path)
    args = p.parse_args()
    for name, digest in PINS.items():
        h = hashlib.sha256()
        with (args.checkpoint / name).open('rb') as f:
            for chunk in iter(lambda: f.read(1 << 20), b''):
                h.update(chunk)
        if h.hexdigest() != digest:
            p.error(f'wrong checkpoint bytes: {name}')
    torch.set_num_threads(2)
    tokenizer = AutoTokenizer.from_pretrained(args.checkpoint, local_files_only=True, trust_remote_code=False)
    model = AutoModelForCausalLM.from_pretrained(
        args.checkpoint, local_files_only=True, trust_remote_code=False,
        attn_implementation='eager', dtype=torch.float32, use_safetensors=True,
    ).eval()
    records = []
    with torch.inference_mode():
        for prompt in PROMPTS:
            ids = tokenizer(prompt, add_special_tokens=False).input_ids
            new = []
            logits = []
            stop = 'TokenLimit'
            for step in range(STEPS):
                # Recompute the full prefix; do not use the adapter's caching strategy.
                v = model(torch.tensor([ids + new]), use_cache=False).logits[0, -1]
                if step < 3:
                    logits.append(v.tolist())
                token = int(v.argmax())
                if token == tokenizer.eos_token_id:
                    stop = 'Eos'
                    break
                new.append(token)
            text = tokenizer.decode(new, skip_special_tokens=True, clean_up_tokenization_spaces=False)
            records.append(dict(prompt=prompt, ids=ids, new=new, logits=logits, text=text, stop=stop, limit=STEPS))
            print(repr(prompt), ids, new, repr(text), stop)
    with args.output.open('x', encoding='utf-8') as f:
        json.dump(records, f, allow_nan=False, separators=(',', ':'))


if __name__ == '__main__':
    main()
