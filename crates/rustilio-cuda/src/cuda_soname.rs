// spec: drv-sel-07, cuda-loader-interposer-bound-01, cuda-loader-interposer-bound-02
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
//! # Portability
//!
//! `dlsym` and `RTLD_NEXT` are glibc loader facts, so `src/lib.rs` declares
//! this module only under `feature = "cuda"` plus `target_os = "linux"` and
//! emits a named `compile_error!` for the unsupported pairing.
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
//! - The rewrite allocates nothing (AUD-12): `interposed_open` writes the alias
//!   into a fixed `ALIAS_BUFFER_BYTES`-byte stack buffer. A rewrite whose alias
//!   plus its terminating NUL does not fit forwards the original name
//!   unchanged instead (fail-closed).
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

/// The exact unversioned final path component that is redirected.
const DRIVER_SONAME: &[u8] = b"libcuda.so";
/// The versioned driver soname the exact component is rewritten to.
const DRIVER_ALIAS: &[u8] = b"libcuda.so.1";
/// Size of the stack buffer an alias rewrite is built in, including its NUL.
///
/// This matches Linux `PATH_MAX`, so every realistic toolkit path fits — the
/// longest table entry (`/usr/local/cuda-12.4/lib64/libcuda.so.1`, 39 bytes)
/// is far below it — but it is not a guarantee for every loader-accepted path:
/// the alias is two bytes longer than the request, so a request within two
/// bytes of `PATH_MAX` cannot be rewritten and is forwarded unchanged
/// (fail-closed). A directory prefix through its last `/` of
/// `ALIAS_BUFFER_BYTES - DRIVER_ALIAS.len() - 1` (4,083) bytes is the longest
/// that still fits with the terminator; one byte more forwards the original.
const ALIAS_BUFFER_BYTES: usize = 4096;

/// The directory prefix (through the last `/`, empty without one) when the
/// final component of `requested` is byte-exact `libcuda.so`.
fn alias_prefix(requested: &[u8]) -> Option<&[u8]> {
    let dir = match requested.iter().rposition(|&byte| byte == b'/') {
        Some(index) => &requested[..=index],
        None => &[][..],
    };
    if &requested[dir.len()..] != DRIVER_SONAME {
        return None;
    }
    Some(dir)
}

/// The versioned spelling of the CUDA driver soname, when `requested` names
/// the unversioned one: `libcuda.so` -> `libcuda.so.1`, path-preserving.
///
/// The rewrite is written into `out` followed by its terminating NUL and
/// returned without it; it is refused when the alias plus NUL does not fit, so
/// the caller forwards the original name (fail-closed). `interposed_open` is
/// the production caller; the tests pin the decision table on the same rule.
fn driver_soname_alias<'a>(requested: &[u8], out: &'a mut [u8]) -> Option<&'a [u8]> {
    let dir = alias_prefix(requested)?;
    let alias_len = dir.len() + DRIVER_ALIAS.len();
    if alias_len >= out.len() {
        return None;
    }
    out[..dir.len()].copy_from_slice(dir);
    out[dir.len()..alias_len].copy_from_slice(DRIVER_ALIAS);
    out[alias_len] = 0;
    Some(&out[..alias_len])
}

type Dlopen = unsafe extern "C" fn(*const c_char, c_int) -> *mut c_void;

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

const RTLD_NEXT: *mut c_void = -1isize as *mut c_void;

fn real_dlopen() -> Option<Dlopen> {
    static REAL: OnceLock<Option<Dlopen>> = OnceLock::new();
    *REAL.get_or_init(|| {
        // SAFETY: RTLD_NEXT is the loader's next-object handle and the symbol
        // name is a NUL-terminated C string.
        let sym = unsafe { dlsym(RTLD_NEXT, c"dlopen".as_ptr()) };
        if sym.is_null() {
            None
        } else {
            // SAFETY: `dlsym` returned the non-null address of the process's
            // `dlopen`, whose C signature is exactly `Dlopen`; the typed
            // transmute states the sole cast the loader's untyped symbol
            // table allows.
            Some(unsafe { std::mem::transmute::<*mut c_void, Dlopen>(sym) })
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
    let mut alias = [0u8; ALIAS_BUFFER_BYTES];
    if let Some(preferred) = driver_soname_alias(requested.to_bytes(), &mut alias) {
        // SAFETY: `driver_soname_alias` wrote the NUL terminator directly
        // after `preferred`, so the alias is a live NUL-terminated string.
        let handle = unsafe { real(preferred.as_ptr().cast(), flags) };
        if !handle.is_null() {
            return handle;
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
