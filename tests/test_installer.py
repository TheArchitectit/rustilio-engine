"""spec: product-release-08

The installer lays down a versioned binary, a user-path link, the two config
files and the service unit, and a second run keeps the operator's edits.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
INSTALL = ROOT / "scripts" / "install-engine.sh"


class Installer(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.home = Path(self.tmp.name)
        self.bin = self.home / "fake-engine"
        self.bin.write_text("#!/bin/sh\necho fake\n")
        self.bin.chmod(0o755)

    def tearDown(self):
        self.tmp.cleanup()

    def run_install(self, *args):
        env = dict(os.environ, RUSTILIO_HOME=str(self.home), RUSTILIO_BIN=str(self.bin),
                   RUSTILIO_SKIP_SYSTEMCTL="1")
        return subprocess.run(
            ["bash", str(INSTALL), *args], cwd=ROOT, env=env,
            capture_output=True, text=True,
        )

    def test_install_lays_down_binary_link_config_and_unit(self):
        result = self.run_install("--version", "test1")
        self.assertEqual(result.returncode, 0, result.stderr)
        installed = self.home / ".local/lib/rustilio/test1/rustilio-engine"
        self.assertTrue(installed.is_file())
        link = self.home / ".local/bin/rustilio-engine"
        self.assertTrue(link.is_symlink())
        self.assertEqual(link.resolve(), installed.resolve())
        self.assertTrue((self.home / ".config/rustilio/engine.env").is_file())
        chat = json.loads((self.home / ".config/rustilio/chat.json").read_text())
        self.assertEqual(chat, {"context": 2048, "max_new": 512, "kv_type": "Q4_0"})
        unit = (self.home / ".config/systemd/user/rustilio-engine.service").read_text()
        self.assertIn("RUSTILIO_CHAT_SETTINGS=%h/.config/rustilio/chat.json", unit)
        self.assertIn("serve-qwen35 ${RUSTILIO_MODEL} ${RUSTILIO_TOKENIZER}", unit)
        self.assertIn("KillMode=control-group", unit)

    def test_a_second_run_keeps_the_operators_config(self):
        self.assertEqual(self.run_install("--version", "test1").returncode, 0)
        (self.home / ".config/rustilio/engine.env").write_text("RUSTILIO_PORT=9001\n")
        (self.home / ".config/rustilio/chat.json").write_text('{"context": 4096}\n')
        self.assertEqual(self.run_install("--version", "test2").returncode, 0)
        self.assertEqual((self.home / ".config/rustilio/engine.env").read_text(), "RUSTILIO_PORT=9001\n")
        self.assertEqual((self.home / ".config/rustilio/chat.json").read_text(), '{"context": 4096}\n')
        # The new version is linked and the previous one is kept.
        self.assertEqual(
            (self.home / ".local/bin/rustilio-engine").resolve(),
            (self.home / ".local/lib/rustilio/test2/rustilio-engine").resolve(),
        )
        self.assertTrue((self.home / ".local/lib/rustilio/test1/rustilio-engine").is_file())

    def test_a_missing_binary_is_refused(self):
        self.bin.unlink()
        result = self.run_install("--version", "test1")
        self.assertEqual(result.returncode, 1)
        self.assertIn("build", result.stderr)

    def test_the_service_is_optional_for_a_file_only_install(self):
        result = self.run_install("--version", "test1", "--no-service")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("service not started", result.stdout)


if __name__ == "__main__":
    unittest.main()
