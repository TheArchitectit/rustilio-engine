#!/usr/bin/env python3
"""Acquire only the four pinned public assets for CPU completion and its oracle."""
import argparse
import hashlib
from pathlib import Path
import tempfile
import urllib.request

BASE = 'https://huggingface.co/HuggingFaceTB/SmolLM2-135M-Instruct/resolve/12fd25f77366fa6b3b4b768ec3050bf629380bac/'
ASSETS = {
    'config.json': (861, '8eb740e8bbe4cff95ea7b4588d17a2432deb16e8075bc5828ff7ba9be94d982a'),
    'tokenizer.json': (2104556, '9ca9acddb6525a194ec8ac7a87f24fbba7232a9a15ffa1af0c1224fcd888e47c'),
    'tokenizer_config.json': (3764, '4ec77d44f62efeb38d7e044a1db318f6a939438425312dfa333b8382dbad98df'),
    'model.safetensors': (269060552, '5af571cbf074e6d21a03528d2330792e532ca608f24ac70a143f6b369968ab8c'),
}


def copy_checked(src, dest, size, checksum):
    h = hashlib.sha256()
    actual = 0
    for chunk in iter(lambda: src.read(1 << 20), b''):
        actual += len(chunk)
        if actual > size:
            raise ValueError('asset exceeds pinned size')
        h.update(chunk)
        if dest is not None:
            dest.write(chunk)
    if actual != size or h.hexdigest() != checksum:
        raise ValueError('asset size or SHA-256 does not match')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory', type=Path)
    directory = p.parse_args().directory
    directory.mkdir(parents=True, exist_ok=True)
    for filename, (size, checksum) in ASSETS.items():
        final = directory / filename
        if final.exists() or final.is_symlink():
            try:
                if not final.is_file() or final.is_symlink():
                    raise ValueError('not a regular file')
                with final.open('rb') as src:
                    copy_checked(src, None, size, checksum)
            except (OSError, ValueError) as e:
                p.exit(1, f'Existing {filename} left untouched: {e}\n')
        else:
            try:
                with tempfile.TemporaryDirectory(dir=directory) as tmp:
                    part = Path(tmp) / filename
                    with urllib.request.urlopen(BASE + filename + '?download=true', timeout=45) as response:
                        with part.open('xb') as dest:
                            copy_checked(response, dest, size, checksum)
                    # Atomically publish without replacing preexisting or concurrently created data.
                    final.hardlink_to(part)
            except (OSError, ValueError) as e:
                p.exit(1, f'Could not acquire {filename}: {e}\n')
        print(f'Verified {filename} ({size} bytes)')


if __name__ == '__main__':
    main()
