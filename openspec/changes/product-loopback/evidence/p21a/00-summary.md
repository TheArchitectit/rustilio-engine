# P2.1a pack-scoped text and tool contract — implementation record

**Slice:** SL-0007, partition PT-0003. Tasks TK-0007..TK-0013 (2.1a.1..2.1a.7).
**State:** contracts, corpora, tool fixtures and the independent render/token/stop
oracle are written and exercised by the standard-library suite at the head below.
The writer records no tick; the independent post-commit audit owns every tick.
**Safety:** P2.1a runs no model. No weight, template or tokenizer body is read,
stored or run. No GPU, device, driver, runner, download or network action. Every
vector is synthetic and labelled so.

## Deliverables and mapping

| Task | Artifact | State |
| --- | --- | --- |
| 2.1a.1 (TK-0007) | `contracts/text-contract.schema.v1.json`, `contracts/rejection-rules.v1.json` | measured (structural) |
| 2.1a.2 (TK-0008) | `contracts/pack-M-01.json` | pinned identity and geometry; template and specials unmeasured |
| 2.1a.3 (TK-0009) | `contracts/pack-M-06.json` | pinned identity and geometry; template and specials unmeasured |
| 2.1a.4 (TK-0010) | `contracts/pack-M-13.json` | pinned identity, geometry, template SHA-256, EOS and tokenizer SHA-256 |
| 2.1a.5 (TK-0011) | `contracts/malformed-corpus.v1.json` | measured (classifier agrees on all 15 cases) |
| 2.1a.6 (TK-0012) | `tests/test_text_contract.py`, `contracts/oracle-vectors.v1.json` | synthetic vectors PASS; real-pack rows NOT_RUN |
| 2.1a.7 (TK-0013) | `contracts/tool-dialect.v1.json` | measured (one complete event, five typed rejections) |

## What is pinned, and what is not

Identity is the portfolio-manifest row and its measured whole-file SHA-256; no
path, device or inode is stored (D-REV-1). Template facts are pinned only where
measured: M-13's template SHA-256 `273d8e…` and dialect `chatml`, model EOS
248046, whose stop set is the single token 248046, tokenizer SHA-256 `0997f4...`.
For M-01 and M-06
the template revision, SHA-256, dialect, EOS and end-of-turn are null and listed
in `unmeasured`; a request against either resolves to `unsupported_pack` or
`header_only_pack`, never a family-name guess or fallback.

## Oracle scope and NOT_RUN rows

The oracle renders the declared ChatML dialect, maps special literals to exact
ids and scans decoded text for a stop with a held-back prefix, with no code
shared with the engine. The synthetic vectors pass. The real-pack rows are
recorded NOT_RUN, not a pass:

| Pack | Gate | Result | Blocker | Owner | Expiry |
| --- | --- | --- | --- | --- | --- |
| M-13 | real render/token/stop | NOT_RUN | template source and tokenizer bytes absent at this revision | request-contract writer | 2027-01-31 |
| M-01 | real render/token/stop | NOT_RUN | template, specials and tokenizer unmeasured | request-contract writer | 2027-01-31 |
| M-06 | real render/token/stop | NOT_RUN | template, specials and tokenizer unmeasured | request-contract writer | 2027-01-31 |

## Gates

See [`01-gates.txt`](01-gates.txt) and [`02-suite.txt`](02-suite.txt). The
repository-wide plan validator reports 59 pre-existing findings on `main`,
unchanged by this work and none in `product-loopback`.

## Review

Independent review of the submitted commit is recorded by the reviewer in
`../../reviews/`; the writer does not accept its own work.
