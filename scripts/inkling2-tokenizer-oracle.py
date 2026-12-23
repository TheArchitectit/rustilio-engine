#!/usr/bin/env python3
"""Prove raw Inkling tokenizer identity and compute independent Strata v0.2.38 goldens."""
import argparse
import base64
from collections import Counter
import hashlib
import json
from pathlib import Path
import random
import struct
import tempfile
from types import ModuleType
import urllib.request

from gguf import GGUFReader

STRATA = '91eb3c22e7e3986030e2304a5d6c77d7672c3494'
STRATA_BASE = f'https://raw.githubusercontent.com/Niko1221/Strata/{STRATA}/terminal/tools/'
OWNER = '5703cc202c340ac1bfcaa761345d5fd4cfc1d21c'
OWNER_BASE = f'https://huggingface.co/thinkingmachines/Inkling-2-Mini/resolve/{OWNER}/'
SOURCES = {
    'tokenizer.json': (OWNER_BASE + 'tokenizer.json', 26_178_678,
                       '7f332727f9a3f093dd452a39cc978e6757627e5dad1b0673aa4e75174f236dd6'),
    'tokenizer.model': (OWNER_BASE + 'tiktoken/tokenizer.model', 3_386_494,
                        'f170372dd655728909228220d77cf6b8104a59f38a91262a7d2c4027906ec0d8'),
    'chat_template.jinja': (OWNER_BASE + 'chat_template.jinja', 6_868,
                            '53a9035f3255945704b5857657cfb00c1165090c0641c4f782a0cbf268cc16dc'),
    'strata_tokenizer.py': (STRATA_BASE + 'strata_tokenizer.py', None,
                           '09bf877d4bc761d1a3ab304886dd9359da3cfac8b8afa3cd4dc6ab3aed67c1f5'),
    'inkling_tokenizer.py': (STRATA_BASE + 'inkling_tokenizer.py', None,
                            '15a21d1c6a1a8675188838ad151a959db8eb3d13bc681aaa5d9e39c864b09644'),
}
FIRST_CONTROL, VOCAB = 199_998, 200_058
VIRTUAL_ROWS = 201_024


def load_module(path, verified_source):
    # Compile the exact bytes just verified. A retained evidence directory may
    # have stale .pyc files; never ask Python's import loader to resolve them.
    module = ModuleType(path.stem)
    module.__file__ = str(path)
    exec(compile(verified_source, str(path), 'exec', dont_inherit=True), module.__dict__)
    return module


def pinned(path, url, length, sha, replay):
    cap = length if length is not None else 200_000
    if replay:
        with path.open('rb') as source:
            raw = source.read(cap + 1)
    else:
        with urllib.request.urlopen(url, timeout=45) as source:
            if source.status != 200 or source.headers.get('Content-Encoding', 'identity').lower() != 'identity':
                raise ValueError(f'provider transformed {path.name} or returned non-200')
            raw = source.read(cap + 1)
    if len(raw) > cap or (length is not None and len(raw) != length) or hashlib.sha256(raw).hexdigest() != sha:
        raise ValueError(f'wrong bytes or digest for {path.name}')
    if not replay:
        path.write_bytes(raw)
    return raw


def metadata(prefix, object_size):
    with tempfile.TemporaryDirectory() as scratch:
        carrier = Path(scratch) / 'prefix-reader.gguf'
        with carrier.open('wb') as f:
            f.write(prefix)
            f.truncate(object_size)
        g = GGUFReader(carrier)
        if g.data_offset != 11_980_000 or len(g.tensors) != 744 or g.data_offset > len(prefix):
            raise ValueError('unexpected GGUF descriptor boundary for tokenizer evidence')

        def field(name):
            value = g.fields['tokenizer.ggml.' + name]
            result = [value.parts[i] for i in value.data]
            if value.types[-1].name == 'STRING':
                return [a.tobytes().decode('utf-8', 'strict') for a in result]
            return [a.item() for a in result]

        return {k: field(k) for k in ('model', 'pre', 'tokens', 'merges', 'token_type',
                                      'eos_token_id', 'eot_token_id', 'padding_token_id',
                                      'add_bos_token', 'add_eos_token', 'clean_spaces')}


def corpus(controls):
    rows = [
        '', 'Hello', ' Hi, world!', 'Hello, 世界! 🧪', 'वर्तमान café cafe\u0301',
        'aA Aaa 123456789\r\n\t x  ', 'prefix<|unknown|>ÿ\x00# Æø\u00a0',
        'ᾼ foo\u200d👩🏾\u200d💻', '\t\t \n\r\n /\r\n /word',
        'def f(x: int) -> bool:\n    return x < 10 and x > 0\n',
        'ABC abc camelCase XMLHttpRequest I\'M YOU\'RE won\'t shouldn\'T already',
        '\u0085\u2003\u2028\u2029    \r\n\t  \x1f\x00',
        '<|begin_of_text|><|message_user|>Hi<|end_message|><|content_model_end_sampling|>',
        '<|begin_of_text<|message_user|>Hi<|end_message |>\n<|content_mod',
        'αριθμός 1234567 ٢٢٢٦ 𝟙𝟚𝟛𝟜 ½³Ⅶ² １２３４５６٧८',
        '中文開發、日本語テスト、한글 ＡＢＣ こんにちは 😀\ufe0f',
        'مرحبا بالعالم\u200f สวัสดี สระ สวัสดีโลก שלום',
        '\n'.join(f'pub fn number_{i}(α: i32) -> i32 {{ α + {i} }}' for i in range(128)),
        ' a' * 1200 + '\t' * 120 + '\n\n' + 'é' * 40,
        ''.join(chr(i) for i in range(256)),
        '<|' * 140 + '<|message_user|>x<|end_message|>' + '|>' * 140,
    ]
    for s in controls:
        rows.extend((s, f'é\r\n{s}x\t{s[:-1]} {s} {s.lower()}\u00a0'))
    pieces = ('A', 'Sc', 'aa', 'ab', 'é', 'e\u0301', '世界', 'ස්', 'ᾼ', '💻', '١٢', 'Ⅵ',
              '１５６7', '\u200c', '\u202f', '\x00', '\r', '\n', '\t', ' ', '\u00a0',
              'αΒ', '𝟙', '\u093c', ' /', '👩🏾\u200d💻', '<|', '|>', '</', '::', "'t", "'RE", *controls)
    rng = random.Random(0x1A21_200058)
    for _ in range(1024):
        rows.append(''.join(pieces[rng.randrange(len(pieces))] for _ in range(rng.randrange(1, 29))))
    # A deterministic scalar sweep covers supplementary ranges in addition to
    # the fixed text cases. Unassigned scalars are still legal UTF-8 text.
    for _ in range(256):
        row = []
        while len(row) < 27:
            cp = rng.randrange(0x110000)
            if not 0xD800 <= cp <= 0xDFFF:
                row.append(chr(cp))
        rows.append(''.join(row))
    return list(dict.fromkeys(rows))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--replay', action='store_true', help='Read and verify the cached identical provider bytes')
    args = parser.parse_args()
    output = args.directory.resolve()
    output.mkdir(parents=True, exist_ok=True)
    # In a failed run, a stale golden file must not be mistaken for new evidence.
    exp = output / 'oracle.json'
    exp.unlink(missing_ok=True)
    helper = Path(__file__).with_name('inkling2-gguf-oracle.py')
    range_pin = load_module(helper, helper.read_bytes())
    prefix_path = output / 'prefix.bin'
    if args.replay:
        with prefix_path.open('rb') as f:
            prefix = f.read(range_pin.PREFIX_SIZE + 1)
    else:
        prefix = range_pin.fetch(0, range_pin.PREFIX_SIZE)
    if len(prefix) != range_pin.PREFIX_SIZE:
        raise ValueError('wrong prefix length')
    range_pin.pin(prefix, range_pin.PREFIX_SHA, 'Inkling-2 GGUF prefix')
    if not args.replay:
        prefix_path.write_bytes(prefix)
    raw = {name: pinned(output / name, *params, args.replay) for name, params in SOURCES.items()}
    config = json.loads(raw['tokenizer.json'])
    packed = metadata(prefix, range_pin.SIZE)
    assert packed['model'] == ['gpt2'] and packed['pre'] == ['inkling2']
    assert packed['eos_token_id'] == packed['eot_token_id'] == [200_006]
    assert packed['padding_token_id'] == [199_999]
    assert packed['add_bos_token'] == packed['add_eos_token'] == packed['clean_spaces'] == [False]
    tokens, types, pairs = (packed[k] for k in ('tokens', 'token_type', 'merges'))
    assert len(tokens) == len(types) == VOCAB and len(pairs) == 424_413
    assert Counter(types) == {1: FIRST_CONTROL, 3: 60}
    assert len(set(tokens)) == VOCAB and len(set(pairs)) == len(pairs)
    assert len(config['model']['vocab']) == FIRST_CONTROL and len(config['added_tokens']) == 60
    assert config['model']['ignore_merges'] is True
    assert all(types[i] == 1 and tokens[i] == spelling for spelling, i in config['model']['vocab'].items())
    controls = []
    for token in config['added_tokens']:
        i, s = token['id'], token['content']
        assert i >= FIRST_CONTROL and tokens[i] == s and types[i] == 3
        assert token['special'] and not any(token[k] for k in ('normalized', 'single_word', 'lstrip', 'rstrip'))
        controls.append(s)
    assert pairs == [' '.join(p) if not isinstance(p, str) else p for p in config['model']['merges']]

    reference = load_module(output / 'strata_tokenizer.py', raw['strata_tokenizer.py'])
    converter = load_module(output / 'inkling_tokenizer.py', raw['inkling_tokenizer.py'])
    oracle = reference.Tokenizer(tokens, pairs, types, packed['pre'][0],
                                 {'eos': 200_006, 'pad': 199_999})
    with tempfile.TemporaryDirectory() as scratch:
        manifest = converter.convert_files(output / 'tokenizer.json', output / 'chat_template.jinja', scratch)
        arr = [''] * VOCAB
        p = Path(scratch)
        for piece, i in json.loads((p / 'vocab.json').read_text()).items():
            arr[i] = piece
        ct = json.loads((p / 'token_type.json').read_text())
        cm = (p / 'merges.txt').read_text().split('\n')
        assert arr == tokens and ct == types and cm == pairs
        assert manifest['special_ids'] == {'bos': 200_028, 'eos': 200_006, 'pad': 199_999}
        assert not manifest['add_bos_token']
        converted = reference.Tokenizer(arr, cm, ct, manifest['pre'], manifest['special_ids'])

    rank_model = {}
    for line in raw['tokenizer.model'].splitlines():
        token, idx = line.split()
        rank_model[int(idx)] = base64.b64decode(token, validate=True)
    assert len(rank_model) == VOCAB
    byte_digest = hashlib.sha256()
    for i in range(VOCAB):
        piece = oracle.token_bytes(i)
        assert piece == converted.token_bytes(i) == rank_model[i]
        byte_digest.update(struct.pack('<I', len(piece)))
        byte_digest.update(piece)

    cases = []
    for idx, text in enumerate(corpus(controls)):
        plain = oracle.encode(text)
        explicit = oracle.encode(text, parse_special=True)
        assert plain == converted.encode(text) and explicit == converted.encode(text, parse_special=True), idx
        assert all(i < FIRST_CONTROL for i in plain), idx
        assert oracle.decode(plain) == oracle.decode(explicit) == text, idx
        cases.append({'text': text, 'plain': plain, 'explicit': explicit})
    scalar = '🧪'.encode()
    hex_to_id = {raw: i for i, raw in rank_model.items() if len(raw) == 1}
    scalar_ids = [hex_to_id[bytes((b,))] for b in scalar]
    decode_cases = []
    for ids in ([], scalar_ids, scalar_ids[:2], scalar_ids[2:],
                [200_028, *scalar_ids, 200_006, 199_999],
                [hex_to_id[b'\x80'], hex_to_id[b'\xff'], *scalar_ids, hex_to_id[b'\x00']]):
        decode_cases.append({'ids': ids, 'bytes': list(b''.join(oracle.token_bytes(i) for i in ids)),
                             'text': oracle.decode(ids)})
    result = {'artifact': SOURCES['tokenizer.json'][2], 'prefix': range_pin.PREFIX_SHA,
              'strata': STRATA, 'ids': VOCAB, 'merge_pairs': len(pairs), 'control_count': len(controls),
              'max_control_bytes': max(map(len, controls)), 'all_id_bytes_sha256': byte_digest.hexdigest(),
              'cases': cases, 'decode_cases': decode_cases,
              'invalid_ids': [VOCAB, VIRTUAL_ROWS - 1, VIRTUAL_ROWS, 2**32 - 1]}
    encoded = json.dumps(result, ensure_ascii=True, sort_keys=True, separators=(',', ':')) + '\n'
    exp.write_text(encoded, encoding='utf-8')
    encoded_ids = sum(len(row['plain']) + len(row['explicit']) for row in cases)
    print(f'{VOCAB} exact token spellings/types/bytes; {len(pairs)} ordered merge pairs; '
          f'{len(cases)} inputs, {encoded_ids} IDs across both modes; '
          f'byte table {byte_digest.hexdigest()}; oracle SHA-256 {hashlib.sha256(encoded.encode()).hexdigest()}')


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('do not disable proof assertions')
    main()
