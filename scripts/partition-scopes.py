#!/usr/bin/env python3
"""Render the reviewed RUSTILIO split using AIGGP's data-only setup API.

Each group names its parent number, title, task count, and requirement suffix
mapped to one-based task positions in that group. Keep order stable: identifiers
are ledger keys. Existing parent edges and blockers remain in registry.jsonl.
"""
# spec: validator-conformance-corrections-01
import argparse
import hashlib
import json
import subprocess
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
    (8, 'Bounded admission', 12, {3:[1,2,3,4,5], 8:[6,7,8,9,10,11,12]}),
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
    (21, 'Bind MiniCPM5-15B-A2.5B and verify its routed experts on CPU', 5, {1:[1,2,5], 2:[3,4]}),
    (22, 'List the bound model on the loopback server', 5, {4:[1,2,3,4,5]}),
    (23, 'Serve MiniCPM5-15B-A2.5B: identity-gated small-MoE graph bring-up', 5, {3:[1,2,3,4,5]}),
    (24, 'Context-bounded loopback budgets and responsive control routes', 6, {5:[1,2,5], 6:[3,4,5,6]}),
    (25, 'Batched prefill for the served dense graph', 5, {18:[1,2,3,4,5]}),
    (26, 'Batched-prefill device-kernel follow-up: full-tile Q6_K reads, CUDA scratch pooling and on-device Q8_K quantization', 3, {19:[1,2,3]}),
    (27, "Bring two over-limit requirement statements inside the pinned validator's limit", 3, {1:[1,2,3]}),
    (28, 'Live-lane test governance', 3, {16:[1,2,3]}),
    (29, 'Repeated-L6 capture runner', 2, {17:[1,2]}),
    (30, 'Tier plan enforcement', 2, {13:[1,2]}),
    (31, 'Served prefill is measurable with counters and a reference arm', 2, {20:[1,2]}),
    (32, 'A second graph runs the all-expert Bienenelfe layout on the device', 5, {21:[1,2,3,4,5]}),
    (33, 'A MiniCPM5 layer is read at the quantization type its tensors store', 2, {4:[1,2]}),
    (34, 'Work is pushed before any check runs', 3, {18:[1,2,3]}),
    (35, 'Every gate is accounted for and every dependency rule has a stated reason', 2, {19:[1,2]}),
    (36, 'Pinned dependencies with known advisories are upgraded and the rest stay visible', 2, {20:[1,2]}),
    (37, 'Model licence records name the licence and the use decision', 1, {21:[1]}),
    (38, 'The engine installs as a versioned binary with one managed service', 3, {8:[1,2,3]}),
    (39, 'The engine is split into a base crate and three leaf crates with no behavior change', 5, {9:[1,2,3,4,5]}),
    (40, 'Claims are short leases with a 24-hour stale threshold and an audited lead override', 2, {22:[1,2]}),
    (41, 'Claim eligibility does not depend on other work', 2, {23:[1,2]}),
    (42, 'Served inference performance improves on the measured laptop cell', 3, {22:[1,2,3]}),
    (43, 'The loopback settings surface is complete, validated and persistent', 4, {9:[1,2,3,4]}),
    (44, 'RAM and SSD tiers serve the resident path with measured locality', 5, {14:[1,2,3,4,5]}),
    (45, 'Per-tensor placement feeds the RAM and SSD tiers', 4, {15:[1,2,3,4]}),
    (46, 'Every served model reads through the tiered cache', 3, {16:[1,2,3]}),
    (47, 'Cache attribution and read-ahead stay measured and bounded', 3, {17:[1,2,3]}),
    (48, 'A quantizing engine path is judged under a declared engine-parity class', 3, {23:[1,2,3]}),
    (49, 'A MiniCPM5 served row names the backend it ran and the operators it placed', 3, {5:[1,2,3]}),
]

# These historical task ranges were appended after TK-0095, not allocated
# in package order. Never let setup's temporary numbering escape into Git.
LATE_TASKS = {21: 103, 22: 108, 23: 113, 24: 118, 25: 124, 26: 129, 27: 132, 28: 135, 29: 138, 30: 140, 31: 142, 32: 144, 33: 149, 34: 151, 35: 154, 36: 156, 37: 158, 38: 161, 39: 164, 40: 169, 41: 171, 42: 173, 43: 176, 44: 180, 45: 185, 46: 189, 47: 192, 48: 195, 49: 198}
SECTIONS = {21: '1', 22: '1', 23: '2', 24: '3', 25: '4', 26: '5', 27: '2', 28: 'P0.4a', 29: 'P0.4b', 30: 'P4.3', 31: 'P5.2d', 32: 'P5.3', 33: '3', 34: 'P0.5', 35: 'P0.6', 36: 'P0.7', 37: 'P0.8', 38: 'P6.2e', 39: 'P1.3', 40: 'P0.9', 41: 'P0.10', 42: 'P5.2e', 43: 'P6.2f', 44: 'P4.4', 45: 'P4.5', 46: 'P4.6', 47: 'P4.7', 48: 'P5.2f', 49: 'P5.2g'}
TARGETS = [('product-loopback', 'request-lifecycle', 'product-loopback-08', 'TK-0132'),
           ('qwen36-local-chat-api', 'local-chat-api', 'qwen36-local-chat-api-02', 'TK-0133')]


def local(body):
    return re.sub(r'^\d+\.\d+ ', '', body)


def task_bodies(folder, num, tasks):
    lines = re.findall(r'^- \[([ xX])\] (.+)$', (folder / 'tasks.md').read_text(), re.M)
    # Older adapters published unnumbered rows, and a change may spell its
    # local task numbers by its own section headings (the pinned validator
    # requires that) while the ledger keeps the slice-scope group prefix.
    # Match by stable leading words, not a line number that a new task could
    # silently displace.
    anchors = {
        21: ('Resolve the exact provider pin', 'Bind the full real descriptor', 'Implement the layer-one',
             'Match real pinned ranges', 'Verify cumulative clean-main'),
        22: ('Add a GET models route', 'List the bound model', 'Answer one model', 'Refuse non-GET',
             'Extend the loopback suite with the route matrix'),
        23: ('Re-verify the publisher', 'Stand up the MiniCPM5', 'Gate the CPU graph',
             'Serve the bound graph', 'Record evidence rows and open gaps'),
        24: ('Remove the fixed 64 KiB', 'Accept any positive max_tokens', 'Serve connections on worker',
             'Answer a second concurrent', 'Extend the loopback suite: a body', 'Record evidence rows and open gaps'),
        25: ('Profile the current serve-qwen35', 'Add a batched prefill', 'Prove parity on a pinned',
             'Wire serve-qwen35', 'Record evidence rows and open gaps; no decode'),
        49: ('Select the backend the CLI declares', 'Print the composition an executed run',
             'Run the served row on a supervised cell'),
    }
    result = {}
    for i, key in enumerate(tasks):
        if num in anchors:
            prefix = anchors[num][i]
            # A change-local number is its own spelling, not the ledger key.
            hits = [(flag.lower() == 'x', local(body))
                    for flag, body in lines if local(body).startswith(prefix)]
        else:
            prefix = key + ' '
            hits = [(flag.lower() == 'x', body[len(prefix):])
                    for flag, body in lines if body.startswith(prefix)]
        if len(hits) != 1:
            raise ValueError(f'{folder.name}: expected one source for {key} ({prefix})')
        result[key] = hits[0]
    return result


def manifest(registry):
    scope = (SLICES / 'slice-scope.md').read_text()
    table = (SLICES / 'requirement-map.md').read_text()
    specs = {}
    for rid, cap, owner in re.findall(r'^\| ([\w-]+) \| ([\w-]+) \| (SL-\d+) \|', table, re.M):
        if rid in specs:
            raise ValueError('duplicate requirement: ' + rid)
        specs[rid] = cap, owner
    packages = {}
    offsets = {}
    identities = {}
    next_task = 1
    for index, (num, title, length, refs) in enumerate(GROUPS, 1):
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
        bodies = task_bodies(folder, num, tasks)
        if index <= 21:
            title = alias + ' ' + title
        elif index >= 28:
            title = GROUPS[index - 1][1]
        numbers = list(range(LATE_TASKS.get(num, next_task), LATE_TASKS.get(num, next_task) + length))
        if index == 6:
            numbers[5:] = range(96, 103)
        next_task += 5 if index == 6 else length
        identities[name, title] = (f'PT-{index:04d}', sid, [f'TK-{n:04d}' for n in numbers])
        # The split-plan and prefill sections both use 4.1-4.3. Qualify
        # source numbers within setup, then restore their public spelling.
        raw = {i: f'{sid}.{i}' for i in tasks}
        reqs = []
        for suffix, positions in refs.items():
            rid = f'{name}-{suffix:02d}'
            cap, owner = specs[rid]
            if owner != sid:
                raise ValueError('wrong parent: '+rid)
            path = folder / 'specs' / cap / 'spec.md'
            heading = re.search(r'### Requirement: ([^\n]+)\s+<!-- id: '+rid+r' -->', path.read_text())
            reqs.append(dict(id=rid, spec_path=path.relative_to(ROOT).as_posix(), title=heading[1],
                             task_refs=[raw[tasks[i-1]] for i in positions]))
        deps = [pkg['partitions'][-1]['title']] if start else []
        # P4.2a's gather and tier contracts can be authored separately; both feed P4.2b.
        if num == 14 and start:
            deps = [] if start == 5 else [p['title'] for p in pkg['partitions'][-2:]]
        if num == 26:
            deps = [GROUPS[25][1]]
        if num >= 28:
            title = GROUPS[index - 1][1]
        pkg['partitions'].append(dict(title=title, depends_on=deps, requirements=reqs,
            tasks=[dict(id=raw[i], section=SECTIONS.get(num, alias), text=bodies[i][1], checked=bodies[i][0]) for i in tasks]))
        if end > len(owned):
            raise ValueError('too many tasks: '+alias)
        if end == len(owned):
            offsets.pop(sid)
    if offsets:
        raise ValueError('incomplete task coverage: '+str(offsets))
    return dict(schema=setup.SCHEMA, packages=list(packages.values())), identities


# Published fingerprints are historical claim inputs, not a statement that
# the current spec has the same bytes. Never re-stamp unrelated partitions.
INPUT_REVISION = '27f354827527ca142745040ea62ea8688a3e2c60'


class MissingInput(Exception):
    pass


def published(path):
    result = subprocess.run(['git', 'show', INPUT_REVISION + ':' + path],
                            cwd=ROOT, capture_output=True)
    if result.returncode:
        raise MissingInput(f'need full history for {INPUT_REVISION}:{path}')
    return result.stdout


def correction_targets(part):
    targets = []
    seen = set(part['requirements'])
    for change, capability, rid, tk in TARGETS:
        path = f'openspec/changes/{change}/specs/{capability}/spec.md'
        canonical = f'{change}:{rid}'
        if canonical in seen or tk not in part['tasks']:
            raise ValueError('overlapping target or unknown task: ' + canonical)
        seen.add(canonical)
        source = published(path)
        marker = f'<!-- id: {rid} -->'.encode()
        if any(data.count(marker) != 1 for data in (source, setup.spec_bytes(ROOT, path, rid))):
            raise ValueError('missing or duplicate correction target: ' + rid)
        targets.append(dict(requirement=canonical, task=tk, spec_path=path,
                            input_revision=INPUT_REVISION, spec_sha256=hashlib.sha256(source).hexdigest()))
    return targets


def retain_history(filename, rows):
    # A new scope revision must explicitly opt in to refreshing a binding.
    keys = {'task-map.jsonl': 'tk', 'requirement-tasks.jsonl': 'requirement'}
    key = keys[filename]
    original = {r[key]: r for r in map(json.loads, published('openspec/slices/' + filename).splitlines())}
    for row in rows:
        old = original.get(row[key])
        if not old:
            continue
        if key == 'tk':
            fixed = ('change', 'section', 'task')
        else:
            fixed = ('change', 'reqid', 'partition', 'slice', 'spec_path', 'tasks', 'sources')
        if any(row[k] != old[k] for k in fixed):
            raise ValueError('unreviewed scope change: ' + row[key])
        row.update(old)


# Fields that DEFINE a claimed scope: what the partition owns and names. A
# change to one of these is a scope revision and needs the claim released.
SCOPE_DEFINING = ('change', 'reqid', 'requirement', 'partition', 'slice',
                  'spec_path', 'tasks', 'sources', 'title', 'edit_targets',
                  'id')
# Derived stamps (the spec digest and the audit flags) refresh with the tree
# they measure; the claim binds the ledger's immutable snapshot of the row, so
# a stamp refresh is never a scope revision (2027-01-01, after the
# completion-audit closure-table wiring moved spec bytes under a claimed PT-0028
# scope and the published stamps could not be republished).


def scope_changed(old, new):
    return any(old.get(k) != new.get(k) for k in SCOPE_DEFINING)


def check_publication(state):
    if state.get('state') != 'proposed' or state.get('claim'):
        raise ValueError('PT-0028 must be released before publishing its scope')


def require_released():
    result = subprocess.run(['python3', '-B', 'scripts/collaboration.py', 'status', 'PT-0028'],
                            cwd=ROOT, capture_output=True, text=True)
    if result.returncode:
        raise MissingInput('cannot verify PT-0028 with the authoritative ledger')
    check_publication(json.loads(result.stdout)['status'])


def protect_ids(filename, rows):
    path = SLICES / filename
    if not path.exists():
        return
    fields = {'partitions.jsonl': ('id', 'slice', 'change', 'tasks'),
              'task-map.jsonl': ('tk', 'change', 'task', 'section'),
              'requirement-tasks.jsonl': ('requirement', 'partition', 'slice'),
              'dispositions.jsonl': ('change',)}[filename]
    key = fields[0]
    current = {r[key]: r for r in rows}
    if len(current) != len(rows):
        raise ValueError('duplicate identity in ' + filename)
    for old in map(json.loads, path.read_text().splitlines()):
        # One-time repair of the released, directory-only registration.
        if (filename == 'requirement-tasks.jsonl' and old.get('partition') == 'PT-0028'
                and old[key] == 'qwen36-local-chat-api:qwen36-local-chat-api-02'
                and old.get('spec_sha256') == '' and 'validator-conformance-corrections:validator-conformance-corrections-01' in current):
            continue
        new = current.get(old[key])
        if not new or any(old[f] != new[f] for f in fields):
            raise ValueError(f'{filename}: refusing to drop or renumber {old[key]}')


def render():
    registry = {r['id']:r for r in map(json.loads,(SLICES/'registry.jsonl').read_text().splitlines())}
    data, identities = manifest(registry)
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp)/'manifest.json'
        source.write_text(json.dumps(data))
        rows = setup.make_rows(*setup.load_manifest(source, ROOT))
    parts, tasks, bindings = (rows[name + '.jsonl'] for name in ('partitions', 'task-map', 'requirement-tasks'))
    by_pt = {p['id']: identities[p['change'], p['title']] for p in parts}
    by_tk = {old: new for p in parts for old, new in zip(p['tasks'], by_pt[p['id']][2], strict=True)}
    for p in parts:
        p['id'], p['slice'], p['tasks'] = by_pt[p['id']]
        p['depends_on'] = [by_pt[dep][0] for dep in p['depends_on']]
        if p['id'] == 'PT-0028':
            p['edit_targets'] = correction_targets(p)
    for t in tasks:
        t['tk'] = by_tk[t['tk']]
        t['task'] = t['task'].split('.', 1)[1]
    for b in bindings:
        b['partition'], b['slice'], _ = by_pt[b['partition']]
        b['tasks'] = [by_tk[tk] for tk in b['tasks']]
        b['sources'] = {key.split('.', 1)[1]: value for key, value in b['sources'].items()}
    retain_history('task-map.jsonl', tasks)
    retain_history('requirement-tasks.jsonl', bindings)
    parts.sort(key=lambda p: p['id'])
    tasks.sort(key=lambda t: t['tk'])
    bindings.sort(key=lambda b: 'PT-0021a' if b['reqid'] == 'product-loopback-08' else b['partition'])
    for row in rows['dispositions.jsonl']:
        row.pop('slice')
        if row['change'] in ('minicpm5-packed-moe', 'qwen36-local-chat-api'):
            row['slice'] = next(p['slice'] for p in parts if p['change'] == row['change'])
    results = {}
    for name in ('partitions.jsonl', 'task-map.jsonl', 'requirement-tasks.jsonl', 'dispositions.jsonl'):
        protect_ids(name, rows[name])
        results[name] = ''.join(json.dumps(r, sort_keys=True)+'\n' for r in rows[name])
    return results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--write', action='store_true', help='update derived metadata only')
    args = parser.parse_args()
    try:
        outputs = render()
        if args.write:
            def scope_rows(text):
                return [r for r in map(json.loads, text.splitlines())
                        if r.get('id', r.get('partition')) == 'PT-0028']

            for name in ('partitions.jsonl', 'requirement-tasks.jsonl'):
                before = {r.get('requirement', r.get('id')): r
                          for r in scope_rows((SLICES / name).read_text())}
                after = {r.get('requirement', r.get('id')): r
                         for r in scope_rows(outputs[name])}
                if set(before) != set(after) or any(
                        scope_changed(before[k], after[k]) for k in before):
                    require_released()
        for filename, text in outputs.items():
            path = SLICES / filename
            if not path.exists() or path.read_text() != text:
                if not args.write:
                    raise SystemExit('scope drift: ' + filename)
                path.write_text(text)
            print(filename, len(text.splitlines()))
    except MissingInput as exc:
        print('partition-scopes NOT_RUN:', exc)
        raise SystemExit(3)
    except (ValueError, setup.SetupError) as exc:
        raise SystemExit('partition-scopes FAIL: ' + str(exc))
