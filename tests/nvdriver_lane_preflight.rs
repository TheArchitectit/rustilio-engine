// spec: drv-lane-01, drv-lane-02
//! Gate for the nvdriver lane preflight script.
//!
//! Two things are enforced here. First, the script fails closed: a host that is
//! not pre-provisioned with a live `nvidia_rs` and the pinned clean-room banner
//! exits non-zero, and the first failing check decides the exit code. Second,
//! the script installs, loads, unloads and writes nothing — it is a read-only
//! report, so no test can ever make it repair a host.
//!
//! The script is exercised against fixture trees (`--root`, `--node-mode
//! present`, `--dmesg-file`), which is why these tests need no GPU, no driver
//! and no privileges. The fixture relaxations are documented in the script and
//! must never be used for a lane decision.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

const BANNER: &str = concat!(
    "NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  580.178.04  ",
    "Release Build  (nvdriver clean-room Rust)\n",
    "GCC version:  gcc (GCC) 15.2.1 20250912\n"
);

const CLEAN_LOG: &str = concat!(
    "[    0.000000] Linux version 6.17.1 (runner@host)\n",
    "[    1.204000] nvidia_rs: module loaded, profile 580\n"
);

fn lane_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("ops/ci/nvdriver-lane")
}

fn script() -> PathBuf {
    lane_dir().join("preflight.sh")
}

/// A host tree the preflight reads instead of `/`.
struct Fixture {
    dir: TempDir,
}

impl Fixture {
    fn healthy() -> Self {
        let fixture = Fixture {
            dir: tempfile::Builder::new()
                .prefix("nvdriver-preflight-")
                .tempdir()
                .expect("temp dir for the preflight fixture"),
        };
        fixture.write(
            "proc/modules",
            "nvidia_rs 16384 0 - Live 0x0000000000000000\n",
        );
        fixture.write("sys/module/nvidia/initstate", "live\n");
        fixture.write("sys/module/nvidia_uvm/initstate", "live\n");
        fixture.write("proc/driver/nvidia/version", BANNER);
        for node in ["nvidiactl", "nvidia0", "nvidia-uvm"] {
            let rel = format!("dev/{node}");
            fixture.write(&rel, "");
        }
        fixture.write("var/log/dmesg", CLEAN_LOG);
        fixture
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, rel: &str, body: &str) {
        let path = self.path().join(rel);
        fs::create_dir_all(path.parent().expect("fixture path has a parent"))
            .expect("create fixture directories");
        fs::write(path, body).expect("write fixture file");
    }

    fn remove(&self, rel: &str) {
        fs::remove_file(self.path().join(rel)).expect("remove fixture file");
    }

    /// Arguments that point the script at this fixture.
    fn args(&self) -> Vec<String> {
        vec![
            "--root".to_string(),
            self.path().display().to_string(),
            "--node-mode".to_string(),
            "present".to_string(),
            "--dmesg-file".to_string(),
            self.path().join("var/log/dmesg").display().to_string(),
        ]
    }
}

fn run(args: &[String]) -> Output {
    Command::new("bash")
        .arg(script())
        .args(args)
        .output()
        .expect("preflight.sh must be runnable with bash")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Assert the exit code and that the reported reason names `needle`.
fn assert_blocked(fixture: &Fixture, expected: i32, needle: &str) {
    let output = run(&fixture.args());
    assert_eq!(
        output.status.code(),
        Some(expected),
        "expected exit {expected}\nstdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    let combined = format!("{}{}", stdout(&output), stderr(&output));
    assert!(
        combined.contains(needle),
        "report does not mention {needle:?}:\n{combined}"
    );
    assert!(
        combined.contains("BLOCKED"),
        "a failing preflight must say BLOCKED:\n{combined}"
    );
    assert!(
        combined.contains(&format!("exit {expected}")),
        "a failing preflight must name its exit code:\n{combined}"
    );
}

#[test]
fn script_is_executable() {
    let meta = fs::metadata(script()).expect("preflight.sh is missing");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert!(
            meta.permissions().mode() & 0o111 != 0,
            "preflight.sh is not executable"
        );
    }
    let _ = meta;
}

#[test]
fn a_live_pre_provisioned_host_passes() {
    let fixture = Fixture::healthy();
    let output = run(&fixture.args());
    assert_eq!(
        output.status.code(),
        Some(0),
        "a healthy fixture must pass\nstdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    let text = stdout(&output);
    for check in ["C1", "C2", "C3", "C4", "C5", "C6"] {
        assert!(
            text.contains(check),
            "check {check} did not report:\n{text}"
        );
    }
    assert!(
        text.contains("preflight: PASS"),
        "missing pass line:\n{text}"
    );
    assert!(
        !text.contains("FAIL"),
        "healthy fixture reported a failure:\n{text}"
    );
}

#[test]
fn a_dry_run_reads_nothing_and_passes() {
    // A root that would fail every check: the dry run must not evaluate it.
    let fixture = Fixture::healthy();
    fixture.write("proc/modules", "nvidia_drm 1 0 - Live 0x0\n");
    fixture.remove("proc/driver/nvidia/version");

    let mut args = fixture.args();
    args.insert(0, "--dry-run".to_string());
    let output = run(&args);
    assert_eq!(
        output.status.code(),
        Some(0),
        "the dry run must always exit 0\nstdout:\n{}\nstderr:\n{}",
        stdout(&output),
        stderr(&output)
    );
    let text = stdout(&output);
    assert!(text.contains("DRY RUN OK"), "missing dry-run line:\n{text}");
    assert!(
        !text.contains("FAIL"),
        "a dry run evaluated a check:\n{text}"
    );
    for check in ["C1", "C2", "C3", "C4", "C5", "C6"] {
        assert!(text.contains(check), "the plan omits {check}:\n{text}");
    }
}

#[test]
fn the_dry_run_plan_matches_the_checks_that_run() {
    let dry = run(&["--dry-run".to_string()]);
    let dry_text = stdout(&dry);
    let executed = stdout(&run(&Fixture::healthy().args()));
    for check in ["C1", "C2", "C3", "C4", "C5", "C6"] {
        assert!(
            dry_text.contains(check) && executed.contains(check),
            "check {check} is planned or executed but not both"
        );
    }
}

#[test]
fn a_missing_nvdriver_module_fails_closed() {
    let fixture = Fixture::healthy();
    fixture.write("proc/modules", "");
    assert_blocked(&fixture, 10, "nvidia_rs is not loaded");
}

#[test]
fn a_stock_driver_alongside_it_fails_closed() {
    let fixture = Fixture::healthy();
    fixture.write(
        "proc/modules",
        "nvidia_rs 16384 0 - Live 0x0\nnvidia_drm 1 0 - Live 0x0\n",
    );
    assert_blocked(
        &fixture,
        11,
        "stock driver module(s) also loaded: nvidia_drm",
    );
}

#[test]
fn a_module_that_is_not_live_fails_closed() {
    let fixture = Fixture::healthy();
    fixture.write("sys/module/nvidia/initstate", "loading\n");
    assert_blocked(&fixture, 12, "nvidia=loading");
}

#[test]
fn a_missing_version_banner_fails_closed() {
    let fixture = Fixture::healthy();
    fixture.remove("proc/driver/nvidia/version");
    assert_blocked(&fixture, 13, "missing");
}

#[test]
fn a_stock_banner_without_the_clean_room_marker_fails_closed() {
    let fixture = Fixture::healthy();
    fixture.write(
        "proc/driver/nvidia/version",
        "NVRM version: NVIDIA UNIX x86_64 Kernel Module  580.196.11  Sat Nov 14 2026\n",
    );
    assert_blocked(&fixture, 13, "no nvdriver marker");
}

#[test]
fn an_off_pin_banner_fails_closed() {
    let fixture = Fixture::healthy();
    fixture.write(
        "proc/driver/nvidia/version",
        "NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  620.73.04  Release Build  (nvdriver clean-room Rust)\n",
    );
    assert_blocked(&fixture, 13, "off-pin, expected 580.");
}

#[test]
fn a_missing_device_node_fails_closed() {
    let fixture = Fixture::healthy();
    fixture.remove("dev/nvidia-uvm");
    assert_blocked(&fixture, 14, "/dev/nvidia-uvm");
}

#[test]
fn a_kernel_log_stop_condition_fails_closed() {
    let fixture = Fixture::healthy();
    fixture.write(
        "var/log/dmesg",
        "[    0.000000] Linux version 6.17.1\n[   42.000000] NVRM: Xid (PCI:0000:01:00): 79\n",
    );
    assert_blocked(&fixture, 15, "Xid");
}

#[test]
fn an_empty_kernel_log_is_not_a_pass() {
    let fixture = Fixture::healthy();
    fixture.write("var/log/dmesg", "");
    assert_blocked(&fixture, 15, "kernel log is empty");
}

#[test]
fn the_first_failing_check_decides_the_exit_code() {
    let fixture = Fixture::healthy();
    fixture.write(
        "proc/modules",
        "nvidia_drm 1 0 - Live 0x0\nnvidia_modeset 1 0 - Live 0x0\n",
    );
    fixture.remove("dev/nvidia0");
    // C1 (exit 10) fails before C2 (11) and C5 (14), so 10 is reported.
    assert_blocked(&fixture, 10, "nvidia_rs is not loaded");
}

/// Read the script with full-line comments dropped: prose may name the very
/// verbs the code must avoid ("installs nothing") without making it an action.
fn code_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// Mutating steps the preflight must never contain, plus the allowed
/// redirections (`>&2` and `/dev/null`) scrubbed so only file writes remain.
const PROHIBITED: &[&str] = &[
    "modprobe",
    "insmod",
    "rmmod",
    "depmod",
    "dkms",
    "nvidia-installer",
    "apt-get",
    "apt ",
    "dnf ",
    "yum ",
    "pacman ",
    "systemctl",
    "reboot",
    "poweroff",
    "mknod",
    "mount ",
    "tee ",
    "nvidia-smi",
    "cargo build",
    "cargo run",
    "podman",
    "docker",
    "chmod",
    "chown",
    "rm -",
    "mv -",
    "cp ",
    "install -",
];

/// The first mutating step in one line of code, if any.
fn mutation(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    if let Some(needle) = PROHIBITED.iter().find(|needle| lower.contains(**needle)) {
        return Some(format!("mutating step {needle:?}"));
    }
    // The only redirections allowed are stderr (`>&2`) and `/dev/null`.
    let scrubbed = line
        .replace("2>/dev/null", "")
        .replace(">/dev/null", "")
        .replace(">&2", "");
    if scrubbed.contains('>') {
        return Some("a write redirection".to_string());
    }
    None
}

#[test]
fn the_detector_catches_a_synthetic_violation() {
    assert!(mutation("sudo modprobe nvidia").is_some());
    assert!(mutation("rmmod nvidia").is_some());
    assert!(mutation("printf 'x' > /tmp/report").is_some());
    assert!(mutation("dkms install nvidia/580").is_some());
    assert!(mutation("systemctl restart nvidia-persistenced").is_some());
    assert!(mutation("test -c /dev/nvidiactl").is_none());
    assert!(mutation("printf 'why\\n' \"$1\" >&2").is_none());
    assert!(mutation("log_text=$(dmesg 2>/dev/null)").is_none());
}

#[test]
fn the_preflight_installs_loads_and_writes_nothing() {
    let text = fs::read_to_string(script()).expect("preflight.sh is missing");
    let lines = code_lines(&text);
    assert!(lines.len() > 50, "the script body looks truncated");
    assert!(
        lines.iter().any(|l| l.contains("grep -q")),
        "the scan did not read the script body"
    );

    for line in &lines {
        if let Some(found) = mutation(line) {
            panic!("preflight.sh contains {found}: {line}");
        }
    }
    assert!(
        !text.contains("--report"),
        "the preflight must print to stdout and write no report file"
    );
}

#[test]
fn every_check_names_one_exit_code_and_the_header_documents_it() {
    let text = fs::read_to_string(script()).expect("preflight.sh is missing");
    for (check, code) in [
        ("C1", "10"),
        ("C2", "11"),
        ("C3", "12"),
        ("C4", "13"),
        ("C5", "14"),
        ("C6", "15"),
    ] {
        assert!(
            text.contains(&format!("fail {check} {code}")),
            "{check} does not fail with exit {code}"
        );
        assert!(
            text.contains(&format!("  {code}   ")),
            "the header does not document exit {code}"
        );
    }
}

#[test]
fn the_image_template_fails_closed_without_the_stock_userspace() {
    let text = fs::read_to_string(lane_dir().join("Containerfile"))
        .expect("the lane image template is missing");
    for assertion in [
        "test -e /usr/lib/x86_64-linux-gnu/libcuda.so.1",
        "test -e /usr/lib/x86_64-linux-gnu/libnvidia-ml.so.1",
        "test -e /usr/lib/x86_64-linux-gnu/libnvidia-ptxjitcompiler.so.1",
        "test -e /usr/lib/x86_64-linux-gnu/libnvrtc.so.12",
        "test -e /usr/lib/x86_64-linux-gnu/libnvrtc-builtins.so.12.8",
        "test ! -e /usr/lib/x86_64-linux-gnu/libcuda.so",
        "! command -v dkms",
    ] {
        assert!(
            text.contains(assertion),
            "the image template lost its fail-closed assertion: {assertion}"
        );
    }
}
