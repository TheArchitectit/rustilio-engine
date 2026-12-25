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
    let Some(real) = real_dlopen() else {
        return std::ptr::null_mut();
    };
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
