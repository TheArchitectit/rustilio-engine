"""Overlay prevention-rule compilation for the prevention gate.

guardrails-scan.mjs compiles every overlay rule with `new RegExp` and silently
skips one that throws, so a rule valid only under Python re runs dead. These
helpers compile the overlay with both engines and fail closed on a rules file
that is absent-shaped, unreadable or unparsable; `tests/test_prevention.py`
carries the gate wiring and the tests that pin them.
"""
from __future__ import annotations
import json
import re
import subprocess
from pathlib import Path

PATTERN_RULES_REL = ".guardrails/prevention-rules/pattern-rules.json"

NODE_RULE_COMPILE_SCRIPT = r"""
const fs = require("fs");
const data = JSON.parse(fs.readFileSync(process.argv[1], "utf8"));
const errors = [];
for (const rule of data.rules || []) {
  if (rule.enabled === false) continue;
  const ruleId = rule.rule_id || "PREVENT-?";
  for (const field of ["pattern", "forbidden_context"]) {
    const value = rule[field];
    if (value === null || value === undefined) continue;
    try { new RegExp(value); }
    catch (exc) {
      errors.push(ruleId + ": " + field + " is not a valid Node RegExp (" + exc.message + ")"); // guardrails-allow FAIL-DRV-INLINE-FLAG: this line emits the message the registry row pins
    }
  }
}
process.stdout.write(JSON.stringify(errors));
"""


def node_rule_regex_errors(root) -> list[str]:
    """Compile every enabled overlay rule with Node's RegExp, the engine the
    scanner uses. Fails closed when node is absent or unusable: an unverified
    scanner engine is a gate failure, never a pass.
    """
    rules_path = Path(root) / PATTERN_RULES_REL
    try:
        result = subprocess.run(
            ["node", "-e", NODE_RULE_COMPILE_SCRIPT, str(rules_path)],
            capture_output=True, text=True)
    except OSError as exc:
        return [f"node is unavailable: pattern rules cannot be compiled under "
                f"Node RegExp (fail closed): {exc}"]
    if result.returncode != 0:
        detail = result.stderr.strip() or f"exit {result.returncode}"
        return [f"node rule compile failed: {detail}"]
    try:
        errors = json.loads(result.stdout)
    except json.JSONDecodeError:
        return [f"node rule compile produced unreadable output: {result.stdout[:200]!r}"]
    if not isinstance(errors, list):
        return ["node rule compile produced an unexpected shape"]
    return [str(error) for error in errors]


def rule_regex_errors(root) -> list[str]:
    """Compile every enabled overlay rule under Python re, then Node RegExp.

    A present rules file must carry a non-empty list of rule objects; anything
    else would load zero rules and let the scanner run with no overlay at all,
    which is the silent-inert failure class this check exists to catch.

    Per rule the contract mirrors the scanner's, fail closed: the scanner
    compiles `rule.pattern` unconditionally, so every enabled rule must carry
    a pattern string that compiles as written — a missing or empty one becomes
    Node's match-everything group. `forbidden_context` is optional; an explicit
    JSON null means no context (the scanner's truthy guard skips it), while any
    other present value must be a non-empty string — the scanner coerces a
    non-string into a different regex, treats an empty one as absent, and a
    whitespace-only suppression would void nearly every hit.
    """
    rules_path = Path(root) / PATTERN_RULES_REL
    data = json.loads(rules_path.read_text(encoding="utf-8"))
    if not isinstance(data, dict) or not isinstance(data.get("rules"), list) or not data["rules"]:
        return [f"{PATTERN_RULES_REL} must carry a non-empty 'rules' list; fail closed"]
    errors: list[str] = []
    for rule in data["rules"]:
        if not isinstance(rule, dict):
            errors.append(f"{PATTERN_RULES_REL}: every rule must be an object; fail closed")
            continue
        if rule.get("enabled") is False:
            continue
        rule_id = rule.get("rule_id", "PREVENT-?")
        if rule.get("severity") not in ("critical", "error", "warning"):
            errors.append(f"{rule_id}: severity {rule.get('severity')!r} is not "
                          f"critical/error/warning; the scanner would drop this rule (fail closed)")
        pattern = rule.get("pattern")
        if "pattern" not in rule:
            errors.append(f"{rule_id}: pattern is missing; the scanner compiles it "
                          f"unconditionally and a missing pattern matches every line (fail closed)")
            continue
        if rule["pattern"] is None:
            errors.append(f"{rule_id}: pattern is null; the scanner would coerce it to a "
                          f"different regex (fail closed)")
            continue
        if not isinstance(pattern, str) or pattern == "":
            errors.append(f"{rule_id}: pattern is present but not a non-empty string; the "
                          f"scanner would coerce it (an empty pattern matches every line) (fail closed)")
            continue
        context = rule.get("forbidden_context")
        if context is not None and (not isinstance(context, str) or not context.strip()):
            errors.append(f"{rule_id}: forbidden_context is present but not a usable string; a "
                          f"whitespace-only suppression would void nearly every hit (fail closed)")
            continue
        for field, value in (("pattern", pattern), ("forbidden_context", context)):
            if value is None:
                continue
            try:
                re.compile(value)
            except (re.error, TypeError, OverflowError, RecursionError) as exc:
                errors.append(f"{rule_id}: {field} is not a valid regex ({exc})")
    if errors:
        return errors
    errors.extend(node_rule_regex_errors(root))
    return errors


def pattern_rule_gate_errors(root) -> list[str]:
    """Gate-side wiring for the overlay rule compile check.

    An enabled rule neither engine can compile fails the gate by name (the
    scanner would swallow the error and run the rule inert); no rules file
    means nothing to compile; an unreadable or wrong-shaped file fails closed.
    """
    rules_path = Path(root) / PATTERN_RULES_REL
    if not rules_path.is_file():
        return []
    try:
        return [f"pattern rule: {error}" for error in rule_regex_errors(root)]
    except (OSError, ValueError, OverflowError, RecursionError) as exc:
        return [f"pattern rule: {PATTERN_RULES_REL} could not be read ({exc}); fail closed"]
