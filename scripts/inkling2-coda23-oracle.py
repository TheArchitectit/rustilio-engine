#!/usr/bin/env python3
"""Independent final global coda visit with a pinned preceding layer-22 oracle."""
import argparse
import importlib.util
from pathlib import Path

ROOT = Path(__file__).parent
spec = importlib.util.spec_from_file_location('q8_coda', ROOT / 'inkling2-coda20-oracle.py')
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)
CODA22_SHA = 'c6ed54ed8485fcb71db4a2e25584126fea8b7852533ea24f8e40e7c6b2229677'


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('prior',type=Path)
    parser.add_argument('output',type=Path)
    parser.add_argument('--retained',type=Path)
    args=parser.parse_args()
    try:
        base.run(23,CODA22_SHA,ROOT/'inkling2-coda23-ranges.tsv',args.prior,args.output,args.retained)
    except ValueError as error:
        parser.error(str(error))


if __name__=='__main__':
    main()
