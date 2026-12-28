#!/usr/bin/env python3
"""Oracle bank-routing ceiling on the pinned dense SmolLM2 CPU model.

For each FFN layer and real token position, compute the exact SwiGLU output,
split intermediate neurons into 256-neuron banks, and measure what is lost when
only the top-R banks by true output norm are kept. This is an ORACLE ceiling:
the selector sees the true bank outputs, so a router can only do worse.

It does not modify the model, does not train anything, and makes no token or
quality claim. Output is JSON with per-layer/budget residual ratios and the
measured cancellation factor.
"""
import argparse
import json
from pathlib import Path

import torch
from transformers import AutoModelForCausalLM, AutoTokenizer

PROMPTS = [
    "The capital of France is",
    "Counting in Spanish: uno, dos, tres,",
    "fn main() { println!(\"hello\"); }",
    "The quick brown fox jumps over the lazy dog. " * 8,
]
BANK = 256
BUDGETS = (1 / 8, 1 / 4, 1 / 2)
STEPS = 8


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("checkpoint", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    torch.set_num_threads(4)
    model = AutoModelForCausalLM.from_pretrained(
        args.checkpoint, local_files_only=True, trust_remote_code=False,
        attn_implementation="eager", dtype=torch.float32, use_safetensors=True,
    ).eval()
    tokenizer = AutoTokenizer.from_pretrained(
        args.checkpoint, local_files_only=True, trust_remote_code=False)
    layers = model.model.layers
    banks = layers[0].mlp.intermediate_size // BANK
    keep = {f"{r:.3f}": max(1, round(banks * r)) for r in BUDGETS}

    rows = []
    with torch.inference_mode():
        for prompt in PROMPTS:
            ids = tokenizer(prompt, add_special_tokens=False).input_ids
            inputs = {}
            def hook(index):
                def run(module, args_, output):
                    inputs[index] = args_[0].detach()
                return run
            handles = [layer.mlp.register_forward_hook(hook(i))
                       for i, layer in enumerate(layers)]
            out = model(torch.tensor([ids]), use_cache=False)
            for h in handles:
                h.remove()
            logits = out.logits[0]
            next_id = int(logits[-1].argmax())
            top2 = torch.topk(logits[-1], 2).values
            margin = float(top2[0] - top2[1])
            for index, x in inputs.items():
                mlp = layers[index].mlp
                g = mlp.gate_proj(x)
                u = mlp.up_proj(x)
                a = torch.nn.functional.silu(g) * u
                y = mlp.down_proj(a)
                ab = a.reshape(-1, banks, BANK)
                wd = mlp.down_proj.weight
                yb = torch.stack([
                    ab[:, b, :] @ wd[:, b * BANK:(b + 1) * BANK].T
                    for b in range(banks)
                ], dim=1)
                norms = yb.norm(dim=-1)
                for label, k in keep.items():
                    idx = torch.topk(norms, k, dim=1).indices
                    mask = torch.zeros_like(norms, dtype=torch.bool)
                    mask.scatter_(1, idx, True)
                    yhat = (yb * mask.unsqueeze(-1)).sum(1).reshape(y.shape)
                    residual = y - yhat
                    denom = y.norm(dim=-1)
                    ratio = residual.norm(dim=-1) / denom.clamp_min(1e-30)
                    kappa = residual.norm(dim=-1) / norms.sum(-1).clamp_min(1e-30)
                    rows.append(dict(
                        prompt=prompt, layer=index, tokens=len(ids), budget=label,
                        kept=k, banks=banks,
                        ratio_mean=float(ratio.mean()),
                        ratio_p95=float(torch.quantile(ratio, 0.95)),
                        ratio_max=float(ratio.max()),
                        kappa_mean=float(kappa.mean()),
                        next_margin=margin, next_id=next_id,
                    ))
    by = {}
    for row in rows:
        key = (row["layer"], row["budget"])
        by.setdefault(key, []).append(row)
    summary = []
    for (layer, budget), group in sorted(by.items()):
        summary.append(dict(
            layer=layer, budget=budget,
            kept=group[0]["kept"], banks=group[0]["banks"],
            positions=len(group),
            ratio_mean=sum(r["ratio_mean"] for r in group) / len(group),
            ratio_p95_max=max(r["ratio_p95"] for r in group),
            ratio_max=max(r["ratio_max"] for r in group),
            kappa_mean=sum(r["kappa_mean"] for r in group) / len(group),
        ))
    args.output.write_text(json.dumps(dict(prompts=PROMPTS, rows=rows, summary=summary),
                                      indent=2) + "\n")
    print(f"wrote {args.output} ({len(rows)} positions x budgets)")


if __name__ == "__main__":
    main()
