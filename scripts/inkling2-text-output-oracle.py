#!/usr/bin/env python3
"""Replay token-aware Strata text output from checked public source, without a server."""
import argparse
import ast
import codecs
import hashlib
import importlib.util
import json
from pathlib import Path
import random
from types import ModuleType

HERE = Path(__file__).resolve().parent
SOURCES = {
    'serve/inkling_dialect.py': '834b7ae26b65b6779d05ea5a0c80ea7a835a938f2ec71bb68ca86d56e928eaf6',
    'serve/inkling_kind.py': 'dd9b5267b6ba0b7c21f6e6f23340b609aa2193531aff0dbee42145e0b815b3f0',
    'serve/server_parts/core.py': '2349c9d635b1092cc8dbf273e7a7516b7faf8a1ebf2f77ccffecc51a90a5d8ef',
}


def candidate_helpers():
    path = HERE / 'inkling2-text-chat-oracle.py'
    spec = importlib.util.spec_from_file_location('chat_reference_helpers', path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def verified_module(name, filename, data):
    module = ModuleType(name)
    module.__file__ = str(filename)
    exec(compile(data, str(filename), 'exec', dont_inherit=True), module.__dict__)
    return module


def detokenizer_core(data, filename):
    source = ast.parse(data, filename=str(filename))
    classes = [node for node in source.body if isinstance(node, ast.ClassDef) and node.name == 'Detokenizer']
    if len(classes) != 1:
        raise ValueError('checked source must supply exactly one Detokenizer')
    scope = {'codecs': codecs}
    exec(compile(ast.Module(body=classes, type_ignores=[]), str(filename), 'exec', dont_inherit=True), scope)
    return scope['Detokenizer']


def sample_streams(codec, dialect, byte_id, stop_ids):
    def text(s):
        ids = codec.encode(s)
        assert all(i < 199_998 for i in ids)
        return ids

    def control(s):
        ids = codec.encode(s, parse_special=True)
        assert len(ids) == 1 and ids[0] >= 199_998
        return ids

    header = control(dialect.MSG_MODEL)
    thought = control(dialect.CONTENT_THINK)
    visible = control(dialect.CONTENT_TEXT)
    end = control(dialect.END_MSG)
    error_text = control(dialect.CONTENT_TOOL_ERROR)
    eos = control(dialect.END_SAMPLING)
    pad = control(dialect.ENDOFTEXT)
    assert set(eos + pad) == stop_ids
    literals = text(' '.join(sorted(dialect.ALL_CHANNEL_TAGS)))
    scalar = [byte_id[b] for b in '\U0001F9EA'.encode()]
    bad = [byte_id[b] for b in (0xff, 0xe2, 0x28, 0xa1, 0x00, 0x80)]
    incomplete = scalar[:3]
    samples = {
        'empty': [],
        'stop-none': eos,
        'real-pad': pad,
        'prefilled': text('Ready') + end + eos,
        'prefilled-with-literals': literals + end + eos,
        'reasoned': header + thought + text('Private computation') + end + header + visible + text('Visible response.') + end + eos,
        'ordinary-marker-spellings-in-both-lanes': header + thought + literals + end + header + visible + literals + end + pad,
        'quoted-end-lookahead-thinking': thought + text('before ') + end + text(' \t\n') + text('after') + end + visible + text('output') + eos,
        'quoted-end-lookahead-visible': visible + text('before ') + end + text(' \t\n') + text('after') + end + eos,
        'adjacent-end-while-thinking': thought + text('hidden') + end + text('\r\n') + end + header + visible + text('shown') + eos,
        'adjacent-end-while-visible': visible + text('shown') + end + end + eos,
        'true-stop-in-thinking': header + thought + text('in progress') + pad,
        'external-finish-in-thinking': header + thought + text('in progress'),
        'discard-end-whitespace-on-close': visible + text('ok') + end + text(' \t') + eos,
        'unexpected-true-header-and-think-in-visible': visible + text('look: ') + header + thought + text(' complete') + eos,
        'unexpected-true-header-in-thinking': thought + text('inside ') + header + text(' still inside ') + eos,
        'empty-header-to-reasoning': header + thought + text('\u65E9\u4E0A\u597D') + eos,
        'visible-error-channel': header + error_text + text('text only') + eos,
        'visible-error-after-reasoning': thought + text('hidden') + end + error_text + text('text only') + eos,
        'typed-header-fallback-on-newline': header + text('Short header\nnow plain') + eos,
        'typed-header-fallback-on-length': header + text('\u6587' * 130) + eos,
        'typed-header-flush-on-stop': header + text('short name') + eos,
        'typed-header-flush-on-caller-finish': header + text('short name'),
        'unicode-split-in-both-lanes': thought + scalar + end + visible + scalar + pad,
        'malformed-bytes-then-complete': thought + bad + scalar + end + visible + bad + eos,
        'drop-incomplete-tail-on-caller-finish': thought + text('prefix: ') + incomplete,
        'drop-incomplete-tail-on-stop': visible + text('prefix: ') + incomplete + pad,
        'unicode-whitespace-lookahead': thought + text('first') + end + text('\u0085\u202f\x1c') + text('second') + end + eos,
        'unknown-control-treated-as-literal': visible + control('<|message_user|>') + text('the text') + eos,
    }
    yield from samples.items()
    # These surrogate prefixes are invalid as Unicode, but CPython defers them
    # until a third byte. A reply close drops them without emitting or changing
    # held-end lookahead. The actual artifact supplies the individual byte IDs.
    for second in (0xa0, 0xbf):
        prefix = [byte_id[0xed], byte_id[second]]
        for phase, opening in (('idle', []), ('think', thought), ('text', visible),
                               ('think-end', thought + end), ('text-end', visible + end)):
            for suffix_label, suffix in (('none', []), ('ascii', [byte_id[0x41]]),
                                         ('continuation', [byte_id[0x80]]), ('bad', [byte_id[0xff]])):
                for close, finish in (('caller', []), ('eos', eos), ('pad', pad)):
                    yield f'surrogate-{second:02x}-{phase}-{suffix_label}-{close}', opening + prefix + suffix + finish
    rng = random.Random(0x1A2919)
    vocabulary = [header, thought, visible, end, error_text, scalar, bad, literals,
                  text(' '), text(' \u00E9\r\n'), text('part'), text(' x'), text('\u0939\u093F\u0928\u094D\u0926\u0940'), text('[')]
    for i in range(128):
        stream = []
        for _ in range(rng.randint(1, 19)):
            stream.extend(rng.choice(vocabulary))
        stream.extend(rng.choice(([], eos, pad)))
        yield f'deterministic-{i:03d}', stream


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('tokenizer_proof', type=Path)
    parser.add_argument('sources', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--replay', action='store_true')
    args = parser.parse_args()
    chat = candidate_helpers()
    raw = chat.read_candidate_helper()
    helper = HERE / 'inkling2-gguf-oracle.py'
    range_pin = raw.load_module(helper, helper.read_bytes())
    proof = args.tokenizer_proof
    codec_path = proof / 'strata_tokenizer.py'
    code = chat.artifact_bytes(codec_path, raw.SOURCES['strata_tokenizer.py'])
    chat.artifact_bytes(proof / 'tokenizer.json', raw.SOURCES['tokenizer.json'])
    prefix = chat.verified_provider((proof / 'prefix.bin').read_bytes(), 'packed prefix', range_pin.PREFIX_SHA)
    assert len(prefix) == range_pin.PREFIX_SIZE
    packed = raw.metadata(prefix, range_pin.SIZE)
    assert packed['pre'] == ['inkling2']
    codec_type = verified_module('pinned_tok', codec_path, code).Tokenizer
    tok = codec_type(packed['tokens'], packed['merges'], packed['token_type'], 'inkling2', {'eos': 200_006, 'pad': 199_999})
    roots = {k: args.sources / 'terminal' / k for k in SOURCES}
    sources = {k: chat.provider(roots[k], k, sha, args.replay) for k, sha in SOURCES.items()}
    dpath, kpath, cpath = SOURCES
    dialect = verified_module('pinned_inkling_dialect', roots[dpath], sources[dpath])
    kind = verified_module('pinned_inkling_kind', roots[kpath], sources[kpath])
    detokenizer = detokenizer_core(sources[cpath], roots[cpath])
    stop = kind.end_ids(tok)
    assert stop == {199_999, 200_006}
    control_ids = {i for i, (spelling, k) in enumerate(zip(packed['tokens'], packed['token_type'], strict=True))
                   if k == 3 and spelling in dialect.ALL_CHANNEL_TAGS}
    assert len(control_ids) == len(dialect.ALL_CHANNEL_TAGS) == 10
    onebyte = {}
    for i in range(raw.FIRST_CONTROL):
        b = tok.token_bytes(i)
        if len(b) == 1:
            assert b[0] not in onebyte
            onebyte[b[0]] = i
    assert set(onebyte) == set(range(256))
    cases = []
    for name, ids in sample_streams(tok, dialect, onebyte, stop):
        d = dialect.InklingDialect()
        detok = detokenizer(tok)
        events = []
        stopped = None
        for pos, token in enumerate(ids):
            if token in stop:
                assert pos + 1 == len(ids)  # model stops are not forwarded to the tokenizer or dialect
                stopped = token
                chunks = d.feed_channels('', final=True, reason='stop')
            else:
                assert not detok.pending() or token not in control_ids, (name, pos, token)
                chunks = d.feed_token(detok.push(token), is_special=token in control_ids)
            events.append({'chunks': chunks, 'reasoning': d.state in ('think', 'think_end')})
        finish = [] if stopped is not None else d.feed_channels('', final=True, reason='length')
        cases.append({'name': name, 'ids': ids, 'steps': events, 'stopped': stopped, 'finish': finish})
    invariants = {'ordinary_ascii': tok.encode('answer'), 'prefix_byte': onebyte[0xe2],
                  'continuation_bytes': [onebyte[0x82], onebyte[0xac]], 'ordinary_ws': tok.encode(' ' * 256),
                  'surrogate_prefix': [onebyte[0xed], onebyte[0xa0]],
                  'marker_ids': {name: tok.encode(getattr(dialect, name), parse_special=True)[0] for name in
                                 ('MSG_MODEL', 'CONTENT_THINK', 'CONTENT_TEXT', 'END_MSG', 'CONTENT_XML', 'CONTENT_TOOL_JSON', 'CONTENT_TOOL_TEXT')}}
    result = {'strata': chat.BASE, 'prefix': range_pin.PREFIX_SHA, 'sources': SOURCES,
              'controls': sorted(control_ids), 'cases': cases, 'invariants': invariants}
    output = (json.dumps(result, ensure_ascii=True, sort_keys=True, separators=(',', ':')) + '\n').encode()
    args.output.write_bytes(output)
    print(f'{len(cases)} controlled streams / {sum(len(c["ids"]) for c in cases)} IDs; exact per-token lane events; SHA-256 {hashlib.sha256(output).hexdigest()}')


if __name__ == '__main__':
    main()
