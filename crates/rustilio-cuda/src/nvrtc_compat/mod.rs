//! NVRTC generation selection for mixed CUDA toolkit installs.
//!
//! A host can expose several CUDA toolkits at once. The unversioned
//! `libnvrtc.so` is usually the newest one, and a newer toolkit emits a PTX ISA
//! the installed driver may reject with `CUDA_ERROR_UNSUPPORTED_PTX_VERSION`.
//! `cudarc` hard-codes the unversioned-name-first search, so this module loads
//! versioned NVRTC libraries directly and compiles candidates lazily: the next
//! generation is compiled only after the device rejects the previous one, and
//! the CUDA backend keeps the first PTX the driver accepts.
//!
//! An explicit `RUSTILIO_NVRTC` library is first-only (GAP-DRV-07): it is the
//! sole attempt, discovery is skipped entirely, and a failing pin never
//! advances to a discovered generation. Without a pin every candidate failure
//! (dlopen, compile or rejection) is retained and named when nothing works.
//!
//! It does not change the generated kernel source or any numerical option.
//!
//! Linux only: `discovery` uses glibc loader symbols (`dladdr`) and
//! `std::os::unix::ffi::OsStrExt`. `src/lib.rs` declares this module only
//! under `feature = "cuda"` plus `target_os = "linux"` and emits a named
//! `compile_error!` for the unsupported pairing, so `mod discovery` needs no
//! item-level cfg of its own.
// spec: nvrtc-sel-01, nvrtc-sel-02, nvrtc-sel-04

use crate::{Error, Result};
use libloading::Library;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr;

mod discovery;
pub(crate) use discovery::*;

/// One compiled PTX module and the toolkit that produced it.
#[derive(Debug)]
pub struct Compiled {
    pub ptx: String,
    pub version: (i32, i32),
    pub path: PathBuf,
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
    fn open(path: &Path) -> Result<Self> {
        let lib = unsafe { Library::new(path) }.map_err(|err| nvrtc_error(path, "dlopen", err))?;
        let version_fn: libloading::Symbol<Version> = unsafe { lib.get(b"nvrtcVersion\0") }
            .map_err(|err| nvrtc_error(path, "nvrtcVersion symbol", err))?;
        let mut major = 0;
        let mut minor = 0;
        if unsafe { version_fn(&mut major, &mut minor) } != 0 {
            return Err(nvrtc_error(path, "nvrtcVersion", "query failed"));
        }
        Ok(Self {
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

        // Every string is built before the program exists, so no error path
        // can return between nvrtcCreateProgram and nvrtcDestroyProgram.
        let source = CString::new(source).map_err(|_| invalid("NVRTC source contains NUL"))?;
        let name = CString::new("matvec.cu").map_err(|_| invalid("NVRTC name contains NUL"))?;
        let option = CString::new(format!("--gpu-architecture={architecture}"))
            .map_err(|_| invalid("NVRTC option contains NUL"))?;
        let fmad =
            CString::new("--fmad=false").map_err(|_| invalid("NVRTC option contains NUL"))?;
        let options = [option, fmad];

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
            // The log size includes the NUL terminator and is not trimmed by
            // `str::trim`, so cut at the first NUL before reading.
            let end = log.iter().position(|&b| b == 0).unwrap_or(log.len());
            let text = String::from_utf8_lossy(&log[..end]).trim().to_owned();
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

/// Compile with one specific NVRTC library.
pub fn compile_with(path: &Path, source: &str, architecture: &str) -> Result<Compiled> {
    let toolkit = Toolkit::open(path)?;
    let ptx = toolkit.compile(source, architecture)?;
    Ok(Compiled {
        ptx,
        version: toolkit.version,
        path: path.to_owned(),
    })
}

/// Compile candidates lazily in selection order, handing each compiled PTX to
/// `try_ptx` and returning the first one it accepts. The next candidate is
/// compiled only after `try_ptx` rejects the previous one, so a PTX the driver
/// accepts is never preceded by needless full compilations. Every candidate
/// failure is retained; when nothing is accepted the error names each
/// candidate's blocker (nvrtc-sel-04).
///
/// An explicit `RUSTILIO_NVRTC` pin is first-only (GAP-DRV-07): the pinned
/// library is the sole attempt and discovery is skipped entirely -- no scan, no
/// loader probes -- so a pin that fails to compile or whose PTX the device
/// rejects is refused naming the pin and its blocker, never advancing to a
/// discovered candidate. With no pin the ordered newest-first candidates
/// (nvrtc-sel-02) are tried as above.
pub fn select<T>(
    source: &str,
    architecture: &str,
    try_ptx: &mut dyn FnMut(&Compiled) -> std::result::Result<T, String>,
) -> Result<(Compiled, T)> {
    if let Some(pin) = override_path() {
        // GAP-DRV-07 first-only: the attempt list is exactly [pin] and neither
        // discovery nor the loader is touched.
        return select_from(
            std::slice::from_ref(&pin),
            source,
            architecture,
            &mut compile_with,
            try_ptx,
            Some(&pin),
        );
    }
    // One env read decides the policy (GAP-DRV-07): the unpinned list is built
    // from discovery only, never from `candidates()`, which re-reads
    // `RUSTILIO_NVRTC` and could re-insert a pin this branch already saw absent.
    let candidates = order_candidates(None, discover());
    select_from(
        &candidates,
        source,
        architecture,
        &mut compile_with,
        try_ptx,
        None,
    )
}

/// The selection loop behind [`select`], with compilation injectable.
///
/// `pinned` is the first-only policy seam (GAP-DRV-07): when it is `Some`, the
/// attempt list is the pinned path itself, taken from this argument and never
/// from the candidate slice, so no caller ordering can bypass the pin or
/// advance past it. A pin that yields no accepted PTX is refused naming the pin
/// and its blocker, stating that discovery was not tried (nvrtc-sel-02).
fn select_from<T>(
    candidates: &[PathBuf],
    source: &str,
    architecture: &str,
    compile: &mut dyn FnMut(&Path, &str, &str) -> Result<Compiled>,
    try_ptx: &mut dyn FnMut(&Compiled) -> std::result::Result<T, String>,
    pinned: Option<&Path>,
) -> Result<(Compiled, T)> {
    let attempts: Vec<&Path> = match pinned {
        Some(pin) => vec![pin],
        None => candidates.iter().map(PathBuf::as_path).collect(),
    };
    if attempts.is_empty() {
        return Err(Error::Backend(
            "CUDA NVRTC: no libnvrtc candidate found; set RUSTILIO_NVRTC".into(),
        ));
    }
    let mut failures: Vec<String> = Vec::new();
    for path in attempts {
        let compiled = match compile(path, source, architecture) {
            Ok(compiled) => compiled,
            Err(err) => {
                failures.push(err.to_string());
                continue;
            }
        };
        match try_ptx(&compiled) {
            Ok(used) => return Ok((compiled, used)),
            Err(reason) => failures.push(format!("{}: {reason}", path.display())),
        }
    }
    Err(match pinned {
        Some(pin) => pinned_refusal(pin, failures.join("\n")),
        None => no_usable_ptx(failures),
    })
}

/// First-only pin refusal: the pinned path, its blocker(s), and the fact that
/// discovered candidates were not tried (GAP-DRV-07). Blockers keep the
/// nvrtc-sel-04 wording carried by `compile_with` and the rejection reason.
fn pinned_refusal(pin: &Path, blocker: impl std::fmt::Display) -> Error {
    Error::Backend(format!(
        "CUDA NVRTC: pinned RUSTILIO_NVRTC library {} produced no usable PTX\n{blocker}\ndiscovered candidates were not tried (first-only pin policy, GAP-DRV-07)",
        pin.display()
    ))
}

/// Terminal error when no candidate compiled and loaded: every recorded
/// blocker, first candidate first (the newest generation is the key
/// diagnostic when a driver rejected its PTX).
fn no_usable_ptx(failures: Vec<String>) -> Error {
    Error::Backend(format!(
        "CUDA NVRTC: no candidate toolkit produced usable PTX\n{}",
        failures.join("\n")
    ))
}

#[cfg(test)]
mod pin_policy_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn v(major: i32, minor: i32, patch: i32) -> NvrtcVersion {
        NvrtcVersion {
            major,
            minor,
            patch,
        }
    }

    #[test]
    fn parses_versioned_library_names() {
        assert_eq!(versioned(Path::new("/x/libnvrtc.so.12")), Some(v(12, 0, 0)));
        assert_eq!(versioned(Path::new("/x/libnvrtc.so.13")), Some(v(13, 0, 0)));
        assert_eq!(versioned(Path::new("/x/libnvrtc.so")), None);
        // Full-version filenames are real install spellings and must count.
        assert_eq!(
            versioned(Path::new("/x/libnvrtc.so.12.4")),
            Some(v(12, 4, 0))
        );
        assert_eq!(
            versioned(Path::new("/x/libnvrtc.so.12.4.127")),
            Some(v(12, 4, 127))
        );
        assert_eq!(
            versioned(Path::new("/x/libnvrtc.so.12.9.86")),
            Some(v(12, 9, 86))
        );
        assert_eq!(
            versioned(Path::new("/x/libnvrtc.so.13.1.115")),
            Some(v(13, 1, 115))
        );
        assert_eq!(versioned(Path::new("/x/libnvrtc.so.12.x")), None);
        assert_eq!(versioned(Path::new("/x/libnvrtc.so.12.4.127.1")), None);
        assert_eq!(versioned(Path::new("/x/libnvrtc.so.")), None);
        assert_eq!(versioned(Path::new("/x/libnvrtc-builtins.so.12.4")), None);
        assert_eq!(versioned(Path::new("/x/libnvrtc.so64_12")), None);
    }

    #[test]
    fn override_stays_first_while_discovered_sort_newest() {
        let ordered = order_candidates(
            Some(PathBuf::from("/opt/pin/libnvrtc.so")),
            vec![
                PathBuf::from("/b/libnvrtc.so"),
                PathBuf::from("/a/libnvrtc.so.12"),
                PathBuf::from("/a/libnvrtc.so.13"),
                PathBuf::from("/a/libnvrtc.so.12"),
                PathBuf::from("/a/libnvrtc.so.12.4.127"),
            ],
        );
        assert_eq!(
            ordered,
            vec![
                // Never re-sorted, even though it parses as no generation.
                PathBuf::from("/opt/pin/libnvrtc.so"),
                PathBuf::from("/a/libnvrtc.so.13"),
                // 12.9-style finer versions lead their major; the duplicate
                // and the weaker 12.0 spelling of the same major trail it.
                PathBuf::from("/a/libnvrtc.so.12.4.127"),
                PathBuf::from("/a/libnvrtc.so.12"),
                PathBuf::from("/b/libnvrtc.so"),
            ]
        );
    }

    #[test]
    fn override_named_like_a_version_still_sorts_first() {
        let ordered = order_candidates(
            Some(PathBuf::from("/p/libnvrtc.so.12.4")),
            vec![
                PathBuf::from("/a/libnvrtc.so.13"),
                PathBuf::from("/a/libnvrtc.so.12"),
            ],
        );
        assert_eq!(
            ordered,
            vec![
                PathBuf::from("/p/libnvrtc.so.12.4"),
                PathBuf::from("/a/libnvrtc.so.13"),
                PathBuf::from("/a/libnvrtc.so.12"),
            ]
        );
    }

    #[test]
    fn dedup_collapses_aliased_paths_to_first_spelling() {
        let dir = std::env::temp_dir().join(format!("rustilio-nvrtc-dedup-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let real = dir.join("libnvrtc.so.12.4.127");
        std::fs::write(&real, b"not a library").unwrap();
        let soname = dir.join("libnvrtc.so.12");
        std::os::unix::fs::symlink(&real, &soname).unwrap();
        let unversioned = dir.join("libnvrtc.so");
        std::os::unix::fs::symlink(&soname, &unversioned).unwrap();

        let deduped = dedup_canonical(vec![
            soname.clone(),
            real.clone(),
            unversioned.clone(),
            PathBuf::from("/missing/libnvrtc.so.13"),
            PathBuf::from("/missing/libnvrtc.so.13"),
        ]);
        assert_eq!(
            deduped,
            vec![soname, PathBuf::from("/missing/libnvrtc.so.13")]
        );

        std::fs::remove_dir_all(&dir).unwrap();
    }

    // spec: nvrtc-sel-04
    #[test]
    fn failure_report_names_every_candidate_blocker() {
        let err = no_usable_ptx(vec![
            "/a/libnvrtc.so.13: driver rejected PTX: CUDA_ERROR_UNSUPPORTED_PTX_VERSION".into(),
            "/b/libnvrtc.so.12: dlopen: file too short".into(),
        ]);
        let Error::Backend(text) = err else {
            panic!("blocker report must be a backend error");
        };
        // The primary (first-tried) candidate's failure comes first.
        let first = text
            .find("/a/libnvrtc.so.13")
            .expect("names first candidate");
        let second = text
            .find("/b/libnvrtc.so.12")
            .expect("names second candidate");
        assert!(first < second);
        assert!(text.contains("CUDA_ERROR_UNSUPPORTED_PTX_VERSION"));
        assert!(text.contains("dlopen: file too short"));
    }

    // spec: nvrtc-sel-04
    #[test]
    fn open_failure_names_the_path_and_stage() {
        let dir = std::env::temp_dir().join(format!("rustilio-nvrtc-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let junk = dir.join("libnvrtc.so.13");
        std::fs::write(&junk, b"not an ELF").unwrap();

        let err = compile_with(&junk, "void k() {}", "compute_89").unwrap_err();
        let Error::Backend(text) = err else {
            panic!("open failure must be a backend error");
        };
        assert!(text.contains("dlopen"), "names the stage: {text}");
        assert!(text.contains(&junk.display().to_string()), "names the path");

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
