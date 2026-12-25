//! Candidate discovery and selection order for NVRTC libraries.
//!
//! Split out of `nvrtc_compat` (AIGGP size gate): this half finds every
//! loader-visible and directory-scanned `libnvrtc` and orders candidates
//! (nvrtc-sel-02); the parent module compiles them lazily.
// spec: nvrtc-sel-02, nvrtc-sel-04

use libloading::Library;
use std::ffi::{CStr, OsStr, c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

pub(crate) const ENV_NVRTC: &str = "RUSTILIO_NVRTC";

#[repr(C)]
struct DlInfo {
    dli_fname: *const c_char,
    dli_fbase: *mut c_void,
    dli_sname: *const c_char,
    dli_saddr: *mut c_void,
}

unsafe extern "C" {
    fn dladdr(address: *const c_void, info: *mut DlInfo) -> c_int;
}

/// Parsed `libnvrtc.so.<major>[.<minor>[.<patch>]]` suffix of a library name.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct NvrtcVersion {
    pub(crate) major: i32,
    pub(crate) minor: i32,
    pub(crate) patch: i32,
}

pub(crate) fn versioned(path: &Path) -> Option<NvrtcVersion> {
    let name = path.file_name()?.to_str()?;
    let rest = name.strip_prefix("libnvrtc.so.")?;
    let mut parts = rest.split('.');
    let mut nums = [0i32; 3];
    let mut count = 0;
    for part in parts.by_ref() {
        if count == 3 {
            return None;
        }
        nums[count] = part.parse().ok()?;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    Some(NvrtcVersion {
        major: nums[0],
        minor: nums[1],
        patch: nums[2],
    })
}

/// The explicit `RUSTILIO_NVRTC` library path, when the operator set one.
pub fn override_path() -> Option<PathBuf> {
    std::env::var_os(ENV_NVRTC).map(PathBuf::from)
}

/// Every candidate library in selection order (nvrtc-sel-02): the explicit
/// override first, never re-sorted, then discovered libraries newest
/// generation first. Aliased spellings of one library (symlink chains,
/// side-by-side toolkit trees) collapse to the first spelling seen.
pub fn candidates() -> Vec<PathBuf> {
    order_candidates(override_path(), discover())
}

/// Pin the override ahead of the sorted discoveries. Pure apart from the
/// canonicalization inside [`dedup_canonical`]; unknown files keep their
/// spelling as the dedup key.
pub(crate) fn order_candidates(pinned: Option<PathBuf>, mut discovered: Vec<PathBuf>) -> Vec<PathBuf> {
    discovered.sort_by(|a, b| {
        versioned(b)
            .cmp(&versioned(a))
            .then_with(|| a.cmp(b))
    });
    discovered.dedup();
    let mut out = Vec::new();
    out.extend(pinned);
    out.extend(discovered);
    dedup_canonical(out)
}

/// Collapse paths that resolve to the same file, keeping the first spelling.
pub(crate) fn dedup_canonical(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    for path in paths {
        let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !seen.contains(&key) {
            seen.push(key);
            out.push(path);
        }
    }
    out
}

pub(crate) fn discover() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for dir in search_dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if versioned(&path).is_some() {
                paths.push(path);
            }
        }
        for name in ["libnvrtc.so", "libnvrtc.so.1"] {
            let path = dir.join(name);
            if path.exists() {
                paths.push(path);
            }
        }
    }
    paths.extend(loader_visible());
    paths
}

/// Directories worth scanning: `LD_LIBRARY_PATH`, every installed toolkit's
/// `lib64`/`targets/*/lib` (side-by-side trees included), and the multiarch
/// system library directories.
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(search_path) = std::env::var_os("LD_LIBRARY_PATH") {
        for dir in search_path.to_string_lossy().split(':') {
            if !dir.is_empty() {
                dirs.push(PathBuf::from(dir));
            }
        }
    }
    let mut roots = vec![PathBuf::from("/usr/local/cuda"), PathBuf::from("/opt/cuda")];
    for base in ["/usr/local", "/opt"] {
        let Ok(entries) = std::fs::read_dir(base) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == "cuda" || name.starts_with("cuda-") {
                roots.push(entry.path());
            }
        }
    }
    for root in roots {
        dirs.push(root.join("lib64"));
        dirs.push(root.join("targets/x86_64-linux/lib"));
        dirs.push(root.join("targets/aarch64-linux/lib"));
    }
    for dir in [
        "/usr/lib/x86_64-linux-gnu",
        "/usr/lib/aarch64-linux-gnu",
        "/usr/lib64",
        "/usr/lib",
        "/usr/local/lib",
    ] {
        dirs.push(PathBuf::from(dir));
    }
    dirs
}

/// Candidates the dynamic loader can see (`ld.so.cache`, `LD_LIBRARY_PATH`)
/// even when they live outside the scanned directories. Merged with the
/// directory scan, then deduplicated.
fn loader_visible() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for name in [
        "libnvrtc.so.13",
        "libnvrtc.so.12",
        "libnvrtc.so.11",
        "libnvrtc.so.1",
        "libnvrtc.so",
    ] {
        if let Some(path) = loader_probe(name) {
            paths.push(path);
        }
    }
    paths
}

/// Ask the loader which file a soname resolves to, via `dlopen` + `dladdr`.
fn loader_probe(name: &str) -> Option<PathBuf> {
    let lib = unsafe { Library::new(name) }.ok()?;
    let symbol: libloading::Symbol<*mut c_void> =
        unsafe { lib.get(b"nvrtcVersion\0") }.ok()?;
    let address = *symbol;
    if address.is_null() {
        return None;
    }
    let mut info = DlInfo {
        dli_fname: ptr::null(),
        dli_fbase: ptr::null_mut(),
        dli_sname: ptr::null(),
        dli_saddr: ptr::null_mut(),
    };
    // SAFETY: `address` is a symbol in the open library and `info` is valid
    // storage; the path is copied out before the handle drops and unmaps.
    let rc = unsafe { dladdr(address, &mut info) };
    if rc == 0 || info.dli_fname.is_null() {
        return None;
    }
    // SAFETY: the loader returns a NUL-terminated path for the mapped object.
    let path = PathBuf::from(OsStr::from_bytes(
        unsafe { CStr::from_ptr(info.dli_fname) }.to_bytes(),
    ));
    drop(lib);
    Some(path)
}
