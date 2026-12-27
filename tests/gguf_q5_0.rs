#![cfg(feature = "gguf")]
//! Hardened Q5_0 (GGUF tensor type 6) row fixtures, split out of
//! `tests/gguf.rs` (2497/2500 at the 2026-12-27 audit) so the rewrite fits the
//! test-file cap. Nothing is dropped: the original byte-exact test keeps its
//! name here, and the two audit findings each get a focused regression test.
//!
//! The fixture (see `tests/support/q5_0_fixture.rs`) has two rows of four
//! blocks with eight distinct scales, so a row-1 read fails if the reader seeks
//! to row 0, and `d != 1.0` exercises the scale multiply instead of the
//! multiplicative identity.

#[path = "support/q5_0_fixture.rs"]
mod q5_0;

use q5_0::{SCALES, expected_row, fixture};
use std::io::Cursor;

#[test]
fn q5_0_row_geometry_and_decode_matches_reference() {
    let f = fixture();
    let span = &f.index.tensors["ple"];
    assert_eq!((span.nbytes(), span.rows()), (176, 2));
    let row0 = span
        .read_rows(&mut Cursor::new(f.bytes.as_slice()), 0, 1)
        .unwrap();
    let row1 = span
        .read_rows(&mut Cursor::new(f.bytes.as_slice()), 1, 1)
        .unwrap();
    assert_eq!(row0.weights(), expected_row(0).as_slice());
    assert_eq!(row1.weights(), expected_row(1).as_slice());
}

#[test]
fn q5_0_row_seek_is_discriminating() {
    // Eight distinct blocks: reading row 1 must resolve to blocks 4..8, not to
    // row 0's blocks 0..4, and both rows must differ from each other.
    let f = fixture();
    let span = &f.index.tensors["ple"];
    let both = span
        .read_rows(&mut Cursor::new(f.bytes.as_slice()), 0, 2)
        .unwrap();
    assert_eq!(both.weights().len(), 256);
    let (row0, row1) = both.weights().split_at(128);
    assert_eq!(row0, expected_row(0).as_slice());
    assert_eq!(row1, expected_row(1).as_slice());
    assert_ne!(row0, row1);
    let only = span
        .read_rows(&mut Cursor::new(f.bytes.as_slice()), 1, 1)
        .unwrap();
    assert_eq!(only.weights(), row1);
}

#[test]
fn q5_0_scale_is_not_the_multiplicative_identity() {
    // Every block scale is != 1.0, so the decoded levels are the products, not
    // the raw 5-bit levels. Row 1 block 0: d = 0.125, levels -15 and 2.
    assert!(SCALES.iter().all(|&d| d != 1.0));
    let f = fixture();
    let span = &f.index.tensors["ple"];
    let row1 = span
        .read_rows(&mut Cursor::new(f.bytes.as_slice()), 1, 1)
        .unwrap();
    assert_eq!(row1.weights()[0], -1.875);
    assert_eq!(row1.weights()[16], 0.25);
    assert_ne!(row1.weights()[0], -15.0);
    assert_ne!(row1.weights()[16], 2.0);
}
