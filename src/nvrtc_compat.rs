//! NVRTC generation selection for mixed CUDA toolkit installs.
//!
//! A host can expose several CUDA toolkits at once. The unversioned
//! `libnvrtc.so` is usually the newest one, and a newer toolkit emits a PTX ISA
//! the installed driver may reject with `CUDA_ERROR_UNSUPPORTED_PTX_VERSION`.
//! `cudarc` hard-codes the unversioned-name-first search, so this module loads
//! versioned NVRTC libraries directly and returns every candidate compilation.
//! The CUDA backend then loads the first PTX the driver accepts.
//!
//! It does not change the generated kernel source or any numerical option.
// spec: nvrtc-sel-01, nvrtc-sel-02, nvrtc-sel-04

use crate::{Error, Result};
use libloading::Library;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr;

const ENV_NVRTC: &str = "RUSTILIO_NVRTC";

/// One compiled PTX module and the toolkit that produced it.
pub struct Compiled {
    pub ptx: String,
    pub version: (i32, i32),
}

type Create = unsafe extern "C" fn(
    *mut *mut c_void,
    *const c_char,
    *const c_char,
    c_int,
    *const *const c_char,
    *const *const c_char,
) -> c_int;
type Compile = unsafe extern "C" fn(*mut c_void, c_int, *const *const c_char) -> c_int;
type GetSize = unsafe extern "C" fn(*mut c_void, *mut usize) -> c_int;
type GetBlob = unsafe extern "C" fn(*mut c_void, *mut c_char) -> c_int;
type Destroy = unsafe extern "C" fn(*mut *mut c_void) -> c_int;
type Version = unsafe extern "C" fn(*mut c_int, *mut c_int) -> c_int;
type GetString = unsafe extern "C" fn(c_int) -> *const c_char;

struct Toolkit {
    lib: Library,
    path: PathBuf,
    version: (i32, i32),
}

impl Toolkit {
    fn open(path: &Path) -> Option<Self> {
        let lib = unsafe { Library::new(path) }.ok()?;
        let version_fn: libloading::Symbol<Version> = unsafe { lib.get(b"nvrtcVersion\0") }.ok()?;
        let mut major = 0;
        let mut minor = 0;
        if unsafe { version_fn(&mut major, &mut minor) } != 0 {
            return None;
        }
        Some(Self {
            lib,
            path: path.to_owned(),
            version: (major, minor),
        })
    }

    fn compile(&self, source: &str, architecture: &str) -> Result<String> {
        let create: libloading::Symbol<Create> =
            unsafe { self.lib.get(b"nvrtcCreateProgram\0") }
                .map_err(|e| nvrtc_error(&self.path, "create symbol", e))?;
        let compile: libloading::Symbol<Compile> =
            unsafe { self.lib.get(b"nvrtcCompileProgram\0") }
                .map_err(|e| nvrtc_error(&self.path, "compile symbol", e))?;
        let ptx_size: libloading::Symbol<GetSize> =
            unsafe { self.lib.get(b"nvrtcGetPTXSize\0") }
                .map_err(|e| nvrtc_error(&self.path, "PTX size symbol", e))?;
        let ptx_blob: libloading::Symbol<GetBlob> = unsafe { self.lib.get(b"nvrtcGetPTX\0") }
            .map_err(|e| nvrtc_error(&self.path, "PTX symbol", e))?;
        let log_size: libloading::Symbol<GetSize> =
            unsafe { self.lib.get(b"nvrtcGetProgramLogSize\0") }
                .map_err(|e| nvrtc_error(&self.path, "log size symbol", e))?;
        let log_blob: libloading::Symbol<GetBlob> =
            unsafe { self.lib.get(b"nvrtcGetProgramLog\0") }
                .map_err(|e| nvrtc_error(&self.path, "log symbol", e))?;
        let destroy: libloading::Symbol<Destroy> =
            unsafe { self.lib.get(b"nvrtcDestroyProgram\0") }
                .map_err(|e| nvrtc_error(&self.path, "destroy symbol", e))?;
        let error_string: libloading::Symbol<GetString> =
            unsafe { self.lib.get(b"nvrtcGetErrorString\0") }
                .map_err(|e| nvrtc_error(&self.path, "error-string symbol", e))?;

        let source = CString::new(source).map_err(|_| invalid("NVRTC source contains NUL"))?;
        let name = CString::new("matvec.cu").map_err(|_| invalid("NVRTC name contains NUL"))?;
        let mut program: *mut c_void = ptr::null_mut();
        // SAFETY: all pointers are valid for the duration of the call; the
        // library is held by `self` and the program is destroyed below.
        let rc = unsafe {
            create(
                &mut program,
                source.as_ptr(),
                name.as_ptr(),
                0,
                ptr::null(),
                ptr::null(),
            )
        };
        if rc != 0 {
            return Err(status(&self.path, &error_string, "create", rc));
        }

        let option = format!("--gpu-architecture={architecture}");
        let fmad = "--fmad=false";
        let options = [
            CString::new(option).map_err(|_| invalid("NVRTC option contains NUL"))?,
            CString::new(fmad).map_err(|_| invalid("NVRTC option contains NUL"))?,
        ];
        let pointers: Vec<*const c_char> = options.iter().map(|s| s.as_ptr()).collect();
        // SAFETY: `program` was created above and the options are live.
        let rc = unsafe { compile(program, pointers.len() as c_int, pointers.as_ptr()) };
        let result = if rc == 0 { Ok(()) } else { Err(()) };

        let mut log_len = 0usize;
        // SAFETY: `program` is live; a failed size query is ignored.
        let has_log = unsafe { log_size(program, &mut log_len) } == 0 && log_len > 1;
        let mut log = vec![0u8; log_len.max(1)];
        if has_log {
            // SAFETY: `log` is allocated for `log_len` bytes.
            unsafe { log_blob(program, log.as_mut_ptr() as *mut c_char) };
        }

        let compiled = match result {
            Err(()) => Err(status(&self.path, &error_string, "compile", rc)),
            Ok(()) => {
                let mut len = 0usize;
                // SAFETY: `program` is live and the size pointer is valid.
                let size_rc = unsafe { ptx_size(program, &mut len) };
                if size_rc != 0 {
                    Err(status(&self.path, &error_string, "PTX size", size_rc))
                } else {
                    let mut bytes = vec![0u8; len];
                    // SAFETY: `bytes` is allocated for `len` bytes.
                    let blob_rc = unsafe { ptx_blob(program, bytes.as_mut_ptr() as *mut c_char) };
                    if blob_rc != 0 {
                        Err(status(&self.path, &error_string, "PTX", blob_rc))
                    } else {
                        bytes.truncate(bytes.iter().position(|&b| b == 0).unwrap_or(len));
                        String::from_utf8(bytes)
                            .map_err(|_| nvrtc_error(&self.path, "PTX encoding", "non-UTF-8"))
                    }
                }
            }
        };

        // SAFETY: `program` was created once and is not used afterwards.
        unsafe { destroy(&mut program) };
        if has_log && compiled.is_err() {
            let text = String::from_utf8_lossy(&log).trim().to_owned();
            return compiled.map_err(|e| e.context(text));
        }
        compiled
    }
}

fn invalid(message: &'static str) -> Error {
    Error::Backend(format!("CUDA NVRTC: {message}"))
}

fn nvrtc_error(path: &Path, stage: &str, err: impl std::fmt::Display) -> Error {
    Error::Backend(format!("CUDA NVRTC {stage} at {}: {err}", path.display()))
}

fn status(path: &Path, strings: &GetString, stage: &str, code: c_int) -> Error {
    // SAFETY: NVRTC returns a static NUL-terminated string for every code.
    let text = unsafe { strings(code) };
    let text = if text.is_null() {
        "unknown NVRTC status".into()
    } else {
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    };
    Error::Backend(format!(
        "CUDA NVRTC {stage} at {}: {text} ({code})",
        path.display()
    ))
}

trait Context {
    fn context(self, log: String) -> Self;
}

impl Context for Error {
    fn context(self, log: String) -> Self {
        match self {
            Error::Backend(text) if !log.is_empty() => {
                Error::Backend(format!("{text}\nNVRTC log:\n{log}"))
            }
            other => other,
        }
    }
}

fn versioned(path: &Path) -> Option<i32> {
    let name = path.file_name()?.to_str()?;
    let rest = name.strip_prefix("libnvrtc.so.")?;
    rest.parse().ok()
}

/// The `RUSTILIO_NVRTC` path, if the variable names one. An empty value counts
/// as unset so a shell placeholder cannot turn into an empty candidate.
fn configured_override() -> Option<PathBuf> {
    let value = std::env::var_os(ENV_NVRTC)?;
    if value.is_empty() {
        None
    } else {
        Some(PathBuf::from(value))
    }
}

/// Toolkit-directory discovery only. `RUSTILIO_NVRTC` is added by [`candidates`]
/// so the override can never be demoted by the version sort.
fn discover() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for dir in [
        "/usr/local/cuda/lib64",
        "/usr/local/cuda/targets/x86_64-linux/lib",
        "/usr/lib/x86_64-linux-gnu",
        "/usr/lib64",
        "/usr/local/lib",
    ] {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if versioned(&path).is_some() {
                paths.push(path);
            }
        }
        for name in ["libnvrtc.so", "libnvrtc.so.1"] {
            let path = Path::new(dir).join(name);
            if path.exists() {
                paths.push(path);
            }
        }
    }
    order(paths)
}

fn order(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.sort_by(|a, b| {
        versioned(b)
            .unwrap_or(0)
            .cmp(&versioned(a).unwrap_or(0))
            .then_with(|| a.cmp(b))
    });
    paths.dedup();
    paths
}

/// The override is the first candidate unconditionally (spec `nvrtc-sel-02`);
/// discovered generations follow newest-first and never repeat the override
/// path. This is exactly what `compile_all` walks.
fn candidates(explicit: Option<PathBuf>, discovered: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(path) = explicit {
        paths.push(path);
    }
    for path in order(discovered) {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

/// Where a candidate path came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    /// `RUSTILIO_NVRTC`.
    Override,
    /// A toolkit directory.
    Discovery,
}

/// One row of the device-free inventory: never compiles a kernel.
pub struct Candidate {
    pub path: PathBuf,
    /// Major from a versioned `libnvrtc.so.<N>` name, when the name has one.
    pub generation: Option<i32>,
    /// Version reported by `nvrtcVersion`, when the library loads.
    pub toolkit: Option<(i32, i32)>,
    pub source: Source,
}

/// Inventory the candidates the selector would try, in order. Opening a library
/// calls only `nvrtcVersion`; no device and no compilation is involved.
pub fn inventory() -> Vec<Candidate> {
    let explicit = configured_override();
    candidates(explicit.clone(), discover())
        .into_iter()
        .map(|path| {
            let source = if Some(&path) == explicit.as_ref() {
                Source::Override
            } else {
                Source::Discovery
            };
            Candidate {
                toolkit: Toolkit::open(&path).map(|toolkit| toolkit.version),
                generation: versioned(&path),
                source,
                path,
            }
        })
        .collect()
}

/// Render the inventory as a stable, tab-separated report. The first row is the
/// selected compile order entry; an empty inventory prints the fail-closed path.
pub fn render(rows: &[Candidate], requested: Option<&Path>) -> String {
    let mut out = String::new();
    out.push_str("# NVRTC candidate inventory (no device, no kernel compilation)\n");
    out.push_str(&format!("env={ENV_NVRTC}\n"));
    out.push_str(&format!(
        "override={}\n",
        requested.map_or_else(|| "unset".to_owned(), |p| p.display().to_string())
    ));
    out.push_str(&format!("candidates={}\n", rows.len()));
    out.push_str("index\tselected\tsource\tgeneration\ttoolkit\tpath\n");
    for (index, row) in rows.iter().enumerate() {
        let source = match row.source {
            Source::Override => "override",
            Source::Discovery => "discovery",
        };
        let generation = row
            .generation
            .map_or_else(|| "-".to_owned(), |value| value.to_string());
        let toolkit = row.toolkit.map_or_else(
            || "unloadable".to_owned(),
            |(major, minor)| format!("{major}.{minor}"),
        );
        out.push_str(&format!(
            "{index}\t{}\t{source}\t{generation}\t{toolkit}\t{}\n",
            if index == 0 { "yes" } else { "no" },
            row.path.display()
        ));
    }
    match rows.first() {
        Some(first) => out.push_str(&format!("selected={}\n", first.path.display())),
        None => {
            out.push_str("selected=none\n");
            out.push_str("verdict=no-candidates; compile_all fails closed (nvrtc-sel-04)\n");
        }
    }
    out
}

/// Full inventory report, for the `nvrtc-candidates` command.
pub fn inventory_report() -> String {
    render(&inventory(), configured_override().as_deref())
}

/// Compile the kernel with every discoverable NVRTC, newest generation first.
/// The caller tries each PTX against the device until the driver accepts one.
pub fn compile_all(source: &str, architecture: &str) -> Result<Vec<Compiled>> {
    let candidates = candidates(configured_override(), discover());
    if candidates.is_empty() {
        return Err(Error::Backend(
            "CUDA NVRTC: no libnvrtc candidate found; set RUSTILIO_NVRTC".into(),
        ));
    }
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for path in candidates {
        let Some(toolkit) = Toolkit::open(&path) else {
            // spec: nvrtc-sel-04 — the retained error must name the blocker.
            errors.push(format!(
                "{}: not loadable as NVRTC (no nvrtcVersion)",
                path.display()
            ));
            continue;
        };
        match toolkit.compile(source, architecture) {
            Ok(ptx) => out.push(Compiled {
                ptx,
                version: toolkit.version,
            }),
            Err(err) => errors.push(format!("{}: {err}", path.display())),
        }
    }
    if out.is_empty() {
        return Err(Error::Backend(format!(
            "CUDA NVRTC: no toolkit produced PTX\n{}",
            errors.join("\n")
        )));
    }
    Ok(out)
}

/// Newest discoverable PTX, for `compile-ptx` where no device exists.
pub fn compile_first(source: &str, architecture: &str) -> Result<String> {
    Ok(compile_all(source, architecture)?
        .into_iter()
        .next()
        .expect("nonempty compilation list")
        .ptx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versioned_library_names() {
        assert_eq!(versioned(Path::new("/x/libnvrtc.so.12")), Some(12));
        assert_eq!(versioned(Path::new("/x/libnvrtc.so.13")), Some(13));
        assert_eq!(versioned(Path::new("/x/libnvrtc.so")), None);
        assert_eq!(versioned(Path::new("/x/libnvrtc.so.12.4")), None);
    }

    #[test]
    fn orders_newest_generation_first_and_deduplicates() {
        let paths = vec![
            PathBuf::from("/b/libnvrtc.so"),
            PathBuf::from("/a/libnvrtc.so.12"),
            PathBuf::from("/a/libnvrtc.so.13"),
            PathBuf::from("/a/libnvrtc.so.12"),
        ];
        let ordered = order(paths);
        assert_eq!(
            ordered,
            vec![
                PathBuf::from("/a/libnvrtc.so.13"),
                PathBuf::from("/a/libnvrtc.so.12"),
                PathBuf::from("/b/libnvrtc.so"),
            ]
        );
    }

    #[test]
    fn override_precedes_every_discovered_generation() {
        // spec: nvrtc-sel-02. An older explicit generation still comes first;
        // the discovery sort must not demote it.
        let paths = candidates(
            Some(PathBuf::from("/opt/manual/libnvrtc.so.11")),
            vec![
                PathBuf::from("/usr/lib/libnvrtc.so.13"),
                PathBuf::from("/usr/lib/libnvrtc.so.12"),
            ],
        );
        assert_eq!(
            paths,
            vec![
                PathBuf::from("/opt/manual/libnvrtc.so.11"),
                PathBuf::from("/usr/lib/libnvrtc.so.13"),
                PathBuf::from("/usr/lib/libnvrtc.so.12"),
            ]
        );
    }

    #[test]
    fn override_is_not_repeated_by_discovery() {
        let shared = PathBuf::from("/usr/lib/libnvrtc.so.12");
        let paths = candidates(
            Some(shared.clone()),
            vec![shared.clone(), PathBuf::from("/usr/lib/libnvrtc.so.13")],
        );
        assert_eq!(
            paths,
            vec![shared, PathBuf::from("/usr/lib/libnvrtc.so.13")]
        );
    }

    #[test]
    fn no_override_keeps_pure_version_order() {
        let paths = candidates(
            None,
            vec![
                PathBuf::from("/usr/lib/libnvrtc.so.12"),
                PathBuf::from("/usr/lib/libnvrtc.so.13"),
            ],
        );
        assert_eq!(
            paths,
            vec![
                PathBuf::from("/usr/lib/libnvrtc.so.13"),
                PathBuf::from("/usr/lib/libnvrtc.so.12"),
            ]
        );
    }

    #[test]
    fn report_marks_the_first_candidate_selected() {
        let rows = vec![
            Candidate {
                path: PathBuf::from("/a/libnvrtc.so.12"),
                generation: Some(12),
                toolkit: Some((12, 4)),
                source: Source::Override,
            },
            Candidate {
                path: PathBuf::from("/b/libnvrtc.so.13"),
                generation: Some(13),
                toolkit: None,
                source: Source::Discovery,
            },
        ];
        let text = render(&rows, Some(Path::new("/a/libnvrtc.so.12")));
        assert!(text.contains("override=/a/libnvrtc.so.12\n"), "{text}");
        assert!(text.contains("candidates=2\n"), "{text}");
        assert!(
            text.contains("0\tyes\toverride\t12\t12.4\t/a/libnvrtc.so.12\n"),
            "{text}"
        );
        assert!(
            text.contains("1\tno\tdiscovery\t13\tunloadable\t/b/libnvrtc.so.13\n"),
            "{text}"
        );
        assert!(
            text.ends_with("selected=/a/libnvrtc.so.12\n"),
            "last line selects the first candidate: {text}"
        );
    }

    #[test]
    fn empty_report_names_the_fail_closed_path() {
        let text = render(&[], None);
        assert!(text.contains("override=unset\n"), "{text}");
        assert!(text.contains("candidates=0\n"), "{text}");
        assert!(text.contains("selected=none\n"), "{text}");
        assert!(text.contains("nvrtc-sel-04"), "{text}");
    }
}
