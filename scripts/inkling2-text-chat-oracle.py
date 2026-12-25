#!/usr/bin/env python3
"""Render pinned Strata Inkling text prompts and independently obtain token IDs."""
import argparse
import ast
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import sys
import tempfile
from types import ModuleType, SimpleNamespace

from gguf import GGUFReader

HERE = Path(__file__).resolve().parent
BASE = '91eb3c22e7e3986030e2304a5d6c77d7672c3494'
RAW = f'https://raw.githubusercontent.com/Niko1221/Strata/{BASE}/terminal/'
TEMPLATE = '53a9035f3255945704b5857657cfb00c1165090c0641c4f782a0cbf268cc16dc'
SERVE = {
    'frontend': 'eb23f01e356eaef5972515241416ade32b28105fd7ea8a54fb106f5691f8be78',
    'inkling_dialect': '834b7ae26b65b6779d05ea5a0c80ea7a835a938f2ec71bb68ca86d56e928eaf6',
    'toolformat': '513f2c1ca1f42df045d8b49cc36e61deb84bf4507193d9e34d05d036db607ab2',
    'qwen4_dialect': '231a8c8d6d4faf7b6ba97f304c3a7a8586d300bc608bf2df536932d5aade2dff',
    'server': 'c9625be61ee43e57b9abbdfba3d2d95963a37b98a0111017664880e57c282989',
}


def read_candidate_helper():
    spec = importlib.util.spec_from_file_location('raw_oracle', HERE / 'inkling2-tokenizer-oracle.py')
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def verified_provider(data, filename, expected):
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f'wrong pinned bytes: {filename}')
    return data


def provider(path, relative, expected, replay):
    if replay:
        data = path.read_bytes()
    else:
        import urllib.request
        with urllib.request.urlopen(RAW + relative, timeout=40) as response:
            if response.status != 200 or response.headers.get('Content-Encoding', 'identity').lower() != 'identity':
                raise ValueError(f'wrong HTTP response: {relative}')
            data = response.read(1_500_001)
    if len(data) > 1_500_000:
        raise ValueError(f'oversized source: {relative}')
    data = verified_provider(data, relative, expected)
    if not replay:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    return data


def release_renderer(source_dir, replay, template):
    files = {name: provider(source_dir / f'terminal/serve/{name}.py', f'serve/{name}.py', sha, replay)
             for name, sha in SERVE.items()}
    fixture = 'tests/data/inkling/chat_template.jinja'
    upstream_template = provider(source_dir / ('terminal/' + fixture), fixture, TEMPLATE, replay)
    assert upstream_template == template
    package = ModuleType('serve')
    package.__path__ = []  # Allow only the checked and directly compiled modules.
    sys.modules['serve'] = package
    modules = {}
    for name in ('inkling_dialect', 'toolformat', 'qwen4_dialect', 'frontend'):
        qualified = 'serve.' + name
        mod = ModuleType(qualified)
        mod.__file__ = str(source_dir / f'terminal/serve/{name}.py')
        sys.modules[qualified] = mod
        setattr(package, name, mod)
        exec(compile(files[name], mod.__file__, 'exec', dont_inherit=True), mod.__dict__)
        modules[name] = mod
    server_file = str(source_dir / 'terminal/serve/server.py')
    source = ast.parse(files['server'], filename=server_file)
    methods = [node for cls in source.body if isinstance(cls, ast.ClassDef) for node in cls.body
               if isinstance(node, ast.FunctionDef) and node.name == 'render_prompt']
    assert len(methods) == 1, 'pinned server method was not unique'
    namespace = {'inkling_dialect': modules['inkling_dialect']}
    exec(compile(ast.Module(body=methods, type_ignores=[]), server_file, 'exec', dont_inherit=True), namespace)
    with tempfile.TemporaryDirectory() as scratch:
        path = Path(scratch) / 'chat_template.jinja'
        path.write_bytes(template)
        frontend = modules['frontend'].ChatTemplate(path)
    owner = SimpleNamespace(hy4=False, inkling=True, effort_end=False, template=frontend)
    return (lambda messages, kwargs: namespace['render_prompt'](owner, messages, None, kwargs),
            modules['inkling_dialect']._EMPTY_THINK_MARK)


def artifact_bytes(path, source_record):
    _, size, sha = source_record
    data = path.read_bytes()
    if size is not None and len(data) != size:
        raise ValueError(f'wrong length: {path.name}')
    return verified_provider(data, path.name, sha)


def text_cases(controls, marker):
    msg = lambda role, content: {'role': role, 'content': content}
    user = lambda text: msg('user', text)
    system = lambda text: msg('system', text)
    model = lambda text: msg('assistant', text)
    base = [
        [], [system('')], [system('policy'), system('next')], [user('')],
        [user('Hello, world!')], [model('')], [model(' \u0085\u202f\x1c'), user('after')],
        [system('s1'), system('s2'), user('hello\r\n   '), model('\U0001F642 e\u0301'), user('\u4E16\u754C\x00\t')],
        [user('a'), model(' \x1c\x1d\x1e\x1f'), user('b'), model(' \u0085\u202f')],
        [user('a'), model('\u200b'), model('\ufeff'), user('b')],
        [model('preexisting'), system('later system'), user('next')],
        [user('\u03B1\u200d|> et\n<|partial'), model('amiti\u00E9!'), user('a' * 4097)],
    ]
    names = (None, 'none', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max')
    for history in base:
        for effort in names:
            yield history, effort, False, False
    yield [user(''.join(controls)), model('<|message_user|><|content_text|>text'), user('done')], None, True, False
    for c in controls:
        yield [system(c), user('before\n'+c+'\x00after'), model(c+c), user(c[:-1]+c)], 'none', True, False
    for effort in ('none', 'low'):
        yield [system(f's{marker}1'), user(f'u{marker}2'), model(f'm{marker}3'), user('next')], effort, False, True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('tokenizer_proof', type=Path)
    parser.add_argument('sources', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--replay', action='store_true')
    args = parser.parse_args()
    os.environ.pop('STRATA_INKLING_EFFORT', None)
    os.environ.pop('STRATA_KEEP_EMPTY_TURNS', None)
    raw = read_candidate_helper()
    helper = HERE / "inkling2-gguf-oracle.py"
    range_pin = raw.load_module(helper, helper.read_bytes())
    proof = args.tokenizer_proof
    template = artifact_bytes(proof / 'chat_template.jinja', raw.SOURCES['chat_template.jinja'])
    artifact_bytes(proof / 'tokenizer.json', raw.SOURCES['tokenizer.json'])
    tokenizer_path = proof / 'strata_tokenizer.py'
    tokenizer_src = artifact_bytes(tokenizer_path, raw.SOURCES['strata_tokenizer.py'])
    prefix = verified_provider((proof / 'prefix.bin').read_bytes(), 'packed prefix', range_pin.PREFIX_SHA)
    assert len(prefix) == range_pin.PREFIX_SIZE
    packed = raw.metadata(prefix, range_pin.SIZE)
    with tempfile.TemporaryDirectory() as scratch:
        model = Path(scratch) / 'sparse-index.gguf'
        with model.open('wb') as f:
            f.write(prefix)
            f.truncate(range_pin.SIZE)
        reader = GGUFReader(model)
        field = reader.fields['tokenizer.chat_template']
        assert len(field.data) == 1 and field.parts[field.data[0]].tobytes() == template
    render, private_marker = release_renderer(args.sources, args.replay, template)
    codec_src = raw.load_module(tokenizer_path, tokenizer_src)
    codec = codec_src.Tokenizer(packed['tokens'], packed['merges'], packed['token_type'], packed['pre'][0], {'eos': 200_006, 'pad': 199_999})
    controls = [t for t, kind in zip(packed['tokens'], packed['token_type'], strict=True) if kind == 3]
    assert len(controls) == 60
    assert all(codec.encode(t, parse_special=True) == [i] for i, t in enumerate(controls, raw.FIRST_CONTROL))
    cases = []
    for messages, effort, literal, preserve_marker in text_cases(controls, private_marker):
        kwargs = {} if effort is None else {'reasoning_effort': effort}
        text = render(messages, kwargs)
        ids = codec.encode(text, parse_special=True)
        strata_rendered = None
        if literal or preserve_marker:
            # Render unique markers through the real Jinja/frontend, then independently
            # restore typed text using ordinary tokenizer encoding between frame segments.
            bodies = [m['content'] for m in messages]
            assert all('\ue200' not in s and '\ue201' not in s for s in bodies)
            sentinel = [f'\ue200{idx}\ue201' for idx in range(len(bodies))]
            skeleton = render([{**m, 'content': token} for m, token in zip(messages, sentinel, strict=True)], kwargs)
            tape = re.split('(\ue200[0-9]+\ue201)', skeleton)
            assert tape[1::2] == sentinel
            restored = ''.join(bodies[sentinel.index(x)] if x in sentinel else x for x in tape)
            if preserve_marker:
                assert restored.count(private_marker) == 3
                assert restored != text and restored.replace(private_marker, '') == text
                strata_rendered = text
                text = restored
            else:
                assert restored == text
            unsafe = ids
            ids = []
            for idx, item in enumerate(tape):
                ids.extend(codec.encode(bodies[sentinel.index(item)] if idx % 2 else item, parse_special=not idx % 2))
            assert ids != unsafe
            frames = lambda xs: [i for i in xs if i >= raw.FIRST_CONTROL]
            if preserve_marker:
                assert frames(ids) == frames(unsafe)
            else:
                assert len(frames(ids)) < len(frames(unsafe))
        assert codec.decode(ids) == text
        cases.append({'messages': messages, 'effort': effort, 'rendered': text, 'ids': ids,
                      'literal': literal, 'strata_rendered_after_marker_removal': strata_rendered})
    result = {'template': TEMPLATE, 'strata': BASE, 'prefix': range_pin.PREFIX_SHA, 'cases': cases}
    result = (json.dumps(result, ensure_ascii=True, sort_keys=True, separators=(',', ':')) + '\n').encode()
    args.output.write_bytes(result)
    print(f'{len(cases)} independent render/ID cases; {sum(len(c["ids"]) for c in cases)} token IDs; SHA-256 {hashlib.sha256(result).hexdigest()}')


if __name__ == '__main__':
    main()
