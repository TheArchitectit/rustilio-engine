#!/usr/bin/env python3
"""Exact packed global core layer 17, first pass only."""
import argparse
import importlib.util
from pathlib import Path

spec = importlib.util.spec_from_file_location('inkling_static', Path(__file__).with_name('inkling2-static-oracle.py'))
stack = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stack)
PINS = Path(__file__).with_name('inkling2-final-core-global-ranges.tsv')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ('directory', 'swa_directory', 'first_directory', 'static_directory', 'global_directory', 'first_core_directory', 'static_core_directory', 'global_core_directory', 'second_static_core_directory'):
        p.add_argument(name, type=Path)
    a = p.parse_args()
    pins = {(int(s), int(n)): sha for line in PINS.read_text().splitlines()
            if line and not line.startswith('#') for s, n, sha in [line.split()]}

    def get(s, n):
        digest = pins[(s, n)]
        data = stack.swa.pin.fetch(s, n)
        stack.swa.pin.pin(data, digest, (s, n))
        return data

    result = stack.replay(a.directory, a.swa_directory, a.first_directory, get,
                          a.static_directory, a.global_directory, a.first_core_directory, a.static_core_directory, a.global_core_directory, a.second_static_core_directory)
    if {(s, n) for s, n, _, _ in result['ranges']} != pins.keys():
        raise ValueError('unexpected final global core coverage')


if __name__ == '__main__':
    main()
