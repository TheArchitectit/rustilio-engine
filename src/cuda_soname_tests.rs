//! Tests for the bounded CUDA loader interposer.
//!
//! Kept in a sibling file so the source-text assertions read the module they
//! bound, never the assertions themselves.

use super::{ALIAS_BUFFER_BYTES, DRIVER_ALIAS, anchor, driver_soname_alias, interposed_open};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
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

/// The non-null sentinel handle the accepting doubles return and the tests
/// compare against. Never dereferenced; `null_mut` stays reserved for the
/// failure path.
fn sentinel_handle() -> *mut c_void {
    std::ptr::dangling_mut::<c_void>()
}

/// Held for the whole of each loader-recording test and released when that
/// test ends. The harness runs tests on parallel threads while the recorder
/// above is process-global, so unserialized tests interleave their pushes
/// and drains (measured: 13 of 40 parallel runs failed with cross-test
/// payloads). Acquisition also drains residue a previously failed test left
/// behind, so a panic in one test cannot pollute the next.
fn isolated() -> std::sync::MutexGuard<'static, ()> {
    static SERIAL: Mutex<()> = Mutex::new(());
    let guard = SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    take_calls();
    guard
}

/// Answers the versioned name only, so a match proves the alias is tried
/// first and a mismatch proves the direct forward.
unsafe extern "C" fn accepting_loader(name: *const c_char, flags: c_int) -> *mut c_void {
    match record(name, flags) {
        Some(name) if name.as_bytes() == b"libcuda.so.1" => sentinel_handle(),
        _ => std::ptr::null_mut(),
    }
}

/// Answers a final component `libcuda.so.1` under any directory prefix, so a
/// match proves the prefix was copied into the stack buffer untouched.
unsafe extern "C" fn accepting_path_alias_loader(name: *const c_char, flags: c_int) -> *mut c_void {
    let answered = record(name, flags).is_some_and(|name| {
        let bytes = name.as_bytes();
        bytes == b"libcuda.so.1" || bytes.ends_with(b"/libcuda.so.1")
    });
    if answered {
        sentinel_handle()
    } else {
        std::ptr::null_mut()
    }
}

unsafe extern "C" fn failing_loader(name: *const c_char, flags: c_int) -> *mut c_void {
    record(name, flags);
    std::ptr::null_mut()
}

/// Every spelling the interposer can see maps to the stated decision: the
/// exact unversioned final component aliases, everything else forwards.
// spec: drv-sel-07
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
        (
            b"libcuda.so.bak/libcuda.so",
            Some(b"libcuda.so.bak/libcuda.so.1"),
        ),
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
    let mut buffer = [0u8; ALIAS_BUFFER_BYTES];
    for &(requested, expected) in TABLE {
        let aliased_len = {
            let aliased = driver_soname_alias(requested, &mut buffer);
            assert_eq!(aliased, expected, "requested {requested:?}");
            aliased.map(<[u8]>::len)
        };
        if let Some(aliased_len) = aliased_len {
            assert_eq!(
                buffer[aliased_len], 0,
                "alias carries its terminating NUL: {requested:?}"
            );
        }
    }
}

/// The rewrite changes nothing except the final component.
// spec: drv-sel-07
#[test]
fn driver_alias_preserves_the_directory_prefix_and_other_bytes() {
    let requested: &[u8] = b"/opt/vendor/lib64/libcuda.so";
    let mut buffer = [0u8; ALIAS_BUFFER_BYTES];
    let aliased = driver_soname_alias(requested, &mut buffer).expect("exact name aliases");
    let prefix = &requested[..requested.len() - b"libcuda.so".len()];
    assert_eq!(aliased, [prefix, b"libcuda.so.1"].concat());
    assert_eq!(aliased.len(), requested.len() + 2);
}

/// The terminating NUL counts against the buffer: an output exactly as long
/// as the alias is refused, one byte more fits.
#[test]
fn alias_rewrite_counts_the_terminator_against_the_buffer() {
    let requested: &[u8] = b"/opt/vendor/lib64/libcuda.so";
    let alias_len = requested.len() + 2;
    let mut no_nul = vec![0u8; alias_len];
    assert_eq!(driver_soname_alias(requested, &mut no_nul[..]), None);
    let mut with_nul = vec![0u8; alias_len + 1];
    assert_eq!(
        driver_soname_alias(requested, &mut with_nul[..]),
        Some(&b"/opt/vendor/lib64/libcuda.so.1"[..])
    );
    assert_eq!(with_nul[alias_len], 0);
}

/// The forward itself: a match opens the alias first with the caller's
/// exact flags; a failed alias open retries the original name; a near miss
/// forwards directly; a null name forwards. The loader is a recording
/// double standing in for control flow only -- no library loads.
// spec: drv-sel-07
#[test]
fn interposer_forwards_the_alias_first_then_the_original_name() {
    let _guard = isolated();
    let name = CString::new("libcuda.so").unwrap();
    let handle = interposed_open(accepting_loader, name.as_ptr(), 0x102);
    assert_eq!(handle, sentinel_handle());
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

/// A path match is rewritten through the stack buffer: every byte before the
/// final component (including non-UTF-8 bytes) is copied untouched.
// spec: drv-sel-07
#[test]
fn interposer_preserves_the_directory_prefix_and_non_utf8_bytes() {
    let _guard = isolated();
    let name = CString::new(b"/x/\xff/libcuda.so".to_vec()).unwrap();
    let handle = interposed_open(accepting_path_alias_loader, name.as_ptr(), 0x7);
    assert_eq!(handle, sentinel_handle());
    assert_eq!(
        take_calls(),
        vec![(
            Some(CString::new(b"/x/\xff/libcuda.so.1".to_vec()).unwrap()),
            0x7
        )]
    );
}

/// The stack bound fails closed: the longest alias that fits is rewritten;
/// one byte more forwards the original name and the alias is never tried.
#[test]
fn interposer_forwards_unchanged_when_the_alias_exceeds_the_stack_bound() {
    let _guard = isolated();
    let max_dir = ALIAS_BUFFER_BYTES - DRIVER_ALIAS.len() - 1;
    let fits = CString::new(format!("{}/libcuda.so", "a".repeat(max_dir - 1))).unwrap();
    let handle = interposed_open(accepting_path_alias_loader, fits.as_ptr(), 0x3);
    assert_eq!(handle, sentinel_handle());
    let calls = take_calls();
    assert_eq!(calls.len(), 1, "the alias is opened alone");
    let called = calls[0].0.as_ref().expect("a name was passed");
    assert!(called.as_bytes().ends_with(b"/libcuda.so.1"));
    assert_eq!(called.as_bytes().len(), ALIAS_BUFFER_BYTES - 1);

    let over = CString::new(format!("{}/libcuda.so", "a".repeat(max_dir))).unwrap();
    let handle = interposed_open(accepting_path_alias_loader, over.as_ptr(), 0x3);
    assert!(handle.is_null());
    assert_eq!(take_calls(), vec![(Some(over), 0x3)]);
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
// spec: drv-sel-07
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

/// The module performs no heap allocation (AUD-12): the alias rewrite lives in
/// a fixed stack buffer, so no heap container appears in the module source.
#[test]
fn interposer_module_uses_no_heap_containers() {
    let source = include_str!("cuda_soname.rs");
    for needle in [
        concat!("Vec", "<"),
        concat!("Vec", "::"),
        concat!("CStr", "ing"),
        concat!("Box", "<"),
        concat!("to", "_vec"),
        concat!("to", "_owned"),
        concat!("format", "!"),
    ] {
        assert!(
            !source.contains(needle),
            "no heap container in the interposer module: {needle}"
        );
    }
}
