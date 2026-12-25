//! Tests for the bounded CUDA loader interposer.
//!
//! Kept in a sibling file so the source-text assertions read the module they
//! bound, never the assertions themselves.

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
/// The scan reads the module from this sibling file, and counts only a line
/// whose first tokens are the attribute, so neither test prose nor a needle's
/// own spelling can be evidence for itself.
#[test]
fn exactly_one_symbol_is_interposed() {
    let source = include_str!("cuda_soname.rs");
    let no_mangle = concat!("#[unsafe(", "no_mangle)]");
    let renamed = [
        concat!("#[export_", "name"),
        concat!("#[unsafe(export_", "name"),
    ];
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
    for needle in renamed {
        assert_eq!(
            attribute_lines(needle),
            0,
            "no renamed export beside the interposed dlopen"
        );
    }
}
