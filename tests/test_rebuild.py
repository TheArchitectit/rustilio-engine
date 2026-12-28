# spec: drv-lane-08
"""Offline tests for the paired live-source rebuild wrapper.

Live manifest/source/toolchain/engine probes are injected. Wrapped commands,
environment capture, target directories and failure paths execute for real;
these tests never install tools or touch devices.
"""
import contextlib
import hashlib
import importlib.util
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

VERSION = "1.101.0"
SHORT = "f1f0e8c1d"
COMMIT = SHORT + "0" * 31
CARGO_SHORT = "6b5fa4792"
CARGO_COMMIT = CARGO_SHORT + "0" * 31
MANIFEST = (VERSION, SHORT, CARGO_SHORT)
RUN_SHA = "a" * 40
TOOLCHAIN = "stable-x86_64-unknown-linux-gnu"
ENGINE = {"branch": "main", "head": "c" * 40}
CAPTURE = (
    "import json, os, sys\n"
    "keys = ('RUST_VERSION', 'RUST_COMMIT', 'CARGO_COMMIT', 'CARGO_TARGET_DIR',\n"
    "        'RUSTUP_TOOLCHAIN', 'NVDRIVER_SOURCE')\n"
    "data = {k: os.environ.get(k) for k in keys}\n"
    "data['target_exists'] = os.path.isdir(data['CARGO_TARGET_DIR'] or '')\n"
    "open(sys.argv[1], 'w').write(json.dumps(data))\n"
)


def good_probe(**overrides):
    probe = {
        "version": VERSION,
        "commit": COMMIT,
        "cargo_version": VERSION,
        "cargo_commit": CARGO_COMMIT,
        "rustfmt_hash": SHORT,
        "clippy_hash": SHORT,
        "toolchain": TOOLCHAIN,
    }
    probe.update(overrides)
    return probe


class RebuildWrapper(unittest.TestCase):
    """drv-lane-08: scripts/rebuild.py resolves both live identities before the
    wrapped run and verifies them after. The live queries and toolchain probes
    are injected; the wrapped command, the target dir and the environment are
    real processes and real directories."""
    # spec: drv-lane-08
    @classmethod
    def setUpClass(cls):
        spec = importlib.util.spec_from_file_location(
            "rebuild", ROOT / "scripts" / "rebuild.py")
        cls.rb = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.rb)

    def call(self, argv, checks=(), manifests=(), local=None, ci=None, env=None,
             engine=None):
        rb = self.rb
        saved = (rb.stable_identity, rb.check_nvdriver, rb.probe_local, rb.probe_ci,
                 rb.engine_identity)
        saved_env = {key: os.environ.get(key) for key in (env or {})}
        for key, value in (env or {}).items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
        manifest_queue = list(manifests)
        check_queue = list(checks)
        engine_queue = list(engine or ())
        log = []
        engine_log = []
        calls = {"local": [], "ci": []}

        def manifest_fn():
            item = manifest_queue.pop(0)
            if isinstance(item, Exception):
                raise item
            return item

        def check_fn(source, expect=None):
            log.append((source, expect))
            item = check_queue.pop(0)
            if isinstance(item, Exception):
                raise item
            return item

        def engine_fn(environ=None):
            engine_log.append(environ)
            if engine_queue:
                item = engine_queue.pop(0)
                if isinstance(item, Exception):
                    raise item
                return dict(item)
            return dict(ENGINE)

        def probe_fn(bucket, result):
            def probe(manifest, environ=None):
                calls[bucket].append(manifest)
                if isinstance(result, Exception):
                    raise result
                return dict(good_probe() if result is None else result)
            return probe

        rb.stable_identity = manifest_fn
        rb.check_nvdriver = check_fn
        rb.probe_local = probe_fn("local", local)
        rb.probe_ci = probe_fn("ci", ci)
        rb.engine_identity = engine_fn
        out, err = io.StringIO(), io.StringIO()
        try:
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                code = rb.main(argv)
        finally:
            (rb.stable_identity, rb.check_nvdriver, rb.probe_local, rb.probe_ci,
             rb.engine_identity) = saved
            for key, value in saved_env.items():
                if value is None:
                    os.environ.pop(key, None)
                else:
                    os.environ[key] = value
        return code, out.getvalue(), err.getvalue(), log, calls
    # spec: drv-lane-08
    def test_rebuild_exports_live_identities_and_verifies_after(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp) / "nvdriver"
            source.mkdir()
            captured = Path(tmp) / "env.json"
            start = f"PASS nvdriver main {RUN_SHA} up to date"
            end = f"PASS nvdriver main {RUN_SHA} matches expected {RUN_SHA}"
            code, out, err, log, calls = self.call(
                ["--source", str(source), "--", sys.executable, "-c", CAPTURE,
                 str(captured)],
                checks=[(RUN_SHA, start), (RUN_SHA, end)],
                manifests=[MANIFEST, MANIFEST],
            )
            self.assertEqual(0, code, err)
            data = json.loads(captured.read_text(encoding="utf-8"))
            self.assertEqual((VERSION, COMMIT, CARGO_COMMIT, TOOLCHAIN, str(source.resolve())),
                             (data["RUST_VERSION"], data["RUST_COMMIT"],
                              data["CARGO_COMMIT"], data["RUSTUP_TOOLCHAIN"],
                              data["NVDRIVER_SOURCE"]))
            self.assertTrue(data["target_exists"], "the unique target dir must exist")
            self.assertNotEqual(os.environ.get("CARGO_TARGET_DIR"), data["CARGO_TARGET_DIR"])
            self.assertEqual([(str(source.resolve()), None),
                              (str(source.resolve()), RUN_SHA)], log)
            self.assertEqual(1, len(calls["local"]))
            self.assertEqual(1, len(calls["ci"]), "the after-check never installs")
            self.assertIn(start, out)
            self.assertIn(f"PASS rust stable {VERSION} {COMMIT}", out)
            self.assertIn(f"PASS rebuild verified nvdriver {RUN_SHA} "
                          f"rust {VERSION} {COMMIT}", out)
            self.assertFalse(Path(data["CARGO_TARGET_DIR"]).exists())
    # spec: drv-lane-08
    def test_ci_environment_alone_does_not_select_ci_mode(self):
        # A GitHub runner exports CI=true. Without --ci the wrapper must still
        # probe the local toolchain, or the same command means two things.
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp) / "nvdriver"
            source.mkdir()
            start = f"PASS nvdriver main {RUN_SHA} up to date"
            end = f"PASS nvdriver main {RUN_SHA} matches expected {RUN_SHA}"
            code, out, err, log, calls = self.call(
                ["--source", str(source), "--", sys.executable, "-c", "pass"],
                checks=[(RUN_SHA, start), (RUN_SHA, end)],
                manifests=[MANIFEST, MANIFEST],
                env={"CI": "true"})
            self.assertEqual(0, code, err)
            self.assertEqual(1, len(calls["local"]), "local probe must run under CI=true")
            self.assertEqual(1, len(calls["ci"]), "only the after-check uses the installed probe")
    # spec: drv-lane-08
    def test_rebuild_requires_an_explicit_nvdriver_source(self):
        marker = Path(tempfile.mkdtemp()) / "ran"
        self.addCleanup(shutil.rmtree, marker.parent, True)
        command = [sys.executable, "-c",
                   "import sys; open(sys.argv[1], 'w').write('ran')", str(marker)]
        code, out, err, log, calls = self.call(
            ["--", *command], env={"NVDRIVER_SOURCE": None})
        self.assertEqual(self.rb.NOT_RUN, code, err)
        self.assertFalse(marker.exists(), "the wrapped command must not run")
        self.assertEqual([], log)
        self.assertIn("NVDRIVER_SOURCE", err)
    # spec: drv-lane-08
    def test_rebuild_refuses_when_the_nvdriver_refresh_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "ran"
            code, out, err, log, calls = self.call(
                ["--source", str(Path(tmp) / "nvdriver"), "--", sys.executable,
                 "-c", "import sys; open(sys.argv[1], 'w').write('ran')", str(marker)],
                checks=[self.rb.Stop(self.rb.FAIL, "HEAD diverged")],
                manifests=[MANIFEST],
            )
            self.assertEqual(self.rb.FAIL, code, err)
            self.assertFalse(marker.exists())
            self.assertEqual(1, len(log))
            self.assertEqual([], calls["local"])
    # spec: drv-lane-08
    def test_rebuild_refuses_when_the_live_manifest_is_unavailable(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "ran"
            code, out, err, log, calls = self.call(
                ["--source", str(Path(tmp) / "nvdriver"), "--", sys.executable,
                 "-c", "import sys; open(sys.argv[1], 'w').write('ran')", str(marker)],
                checks=[(RUN_SHA, f"PASS nvdriver main {RUN_SHA} up to date")],
                manifests=[self.rb.Stop(self.rb.NOT_RUN, "live fetch failed")],
            )
            self.assertEqual(self.rb.NOT_RUN, code, err)
            self.assertFalse(marker.exists(), "no stale or offline fallback may run it")
    # spec: drv-lane-08
    def test_rebuild_refuses_a_toolchain_that_does_not_match_the_live_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "ran"
            code, out, err, log, calls = self.call(
                ["--source", str(Path(tmp) / "nvdriver"), "--", sys.executable,
                 "-c", "import sys; open(sys.argv[1], 'w').write('ran')", str(marker)],
                checks=[(RUN_SHA, f"PASS nvdriver main {RUN_SHA} up to date")],
                manifests=[MANIFEST],
                local=good_probe(version="1.100.1"),
            )
            self.assertEqual(self.rb.FAIL, code, err)
            self.assertFalse(marker.exists())
            self.assertIn("live stable version", err)
    # spec: drv-lane-08
    def test_rebuild_fails_when_an_identity_drifts_during_the_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "ran"
            code, out, err, log, calls = self.call(
                ["--source", str(Path(tmp) / "nvdriver"), "--", sys.executable,
                 "-c", "import sys; open(sys.argv[1], 'w').write('ran')", str(marker)],
                checks=[(RUN_SHA, f"PASS nvdriver main {RUN_SHA} up to date"),
                        self.rb.Stop(self.rb.FAIL, "live upstream tip advanced")],
                manifests=[MANIFEST, MANIFEST],
            )
            self.assertEqual(self.rb.FAIL, code, err)
            self.assertTrue(marker.exists())
            self.assertEqual([(log[0][0], None), (log[0][0], RUN_SHA)], log)
            self.assertNotIn("PASS rebuild verified", out)
    # spec: drv-lane-08
    def test_rebuild_fails_when_the_live_stable_release_moves_mid_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            code, out, err, log, calls = self.call(
                ["--source", str(Path(tmp) / "nvdriver"), "--", sys.executable, "-c", "pass"],
                checks=[(RUN_SHA, f"PASS nvdriver main {RUN_SHA} up to date"),
                        (RUN_SHA, f"PASS nvdriver main {RUN_SHA} matches expected {RUN_SHA}")],
                manifests=[MANIFEST, ("1.102.0", SHORT, CARGO_SHORT)],
            )
            self.assertEqual(self.rb.FAIL, code, err)
            self.assertIn("moved during the run", err)
            self.assertEqual(0, len(calls["ci"]), "a moved manifest stops before re-probing")
    # spec: drv-lane-08
    def test_ci_mode_uses_the_preinstalled_toolchain_and_installs_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp) / "nvdriver"
            source.mkdir()
            code, out, err, log, calls = self.call(
                ["--ci", "--source", str(source), "--", sys.executable, "-c", "pass"],
                checks=[(RUN_SHA, f"PASS nvdriver main {RUN_SHA} up to date"),
                        (RUN_SHA, f"PASS nvdriver main {RUN_SHA} matches expected {RUN_SHA}")],
                manifests=[MANIFEST, MANIFEST],
            )
            self.assertEqual(0, code, err)
            self.assertEqual([], calls["local"], "CI must never call rustup update")
            self.assertEqual([MANIFEST, MANIFEST], calls["ci"])
    # spec: drv-lane-08
    def test_rebuild_refuses_a_substituted_compiler_before_any_run(self):
        for name in ("RUSTC", "RUSTDOC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER",
                     "CARGO", "RUSTFMT", "CLIPPY_DRIVER"):
            with self.subTest(variable=name):
                marker = Path(tempfile.mkdtemp()) / "ran"
                self.addCleanup(shutil.rmtree, marker.parent, True)
                code, out, err, log, calls = self.call(
                    ["--", sys.executable, "-c",
                     "import sys; open(sys.argv[1], 'w').write('ran')", str(marker)],
                    env={name: "/usr/bin/false", "NVDRIVER_SOURCE": None})
                self.assertEqual(self.rb.FAIL, code, err)
                self.assertFalse(marker.exists(), "the substituted run must not start")
                self.assertEqual([], log, "no identity query may run before the refusal")
                self.assertIn(name, err)
    # spec: drv-lane-08
    def test_rebuild_refuses_a_dirty_engine_checkout_before_the_child(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "ran"
            code, out, err, log, calls = self.call(
                ["--source", str(Path(tmp) / "nvdriver"), "--", sys.executable,
                 "-c", "import sys; open(sys.argv[1], 'w').write('ran')", str(marker)],
                checks=[(RUN_SHA, f"PASS nvdriver main {RUN_SHA} up to date")],
                manifests=[MANIFEST],
                engine=[self.rb.Stop(self.rb.FAIL, "the engine checkout is dirty")],
            )
            self.assertEqual(self.rb.FAIL, code, err)
            self.assertFalse(marker.exists(), "a dirty engine must not run the child")
            self.assertIn("dirty", err)
    # spec: drv-lane-08
    def test_rebuild_fails_when_the_engine_moves_during_the_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "ran"
            code, out, err, log, calls = self.call(
                ["--source", str(Path(tmp) / "nvdriver"), "--", sys.executable,
                 "-c", "import sys; open(sys.argv[1], 'w').write('ran')", str(marker)],
                checks=[(RUN_SHA, f"PASS nvdriver main {RUN_SHA} up to date"),
                        (RUN_SHA, f"PASS nvdriver main {RUN_SHA} matches expected {RUN_SHA}")],
                manifests=[MANIFEST, MANIFEST],
                engine=[ENGINE, self.rb.Stop(self.rb.FAIL, "the engine HEAD moved")],
            )
            self.assertEqual(self.rb.FAIL, code, err)
            self.assertTrue(marker.exists(), "the child ran before the moved HEAD was seen")
            self.assertNotIn("PASS rebuild verified", out)
    # spec: drv-lane-08
    def test_rebuild_verifies_after_a_failing_child_and_carries_its_status(self):
        with tempfile.TemporaryDirectory() as tmp:
            code, out, err, log, calls = self.call(
                ["--source", str(Path(tmp) / "nvdriver"), "--", sys.executable,
                 "-c", "import sys; sys.exit(7)"],
                checks=[(RUN_SHA, f"PASS nvdriver main {RUN_SHA} up to date"),
                        (RUN_SHA, f"PASS nvdriver main {RUN_SHA} matches expected {RUN_SHA}")],
                manifests=[MANIFEST, MANIFEST],
            )
            self.assertEqual(7, code, err)
            self.assertEqual(2, len(log), "post-run checks run even when the child fails")
            self.assertIn(f"PASS rebuild verified nvdriver {RUN_SHA} "
                          f"rust {VERSION} {COMMIT}", out)
    # spec: drv-lane-08
    def test_rebuild_does_not_carry_a_failing_child_status_past_bad_identity(self):
        with tempfile.TemporaryDirectory() as tmp:
            code, out, err, log, calls = self.call(
                ["--source", str(Path(tmp) / "nvdriver"), "--", sys.executable,
                 "-c", "import sys; sys.exit(7)"],
                checks=[(RUN_SHA, f"PASS nvdriver main {RUN_SHA} up to date"),
                        self.rb.Stop(self.rb.FAIL, "live upstream tip advanced")],
                manifests=[MANIFEST, MANIFEST],
            )
            self.assertEqual(self.rb.FAIL, code, "a failed identity check outranks the status")
            self.assertNotIn("PASS rebuild verified", out)
    # spec: drv-lane-08
    def test_ci_probe_requires_an_explicit_matching_toolchain(self):
        rb = self.rb
        saved = rb._probe
        try:
            rb._probe = lambda env: good_probe()
            with self.assertRaises(rb.Stop) as caught:
                rb.probe_ci(MANIFEST, environ={})
            self.assertEqual(rb.FAIL, caught.exception.code)
            with self.assertRaises(rb.Stop) as caught:
                rb.probe_ci(MANIFEST, environ={"RUSTUP_TOOLCHAIN": "1.99.0-x86_64"})
            self.assertEqual(rb.FAIL, caught.exception.code)
            self.assertEqual(good_probe(),
                             rb.probe_ci(MANIFEST, environ={"RUSTUP_TOOLCHAIN": TOOLCHAIN}))
        finally:
            rb._probe = saved
    # spec: drv-lane-08
    def test_validate_identity_rejects_each_toolchain_mismatch(self):
        manifest = MANIFEST
        self.assertEqual(COMMIT, self.rb.validate_identity(manifest, good_probe()))
        for override in ({"commit": "b" * 40}, {"cargo_version": "1.100.1"},
                         {"cargo_commit": "b" * 40}, {"cargo_commit": COMMIT},
                         {"cargo_commit": CARGO_SHORT}, {"toolchain": None},
                         {"rustfmt_hash": "b" * 9}, {"clippy_hash": "b" * 9}):
            with self.subTest(override=override):
                with self.assertRaises(self.rb.Stop) as caught:
                    self.rb.validate_identity(manifest, good_probe(**override))
                self.assertEqual(self.rb.FAIL, caught.exception.code)
    # spec: drv-lane-08
    def test_validate_identity_accepts_cargo_build_identity_distinct_from_rustc(self):
        # Cargo ships its own build identity; it must not be forced to rustc's
        # short commit, and its package semver is never compared to rustc's.
        self.assertNotEqual(CARGO_COMMIT, COMMIT)
        self.assertEqual(COMMIT, self.rb.validate_identity(MANIFEST, good_probe()))
        with self.assertRaises(self.rb.Stop):
            self.rb.validate_identity(MANIFEST, good_probe(cargo_commit=COMMIT))
    # spec: drv-lane-08
    def test_stable_identity_verifies_the_official_manifest_checksum(self):
        manifest = (
            b'[pkg.rustc]\nversion = "1.101.0 (f1f0e8c1d 2026-12-01)"\n'
            b'[pkg.cargo]\nversion = "0.102.0 (6b5fa4792 2026-12-02)"\n'
            b'git_commit_hash = "' + COMMIT.encode() + b'"\n'
        )
        sidecar = hashlib.sha256(manifest).hexdigest().encode("ascii") + b"  x\n"
        def fetch(url):
            return manifest if url.endswith(".toml") else sidecar

        self.assertEqual(("1.101.0", "f1f0e8c1d", "6b5fa4792"),
                         self.rb.stable_identity(fetch_bytes=fetch))
        bad = lambda url: manifest if url.endswith(".toml") else b"0" * 64 + b"  x\n"
        with self.assertRaises(self.rb.Stop) as caught:
            self.rb.stable_identity(fetch_bytes=bad)
        self.assertEqual(self.rb.FAIL, caught.exception.code)
    # spec: drv-lane-08
    def test_stable_identity_requires_a_cargo_package_version(self):
        manifest = b'[pkg.rustc]\nversion = "1.101.0 (f1f0e8c1d 2026-12-01)"\n'
        sidecar = hashlib.sha256(manifest).hexdigest().encode("ascii") + b"  x\n"
        def fetch(url):
            return manifest if url.endswith(".toml") else sidecar
        with self.assertRaises(self.rb.Stop) as caught:
            self.rb.stable_identity(fetch_bytes=fetch)
        self.assertEqual(self.rb.FAIL, caught.exception.code)

if __name__ == "__main__":
    unittest.main()
