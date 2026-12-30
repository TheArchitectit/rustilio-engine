#!/usr/bin/env python3
"""Register the four follow-up partitions from their owning packages.

Idempotent: a second run changes nothing. Every row is derived from the
files this script writes, so scripts/partition-scopes.py stays the source.
"""
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
SLICES = ROOT / 'openspec/slices'

BODIES = [
    dict(num=28, change='product-evidence', cap='gate-integrity', rid='product-evidence-16',
         alias='P0.4a', title='Live-lane test governance',
         shall='A test that can only pass with a held artifact or a device SHALL be a live-lane row: ignored by default, marked with exactly one live-lane id and declared once in the live-lane manifest. The live-lane plan SHALL refuse an unknown row, pin or cell, a non-opt-in row, a missing artifact variable and an artifact whose size or digest differs from its pin.',
         scenarios=[('Default build ignores every live row', 'the default check path runs with no artifact and no device', 'every live-lane test is ignored with its reason and the suite needs no model bytes'),
                    ('Marker and manifest agree', 'a live test is added, renamed or relabelled', 'the policy test fails until the test carries exactly one marker and the manifest declares that row once'),
                    ('Plan refuses a mismatched artifact', 'the named artifact differs in size or digest from its pin', 'the plan refuses before any execution and names the mismatch')],
         tasks=[('6.1', 'Land the live-lane policy core: the manifest, the fail-closed plan and the trigger fixture.'),
                ('6.2', 'Label every live test with one marker and one manifest row, including the rows added after the snapshot.'),
                ('6.3', 'Record the policy state and open gaps: every row opt-in and HOLD, no live row qualified.')]),
    dict(num=29, change='product-evidence', cap='gate-integrity', rid='product-evidence-17',
         alias='P0.4b', title='Repeated-L6 capture runner',
         shall='A capture-gate runner SHALL select its named test by its module-qualified name, SHALL require the harness to report one running and one passed test, and SHALL treat a zero-test run as a failure rather than a pass. Its pinned capture set SHALL be verified before any test runs.',
         scenarios=[('Real selection', 'the runner selects its test with the lib target and the qualified name', 'the harness reports running 1 test and the runner accepts only that shape'),
                    ('Zero-test run is refused', 'the selection matches no test or the name is unqualified', 'the runner exits non-zero and does not print a pass line'),
                    ('Capture pins verified first', 'a capture file differs from its pinned digest', 'the runner stops before Cargo and names the mismatched file')],
         tasks=[('7.1', 'Land the repeated-L6 capture runner with its pin table and a pass assertion that requires one running and one passed test.'),
                ('7.2', 'Record that the gate PASS stays NOT_RUN without an external capture tree.')]),
    dict(num=30, change='product-efficiency', cap='residency-policy', rid='product-efficiency-13',
         alias='P4.3', title='Tier plan enforcement',
         shall='A tier plan SHALL report device bytes as known or unknown, never as a pinned zero. Its admission threshold SHALL equal the sum of the tier budgets the route admits against, and its segments SHALL be bounded by the artifact and sum to it exactly before placement.',
         scenarios=[('Unknown device bytes are not zero', 'the device byte count is not established', 'the plan reports unknown and no placement treats it as zero bytes'),
                    ('Threshold follows the admitted budgets', 'a route admits a set of tiers', 'the plan threshold equals the sum of those budgets, and a set above it is refused'),
                    ('Segments cover the artifact', 'segments are assigned before placement', 'each segment lies within the artifact and the set sums to the artifact size, or the plan is refused')],
         tasks=[('8.1', 'Make TierPlan device bytes known or unknown instead of a pinned zero, with the admission threshold derived from the admitted tier budgets.'),
                ('8.2', 'Bound every segment by the artifact and require the set to sum to it before placement.')]),
    dict(num=31, change='product-accelerator', cap='accelerated-inference', rid='product-accelerator-20',
         alias='P5.2d', title='Served prefill is measurable with counters and a reference arm',
         shall='The engine SHALL expose opt-in profiling counters for device calls and bytes, and the served path SHALL support a reference prefill arm selected explicitly and refused on any other value. Counters and the arm SHALL change no default output.',
         scenarios=[('Counters are opt-in', 'the profiling feature is not enabled', 'no counter is collected and output is identical to the build without the feature'),
                    ('Reference arm is explicit', 'the served arm variable names the reference or the batched arm', 'the session uses the named arm and reports it; any other value is refused, never defaulted'),
                    ('Entry-point parity', 'both arms run the same pinned prompt', 'each arm matches its own entry point within the declared tolerance and the same greedy id')],
         tasks=[('9.1', 'Land opt-in profiling counters for device calls and bytes, off by default.'),
                ('9.2', 'Land the served reference arm behind its feature, refused on any value other than the two named arms.')]),
]

GROUP_ROWS = [
    "(28, 'Live-lane test governance', 3, {16:[1,2,3]}),",
    "(29, 'Repeated-L6 capture runner', 2, {17:[1,2]}),",
    "(30, 'Tier plan enforcement', 2, {13:[1,2]}),",
    "(31, 'Served prefill is measurable with counters and a reference arm', 2, {20:[1,2]}),",
]
SCOPE_ROWS = [
    (28, 'P0.4a', 'product-evidence', 'product-evidence-16', '6.1, 6.2, 6.3'),
    (29, 'P0.4b', 'product-evidence', 'product-evidence-17', '7.1, 7.2'),
    (30, 'P4.3', 'product-efficiency', 'product-efficiency-13', '8.1, 8.2'),
    (31, 'P5.2d', 'product-accelerator', 'product-accelerator-20', '9.1, 9.2'),
]


def append_once(path, text, marker):
    if marker in path.read_text():
        return
    path.write_text(path.read_text().rstrip() + text)


def main():
    reg_path = SLICES / 'registry.jsonl'
    parts_path = SLICES / 'partitions.jsonl'
    rt_path = SLICES / 'requirement-tasks.jsonl'
    tm_path = SLICES / 'task-map.jsonl'
    disp_path = SLICES / 'dispositions.jsonl'
    dispositions = [json.loads(l) for l in disp_path.read_text().splitlines() if l.strip()]
    for body in BODIES:
        sid, pt = f"SL-{body['num']:04d}", f"PT-{body['num'] + 1:04d}"
        spec = ROOT / f"openspec/changes/{body['change']}/specs/{body['cap']}/spec.md"
        append_once(spec, f"\n\n### Requirement: {body['title']}\n<!-- id: {body['rid']} -->\n{body['shall']}\n"
                    + ''.join(f"\n#### Scenario: {n}\n- **WHEN** {w}\n- **THEN** {t}\n" for n, w, t in body['scenarios'])
                    + f"\n#### Closure\n\n| Requirement | State | Implementation | Verification |\n| --- | --- | --- | --- |\n"
                    + f"| {body['rid']} | PARTIAL | registered follow-up; lands through {pt} | NOT_RUN until {pt}'s evidence is reviewed |\n",
                    f'id: {body["rid"]}')
        tasks = ROOT / f"openspec/changes/{body['change']}/tasks.md"
        append_once(tasks, f"\n\n## {body['alias']} — {body['title']} (row {body['rid']})\n\n"
                    + ''.join(f"- [ ] {n} {text}\n" for n, text in body['tasks']), body['rid'])
        tks = [f'TK-{132 + 2 * i + j + 1:04d}' for i, b in enumerate(BODIES) for j in range(len(b['tasks']))
                if b is body] if False else None
        # Task ids: TK-0135.. in body order.
        offset = 135 + sum(len(b['tasks']) for b in BODIES[:BODIES.index(body)])
        tks = [f'TK-{offset + i:04d}' for i in range(len(body['tasks']))]
        reg = {'alias': body['alias'], 'change': body['change'], 'depends_on': [], 'dep_notes': {},
               'id': sid, 'integration': 'main'}
        part = {'blocked_on': [], 'change': body['change'], 'depends_on': [],
                 'id': pt, 'requirements': [f"{body['change']}:{body['rid']}"], 'slice': sid,
                 'tasks': tks, 'title': body['title']}
        digest = hashlib.sha256(spec.read_bytes()).hexdigest()
        binding = {'binding': 'manifest', 'binding_complete': True, 'change': body['change'],
                   'partition': pt, 'reqid': body['rid'], 'requirement': f"{body['change']}:{body['rid']}",
                   'resolved': True, 'slice': sid,
                   'sources': {n: 'setup-manifest' for n, _ in body['tasks']},
                   'spec_path': spec.relative_to(ROOT).as_posix(), 'spec_sha256': digest,
                   'tasks': tks, 'title': body['title']}
        tmap = [{'change': body['change'], 'checked': False, 'section': body['alias'],
                 'summary': text[:100], 'task': n, 'text_sha256': hashlib.sha256(text.encode()).hexdigest(),
                 'tk': tk} for tk, (n, text) in zip(tks, body['tasks'])]
        for path, row, key in ((reg_path, reg, 'id'), (parts_path, part, 'id'),
                               (rt_path, binding, 'requirement'), (tm_path, None, None)):
            rows = [json.loads(l) for l in path.read_text().splitlines() if l.strip()]
            if row is None:
                for tm in tmap:
                    if not any(r['tk'] == tm['tk'] for r in rows):
                        rows.append(tm)
            elif not any(r[key] == row[key] for r in rows):
                rows.append(row)
            path.write_text(''.join(json.dumps(r, sort_keys=True) + '\n' for r in rows))
        if not any(d['change'] == body['change'] for d in dispositions):
            dispositions.append({'change': body['change'], 'disposition': 'active',
                                 'note': 'manifest-declared execution disposition, not execution approval'})
        append_once(SLICES / 'slice-scope.md',
                    f"\n\n## {sid} ({body['alias']}) — package: {body['change']}\n\n"
                    f"- **Owned requirements:** {body['rid']}\n"
                    f"- **Owned tasks:** {', '.join(n for n, _ in body['tasks'])}\n"
                    f"- **Acceptance rows:** {body['rid']} is proven by {pt}'s reviewed evidence; no device result is claimed from the default check path.\n",
                    f'## {sid} ')
        append_once(SLICES / 'requirement-map.md',
                    f"\n| {body['rid']} | {body['cap']} | {sid} | {body['title']}; carried by {pt} |",
                    f'| {body["rid"]} |')
    disp_path.write_text(''.join(json.dumps(d, sort_keys=True) + '\n' for d in dispositions))
    gen = ROOT / 'scripts/partition-scopes.py'
    src = gen.read_text()
    anchor = "    (27, \"Bring two over-limit requirement statements inside the pinned validator's limit\", 3, {1:[1,2,3]}),\n"
    extra = ''.join('    ' + row + '\n' for row in GROUP_ROWS)
    if GROUP_ROWS[0] not in src:
        assert anchor in src
        src = src.replace(anchor, anchor + extra)
        src = src.replace("LATE_TASKS = {21: 103, 22: 108, 23: 113, 24: 118, 25: 124, 26: 129, 27: 132}",
                         "LATE_TASKS = {21: 103, 22: 108, 23: 113, 24: 118, 25: 124, 26: 129, 27: 132, 28: 135, 29: 138, 30: 140, 31: 142}")
        src = src.replace("SECTIONS = {21: '1', 22: '1', 23: '2', 24: '3', 25: '4', 26: '5', 27: '2'}",
                         "SECTIONS = {21: '1', 22: '1', 23: '2', 24: '3', 25: '4', 26: '5', 27: '2', 28: 'P0.4a', 29: 'P0.4b', 30: 'P4.3', 31: 'P5.2d'}")
        src = src.replace("        if index <= 21:\n            title = alias + ' ' + title",
                          "        if index <= 21:\n            title = alias + ' ' + title\n        elif index >= 28:\n            title = GROUPS[index - 1][1]")
        src = src.replace("        if num == 26:\n            deps = [GROUPS[25][1]]",
                          "        if num == 26:\n            deps = [GROUPS[25][1]]\n        if num >= 28:\n            title = GROUPS[index - 1][1]")
        gen.write_text(src)
    print('registered', len(BODIES), 'follow-up partitions')


if __name__ == '__main__':
    main()
