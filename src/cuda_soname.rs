// spec: drv-sel-07
//! Interposed `dlopen` so an unversioned `libcuda.so` lookup binds the real
//! driver soname `libcuda.so.1`.
//!
//! Split out of `cuda` (AIGGP size gate). cudarc's dynamic loading opens
//! `libcuda.so` first and cannot be told otherwise, and preloading
//! `libcuda.so.1` does not redirect that lookup; when `LD_LIBRARY_PATH`
//! contains a toolkit's `lib64`, the unversioned name resolves to the
//! toolkit's link-time stub, which answers `CUDA_ERROR_STUB_LIBRARY`. Every
//! other name (including all NVRTC libraries) passes straight through to the
//! system loader.
//!
//! # Bound
//!
//! GAP-DRV-09 bounds the global `no_mangle` `dlopen` interposition to exactly
//! this, and the sibling `tests` module enumerates the name mapping and the
//! forward:
//! `interposed_open` takes the real loader as a function pointer, so the tests
//! record its calls without a loader, a library or a device.
//!
//! - Only the exact, unversioned final path component `libcuda.so` is
//!   redirected. The final component is what follows the last `/`; matching is
//!   byte-exact, so `libcuda.so.1`, `libcuda.so.12`, `libcuda.so.stub`,
//!   `libcuda.so.bak`, `libcuda.so64`, `libcudart.so`, `libnvrtc.so.12`, an
//!   empty name, or a name that merely contains those bytes forwards unchanged.
//!   A trailing `/` makes the final component empty, so it forwards too.
//! - A match is rewritten only to the versioned `libcuda.so.1`, path-preserving:
//!   every byte before the final component (directory, duplicate separators,
//!   non-UTF-8 bytes) is copied untouched, and the name is the only change.
//! - If the alias open fails, the original name is retried unchanged, so the
//!   forward is faithful for every input.
//! - The caller's `flags` are forwarded unchanged, a null filename is
//!   forwarded unchanged, and no other symbol is interposed (`dlsym` is only
//!   used internally to find the real `dlopen`); a source test pins the single
//!   `#[unsafe(no_mangle)]` export.
//! - The anchor requirement stands: `anchor()` keeps this object linked, and if
//!   its call sites in `src/cuda.rs` are dropped the interposition silently
//!   disappears with no diagnostic; a source test pins the two call sites.
//!
//! The exposure is one name and a faithful forward, documented here rather
//! than claimed non-exploitable; see `docs/review-2026/gaps.md` GAP-DRV-09.

use std::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;

/// The versioned spelling of the CUDA driver soname, when `requested` names
/// the unversioned one: `libcuda.so` -> `libcuda.so.1`, path-preserving.
pub(crate) fn driver_soname_alias(requested: &[u8]) -> Option<Vec<u8>> {
    let (dir, name) = match requested.iter().rposition(|&byte| byte == b'/') {
        Some(index) => requested.split_at(index + 1),
        None => (&[][..], requested),
    };
    if name != b"libcuda.so" {
        return None;
    }
    let mut aliased = Vec::with_capacity(requested.len() + 2);
    aliased.extend_from_slice(dir);
    aliased.extend_from_slice(b"libcuda.so.1");
    Some(aliased)
}

type Dlopen = unsafe extern "C" fn(*const c_char, c_int) -> *mut c_void;

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

const RTLD_NEXT: *mut c_void = -1isize as *mut c_void;

fn real_dlopen() -> Option<Dlopen> {
    static REAL: OnceLock<Option<Dlopen>> = OnceLock::new();
    *REAL.get_or_init(|| {
        let sym = unsafe { dlsym(RTLD_NEXT, c"dlopen".as_ptr()) };
        if sym.is_null() {
            None
        } else {
            Some(unsafe { std::mem::transmute(sym) })
        }
    })
}

/// Interposed `dlopen` so the unversioned `libcuda.so` lookup binds the real
/// driver. See the module docs for why preloading cannot do this.
// SAFETY: forwards the exact arguments to the system `dlopen`, only ever
// substituting another loader-visible soname for the same library family,
// and never unwinds across the FFI boundary.
#[unsafe(no_mangle)]
unsafe extern "C" fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void {
    match real_dlopen() {
        Some(real) => interposed_open(real, filename, flags),
        None => std::ptr::null_mut(),
    }
}

/// The interposer's whole decision and forward, with the real loader passed in
/// so the always-run tests can record each call. `dlopen` supplies the process
/// loader; nothing else calls this.
fn interposed_open(real: Dlopen, filename: *const c_char, flags: c_int) -> *mut c_void {
    if filename.is_null() {
        // SAFETY: a null name is a valid `dlopen` request forwarded unchanged.
        return unsafe { real(filename, flags) };
    }
    // SAFETY: `filename` is a live NUL-terminated string for the call's sake.
    let requested = unsafe { std::ffi::CStr::from_ptr(filename) };
    if let Some(aliased) = driver_soname_alias(requested.to_bytes()) {
        if let Ok(preferred) = std::ffi::CString::new(aliased) {
            // SAFETY: `preferred` is a live NUL-terminated string.
            let handle = unsafe { real(preferred.as_ptr(), flags) };
            if !handle.is_null() {
                return handle;
            }
        }
    }
    // SAFETY: `filename` is forwarded unchanged to the system loader.
    unsafe { real(filename, flags) }
}

/// Link anchor: the interposed `dlopen` is never called from Rust, so without
/// a live reference the linker may drop this object and the interposition
/// silently disappears. Call at the entry points that load CUDA libraries.
pub(crate) fn anchor() {
    std::hint::black_box(dlopen as *const ());
}

#[cfg(test)]
#[path = "cuda_soname_tests.rs"]
mod tests;
