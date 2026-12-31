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

    def run_install(self, *args, service=False, env_text=None):
        env = dict(os.environ, RUSTILIO_HOME=str(self.home), RUSTILIO_BIN=str(self.bin))
        if service:
            fakebin = self.home / "bin"
            fakebin.mkdir(exist_ok=True)
            log = self.home / "systemctl.log"
            curl_log = self.home / "curl.log"
            (fakebin / "systemctl").write_text(
                f"#!/bin/sh\necho \"$*\" >> '{log}'\nexit 0\n"
            )
            (fakebin / "curl").write_text(
                f"#!/bin/sh\necho \"$*\" >> '{curl_log}'\nexit 0\n"
            )
            (fakebin / "systemctl").chmod(0o755)
            (fakebin / "curl").chmod(0o755)
            env["PATH"] = f"{fakebin}:{env['PATH']}"
            env["SYSTEMCTL_LOG"] = str(log)
            env["CURL_LOG"] = str(curl_log)
            env.pop("RUSTILIO_SKIP_SYSTEMCTL", None)
            if env_text is not None:
                config = self.home / ".config/rustilio"
                config.mkdir(parents=True, exist_ok=True)
                (config / "engine.env").write_text(env_text)
                (config / "chat.json").write_text('{"context": 2048}\n')
        else:
            env["RUSTILIO_SKIP_SYSTEMCTL"] = "1"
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
        self.assertEqual(chat, {
            "context": 2048,
            "max_new": 512,
            "kv_type": "Q4_0",
            "decode_kernel": "auto",
            "prefill_kernel": "auto",
            "q6k_chunks": 0,
            "ssd_path": "",
            "ssd_bytes": 0,
        })
        unit = (self.home / ".config/systemd/user/rustilio-engine.service").read_text()
        self.assertIn("RUSTILIO_CHAT_SETTINGS=%h/.config/rustilio/chat.json", unit)
        self.assertIn('serve-qwen35 "${RUSTILIO_MODEL}" "${RUSTILIO_TOKENIZER}"', unit)
        self.assertIn("RUSTILIO_PORT must be a number", unit)
        self.assertIn("KillMode=control-group", unit)
        self.assertNotIn("__BIN_LINK__", unit)
        self.assertIn(str(self.home / ".local/bin/rustilio-engine"), unit)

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
        # Re-installing the same version is also fine.
        self.assertEqual(self.run_install("--version", "test2").returncode, 0)

    def test_a_missing_binary_is_refused(self):
        self.bin.unlink()
        result = self.run_install("--version", "test1")
        self.assertEqual(result.returncode, 1)
        self.assertIn("build", result.stderr)

    def test_the_service_is_optional_for_a_file_only_install(self):
        result = self.run_install("--version", "test1", "--no-service")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("service not started", result.stdout)

    def test_a_quoted_port_and_paths_with_spaces_are_accepted(self):
        model = self.home / "model file.gguf"
        tokenizer = self.home / "tokenizer file.json"
        model.write_text("model")
        tokenizer.write_text("tokenizer")
        env_text = (
            f'RUSTILIO_MODEL="{model}"\n'
            f'RUSTILIO_TOKENIZER="{tokenizer}"\n'
            'RUSTILIO_PORT="9001"\n'
            'RUSTILIO_DEVICE=0\n'
            'RUSTILIO_CLI_CONTEXT=2048\n'
        )
        result = self.run_install("--version", "test1", service=True, env_text=env_text)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("127.0.0.1:9001", result.stdout)
        curl_log = (self.home / "curl.log").read_text()
        self.assertIn("http://127.0.0.1:9001/v1/models", curl_log)

    def test_a_missing_port_is_refused_before_the_service_starts(self):
        model = self.home / "model.gguf"
        tokenizer = self.home / "tokenizer.json"
        model.write_text("model")
        tokenizer.write_text("tokenizer")
        env_text = (
            f'RUSTILIO_MODEL="{model}"\n'
            f'RUSTILIO_TOKENIZER="{tokenizer}"\n'
            'RUSTILIO_DEVICE=0\n'
            'RUSTILIO_CLI_CONTEXT=2048\n'
        )
        result = self.run_install("--version", "test1", service=True, env_text=env_text)
        self.assertEqual(result.returncode, 1)
        self.assertIn("RUSTILIO_PORT", result.stderr)
        systemctl_log = (self.home / "systemctl.log").read_text()
        self.assertNotIn("start", systemctl_log)

    def test_a_first_install_writes_config_without_starting(self):
        result = self.run_install("--version", "test1", service=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("enabled but not started", result.stdout)
        systemctl_log = (self.home / "systemctl.log").read_text()
        self.assertNotIn("start", systemctl_log)


if __name__ == "__main__":
    unittest.main()