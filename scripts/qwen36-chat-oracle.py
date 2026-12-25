#!/usr/bin/env python3
"""Independently render the pinned GGUF template and tokenize exact text cases."""
import argparse
import hashlib
import json
from pathlib import Path
import tempfile

from gguf import GGUFReader
from jinja2.sandbox import ImmutableSandboxedEnvironment
from tokenizers import Tokenizer

HEADER_SHA = 'c459e3b583bcc17a3492b19802bc681623b91243e329bc0e864bbd52363ba59f'
TEMPLATE_SHA = '55d4931433fe502b794226ee7f4d206a6bdd436ac9f80eb7d8ebb4c639f9ea0c'
TOKENIZER_SHA = '5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42'
PACK_LEN = 22_853_663_008
PREFIX_LEN = 16 * 1024 * 1024


def verified(data, digest):
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError('wrong pinned artifact')
    return data


def build(root):
    with (root / 'ranges-compact.bin').open('rb') as src:
        prefix = verified(src.read(PREFIX_LEN), HEADER_SHA)
    with tempfile.NamedTemporaryFile(dir=root) as f:
        f.write(prefix)
        f.truncate(PACK_LEN)
        f.flush()
        reader = GGUFReader(f.name)
        source = reader.fields['tokenizer.chat_template'].contents()
        verified(source.encode('utf-8'), TEMPLATE_SHA)
        eos = reader.fields['tokenizer.ggml.eos_token_id'].contents()
    tokenizer = Tokenizer.from_buffer(verified((root / 'tokenizer.json').read_bytes(), TOKENIZER_SHA))
    # The same sandbox class HF Transformers uses for regular Jinja chat format rendering.
    def raise_exception(reason):
        raise ValueError(reason)
    env = ImmutableSandboxedEnvironment(trim_blocks=True, lstrip_blocks=True)
    env.globals['raise_exception'] = raise_exception
    template = env.from_string(source)
    encode = lambda text: tokenizer.encode(text, add_special_tokens=False).ids
    stop_ids = [encode(s)[0] for s in ('<|im_end|>', '<|endoftext|>') if len(encode(s)) == 1]
    if stop_ids != [248046, 248044] or eos != stop_ids[0]:
        raise ValueError('packed primary EOS disagrees with marked Qwen stop IDs')

    def msg(role, content, reasoning_content=None):
        return dict(role=role, content=content, reasoning_content=reasoning_content)

    def case(name, messages, enable_thinking, preserve_thinking):
        options = dict(enable_thinking=enable_thinking, preserve_thinking=preserve_thinking)
        rendered = template.render(messages=messages, tools=None, add_generation_prompt=True, **options)
        return dict(name=name, messages=messages, **options, rendered=rendered, ids=encode(rendered))

    history = [msg('developer', ' Use text only.\n'), msg('system', '\u2003Be concise.\t'),
               msg('user', ' Hi! '), msg('assistant', ' Hello. ', '\u001c Earlier thought. \u001f'),
               msg('user', '\u0085Say “ok” in \u65E5\u672C\u8A9E. \n')]
    cases = [case('first-thinking', [msg('user','Hi')], True, False),
             case('first-no-thinking', [msg('user','Hi')], False, False),
             case('merged-instructions-history-retained', history, True, True),
             case('merged-instructions-history-stripped', history, False, False),
             case('empty-header', [msg('system',' \t'), msg('user','Hi')], False, True),
             case('two-empty-headers', [msg('system',' \t'), msg('developer',''), msg('user','Hi')], False, True),
             case('empty-reasoning-history', [msg('user',' Hi '), msg('assistant','Hello'), msg('user',' Next. ')], True, True)]
    dest = root / 'chat-oracle.json'
    dest.write_text(json.dumps(dict(cases=cases, stop_ids=stop_ids), ensure_ascii=False), encoding='utf-8')
    print('Jinja rendered', len(cases), 'cases;', sum(len(c['ids']) for c in cases), 'IDs; stop IDs', stop_ids)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('root', type=Path)
    build(p.parse_args().root)
