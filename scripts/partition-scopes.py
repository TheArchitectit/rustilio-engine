#!/usr/bin/env python3
"""Render the reviewed RUSTILIO split using AIGGP's data-only setup API.

Each group names its parent number, title, task count, and requirement suffix
mapped to one-based task positions in that group. Keep order stable: identifiers
are ledger keys. Existing parent edges and blockers remain in registry.jsonl.
"""
import argparse
import json
from pathlib import Path
import re
import tempfile

import collaborative_slices_setup as setup

ROOT = Path(__file__).resolve().parents[1]
SLICES = ROOT / 'openspec/slices'
GROUPS = [
    (6, 'Graph ownership and operator matching', 3, {6:[1], 7:[2,3]}),
    (6, 'Independent oracle and two graphs', 3, {8:[1,2,3], 1:[2,3]}),
    (7, 'Pack text and tool contract', 7, {4:[1,2,3,4,5,6], 5:[5,7]}),
    (7, 'JSON, SSE and client limits', 5, {6:[1,2,5], 7:[3,4]}),
    (8, 'Request lifecycle and isolation', 6, {1:[1,4,5,6], 2:[2,3,6]}),
    (8, 'Bounded admission', 5, {3:[1,2,3,4,5]}),
    (10, 'Measurement cells and review', 3, {2:[1,2,3], 5:[1,3], 8:[1,2]}),
    (12, 'Physical occupancy and counters', 2, {4:[1,2], 13:[1,2]}),
    (13, 'Checked descriptors and layout', 5, {1:[1,2,3,4,5]}),
    (13, 'Quant kernels and bounded scratch', 5, {2:[1,2,3,5], 3:[4,5]}),
    (14, 'Tier plan and routing', 5, {4:[1,2,3,5], 5:[4]}),
    (14, 'Row gathers and amplification', 5, {7:[1,5], 8:[1,3], 9:[2], 10:[3], 11:[3], 12:[4]}),
    (14, 'Cancellation, spill and fallback', 4, {6:[1,2,3,4]}),
    (15, 'Approved qualification cell', 5, {14:[1,4], 5:[1,2], 6:[4], 15:[2,3,5], 16:[1], 17:[4,5], 7:[4,5], 8:[1]}),
    (16, 'Calibration parity and fit', 6, {10:[4,5], 2:[4,5], 3:[1,2,3], 4:[3,5,6], 13:[6]}),
    (17, 'Backend selection, parity and transfer', 6, {9:[1,2,3], 1:[2,3,4,5], 11:[6]}),
    (17, 'Split plan and rollback', 3, {12:[1,2,3]}),
    (18, 'Release candidate assembly', 4, {7:[1,2,3,4]}),
    (18, 'Daily-use acceptance', 4, {4:[4], 5:[1,2], 6:[3]}),
    (19, 'Second graph release envelope', 4, {1:[1,2,3,4], 3:[1,3]}),
    (20, 'Independent expansion tracks', 5, {2:[1,2,3,4,5]}),
]


def manifest(registry):
    scope = (SLICES / 'slice-scope.md').read_text()
    table = (SLICES / 'requirement-map.md').read_text()
    specs = {rid:(cap, sid) for rid,cap,sid in re.findall(
        r'^\| (product-[\w-]+) \| ([\w-]+) \| (SL-\d+) \|', table, re.M)}
    packages = {}
    offsets = {}
    for num, title, length, refs in GROUPS:
        sid = f'SL-{num:04d}'
        row = registry[sid]
        name = row['change']
        alias = row['alias']
        folder = ROOT / 'openspec/changes' / name
        pkg = packages.setdefault(name, dict(change=name, alias=name, disposition='active', partitions=[]))
        section = scope.split('## '+sid+' ', 1)[1].split('\n## ', 1)[0]
        owned = section.split('**Owned tasks:** ')[1].splitlines()[0].split(', ')
        start = offsets.get(sid, 0)
        end = offsets[sid] = start + length
        tasks = owned[start:end]
        bodies = {i:(flag.lower()=='x', body) for flag,i,body in re.findall(
            r'^- \[([ xX])\] (\S+) (.+)$', (folder/'tasks.md').read_text(), re.M)}
        reqs = []
        for suffix, positions in refs.items():
            rid = f'{name}-{suffix:02d}'
            cap, owner = specs[rid]
            if owner != sid:
                raise ValueError('wrong parent: '+rid)
            path = folder / 'specs' / cap / 'spec.md'
            heading = re.search(r'### Requirement: ([^\n]+)\s+<!-- id: '+rid+r' -->', path.read_text())
            reqs.append(dict(id=rid, spec_path=path.relative_to(ROOT).as_posix(), title=heading[1],
                             task_refs=[tasks[i-1] for i in positions]))
        deps = [pkg['partitions'][-1]['title']] if start else []
        # P4.2a's gather and tier contracts can be authored separately; both feed P4.2b.
        if num == 14 and start:
            deps = [] if start == 5 else [p['title'] for p in pkg['partitions'][-2:]]
        pkg['partitions'].append(dict(title=alias+' '+title, depends_on=deps, requirements=reqs,
            tasks=[dict(id=i, section=alias, text=bodies[i][1], checked=bodies[i][0]) for i in tasks]))
        if end > len(owned):
            raise ValueError('too many tasks: '+alias)
        if end == len(owned):
            offsets.pop(sid)
    if offsets:
        raise ValueError('incomplete task coverage: '+str(offsets))
    return dict(schema=setup.SCHEMA, packages=list(packages.values()))


def render():
    registry = {r['id']:r for r in map(json.loads,(SLICES/'registry.jsonl').read_text().splitlines())}
    aliases = {r['alias']:r['id'] for r in registry.values()}
    data = manifest(registry)
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp)/'manifest.json'
        source.write_text(json.dumps(data))
        rows = setup.make_rows(*setup.load_manifest(source, ROOT))
    # Setup creates ONE parent per package; RUSTILIO has multiple preserved parents.
    by_pt = {}
    for row in rows['partitions.jsonl']:
        row['slice'] = by_pt[row['id']] = aliases[row['title'].split()[0]]
    for row in rows['requirement-tasks.jsonl']:
        row['slice'] = by_pt[row['partition']]
    for row in rows['dispositions.jsonl']:
        row.pop('slice')
    return {name: ''.join(json.dumps(r, sort_keys=True)+'\n' for r in rows[name])
            for name in ('partitions.jsonl','task-map.jsonl','requirement-tasks.jsonl','dispositions.jsonl')}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--write', action='store_true', help='update derived metadata only')
    args = parser.parse_args()
    for filename, text in render().items():
        path = SLICES / filename
        if args.write:
            path.write_text(text)
        elif not path.exists() or path.read_text() != text:
            raise SystemExit('scope drift: '+filename)
        print(filename, len(text.splitlines()))
