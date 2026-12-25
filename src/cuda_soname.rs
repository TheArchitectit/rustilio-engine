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
//! this, and `tests` below enumerate the name mapping and the forward:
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
mod tests {
    use super::{anchor, driver_soname_alias, interposed_open};
    use std::ffi::{c_char, c_int, c_void, CStr, CString};
    use std::sync::Mutex;

    /// One recorded loader call: the name as passed (None for a null pointer)
    /// and the flags verbatim.
    static CALLS: Mutex<Vec<(Option<CString>, c_int)>> = Mutex::new(Vec::new());

    fn record(name: *const c_char, flags: c_int) -> Option<CString> {
        let name = if name.is_null() {
            None
        } else {
            Some(unsafe { CStr::from_ptr(name) }.to_owned())
        };
        CALLS.lock().unwrap().push((name.clone(), flags));
        name
    }

    fn take_calls() -> Vec<(Option<CString>, c_int)> {
        std::mem::take(&mut *CALLS.lock().unwrap())
    }

    /// Answers the versioned name only, so a match proves the alias is tried
    /// first and a mismatch proves the direct forward.
    unsafe extern "C" fn accepting_loader(name: *const c_char, flags: c_int) -> *mut c_void {
        match record(name, flags) {
            Some(name) if name.as_bytes() == b"libcuda.so.1" => 1 as *mut c_void,
            _ => std::ptr::null_mut(),
        }
    }

    unsafe extern "C" fn failing_loader(name: *const c_char, flags: c_int) -> *mut c_void {
        record(name, flags);
        std::ptr::null_mut()
    }

    /// Every spelling the interposer can see maps to the stated decision: the
    /// exact unversioned final component aliases, everything else forwards.
    #[test]
    fn driver_alias_decision_table_covers_exact_name_and_near_misses() {
        const TABLE: &[(&[u8], Option<&[u8]>)] = &[
            // The one intended change, with and without a directory.
            (b"libcuda.so", Some(b"libcuda.so.1")),
            (b"/libcuda.so", Some(b"/libcuda.so.1")),
            (b"/x/libcuda.so", Some(b"/x/libcuda.so.1")),
            (
                b"/usr/local/cuda-12.4/lib64/libcuda.so",
                Some(b"/usr/local/cuda-12.4/lib64/libcuda.so.1"),
            ),
            // Only the final component decides; the rest is prefix.
            (b"libcuda.so.bak/libcuda.so", Some(b"libcuda.so.bak/libcuda.so.1")),
            (b"//libcuda.so", Some(b"//libcuda.so.1")),
            (b"dir//libcuda.so", Some(b"dir//libcuda.so.1")),
            (b"/x/\xff/libcuda.so", Some(b"/x/\xff/libcuda.so.1")),
            // Near misses that must pass straight through.
            (b"", None),
            (b"/", None),
            (b"libcuda.so/", None),
            (b"libcuda.so//", None),
            (b"libcuda.so.1", None),
            (b"libcuda.so.12", None),
            (b"libcuda.so.stub", None),
            (b"libcuda.so.bak", None),
            (b"libcuda.so64", None),
            (b"libcuda.so64_12", None),
            (b"xlibcuda.so", None),
            (b"libcuda.solibcuda.so.bak", None),
            (b"libcudart.so", None),
            (b"libnvrtc.so.12", None),
            (b"libnvidia-ml.so.1", None),
            (b"libc.so.6", None),
            (b"/x/libcuda.so.bak", None),
            (b"libcuda.so.1/libcuda.so.bak", None),
        ];
        for &(requested, expected) in TABLE {
            assert_eq!(
                driver_soname_alias(requested).as_deref(),
                expected,
                "requested {requested:?}"
            );
        }
    }

    /// The rewrite changes nothing except the final component.
    #[test]
    fn driver_alias_preserves_the_directory_prefix_and_other_bytes() {
        let requested: &[u8] = b"/opt/vendor/lib64/libcuda.so";
        let aliased = driver_soname_alias(requested).expect("exact name aliases");
        let prefix = &requested[..requested.len() - b"libcuda.so".len()];
        assert_eq!(aliased, [prefix, b"libcuda.so.1"].concat());
        assert_eq!(aliased.len(), requested.len() + 2);
    }

    /// The forward itself: a match opens the alias first with the caller's
    /// exact flags; a failed alias open retries the original name; a near miss
    /// forwards directly; a null name forwards. The loader is a recording
    /// double standing in for control flow only -- no library loads.
    #[test]
    fn interposer_forwards_the_alias_first_then_the_original_name() {
        let name = CString::new("libcuda.so").unwrap();
        let handle = interposed_open(accepting_loader, name.as_ptr(), 0x102);
        assert_eq!(handle, 1 as *mut c_void);
        assert_eq!(
            take_calls(),
            vec![(Some(CString::new("libcuda.so.1").unwrap()), 0x102)]
        );

        // Alias rejected: the original name is retried with the same flags.
        let handle = interposed_open(failing_loader, name.as_ptr(), 0x102);
        assert!(handle.is_null());
        assert_eq!(
            take_calls(),
            vec![
                (Some(CString::new("libcuda.so.1").unwrap()), 0x102),
                (Some(name.clone()), 0x102),
            ]
        );

        // A near miss is forwarded directly, once.
        let other = CString::new("libcudart.so").unwrap();
        let _ = interposed_open(accepting_loader, other.as_ptr(), 0x1);
        assert_eq!(take_calls(), vec![(Some(other), 0x1)]);

        // A null filename is forwarded unchanged.
        let _ = interposed_open(failing_loader, std::ptr::null(), 0x2);
        assert_eq!(take_calls(), vec![(None, 0x2)]);
    }

    /// The anchor only works if the CUDA entry points reference it; this reads
    /// the call sites' source so deleting either one fails a test.
    #[test]
    fn anchor_call_sites_remain_at_the_cuda_entry_points() {
        anchor();
        let cuda = include_str!("cuda.rs");
        assert_eq!(
            cuda.matches("cuda_soname::anchor()").count(),
            2,
            "both CUDA entry points must anchor the interposer"
        );
    }

    /// The bound is one interposed symbol: exactly the exported `dlopen` and no
    /// renamed export. A second export would widen the exposure silently.
    ///
    /// Only a line whose first tokens are the attribute counts, and each needle
    /// is assembled with `concat!` so this module's own prose and assertions are
    /// not evidence for themselves.
    #[test]
    fn exactly_one_symbol_is_interposed() {
        let source = include_str!("cuda_soname.rs");
        let no_mangle = concat!("#[unsafe(", "no_mangle)]");
        let renamed = concat!("#[export_", "name");
        let attribute_lines = |needle: &str| {
            source
                .lines()
                .filter(|line| line.trim_start().starts_with(needle))
                .count()
        };
        assert_eq!(
            attribute_lines(no_mangle),
            1,
            "exactly one no_mangle export: the interposed dlopen"
        );
        assert_eq!(
            attribute_lines(renamed),
            0,
            "no renamed export beside the interposed dlopen"
        );
    }
}
