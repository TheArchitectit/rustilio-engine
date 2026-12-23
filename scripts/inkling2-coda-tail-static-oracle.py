#!/usr/bin/env python3
"""Independent controlled estimates for the two last sliding-attention coda layers."""
import argparse
import importlib.util
from pathlib import Path

ROOT = Path(__file__).parent
spec = importlib.util.spec_from_file_location('static_q8_coda', ROOT / 'inkling2-coda20-oracle.py')
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)
PRIOR = {
    21: '59dacf54d31d036a7f39cc169ac5e4d2de000c883731495a4ad9826a361dca5a',
    22: '039688d03bee37e222b77cf7469c5d82be169f8bf77ada88cf966a6c6d4aa2d2',
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('physical_layer', type=int, choices=PRIOR)
    parser.add_argument('prior', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--retained', type=Path)
    args = parser.parse_args()
    layer = args.physical_layer
    try:
        base.run(layer, PRIOR[layer], ROOT / f'inkling2-coda{layer}-ranges.tsv',
                 args.prior, args.output, args.retained)
    except ValueError as error:
        parser.error(str(error))


if __name__ == '__main__':
    main()
