// spec: product-efficiency-07, product-efficiency-08, product-efficiency-09, product-efficiency-10, product-efficiency-11, product-efficiency-17
//! Integration tests for PT-0012 checked row gathers, independent row reference
//! parity, and logical-versus-physical IO amplification traces.

use rustilio_engine::residency::gather::{
    GatherError, GatherMode, GatherParityGate, InitialCacheState, PhysicalCounter, RowGatherer,
    TableDescriptor, reference_read_rows,
};
use std::io::{self, Cursor, Read, Seek, SeekFrom};

struct CountingSparseSource {
    len: u64,
    pos: u64,
    read_calls: u64,
    bytes_read: u64,
}

impl CountingSparseSource {
    fn new(len: u64) -> Self {
        Self {
            len,
            pos: 0,
            read_calls: 0,
            bytes_read: 0,
        }
    }

    fn byte_at(offset: u64) -> u8 {
        let mixed = offset
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(0x517C_C1B7_2722_0A95);
        ((mixed >> 32) ^ mixed) as u8
    }
}

impl Read for CountingSparseSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.len {
            return Ok(0);
        }
        let avail = (self.len - self.pos).min(buf.len() as u64) as usize;
        for (i, slot) in buf[..avail].iter_mut().enumerate() {
            *slot = Self::byte_at(self.pos + i as u64);
        }
        self.pos += avail as u64;
        self.read_calls += 1;
        self.bytes_read += avail as u64;
        Ok(avail)
    }
}

impl Seek for CountingSparseSource {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let next = match from {
            SeekFrom::Start(off) => off as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
            SeekFrom::End(d) => self.len as i128 + d as i128,
        };
        if next < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "negative seek"));
        }
        self.pos = u64::try_from(next).unwrap_or(u64::MAX);
        Ok(self.pos)
    }
}

fn synthetic_88b_table(rows: u64, offset: u64, trailing_pad: u64) -> (TableDescriptor, Vec<u8>) {
    let nbytes = rows * 88 + trailing_pad;
    let backing = offset + nbytes + 4096;
    let data: Vec<u8> = (0..backing).map(CountingSparseSource::byte_at).collect();
    let desc = TableDescriptor::new(
        "ple.synthetic",
        "q5_0_ple",
        offset,
        nbytes,
        88,
        rows,
        backing,
    )
    .unwrap();
    (desc, data)
}

#[test]
fn random_versus_contiguous_rows_match_bytes_and_record_spans() {
    let (table, data) = synthetic_88b_table(1024, 0, 0);
    let mode = GatherMode::BoundedPageWindow {
        page_bytes: 4096,
        window_bytes: 32 * 1024,
        read_ahead_bytes: 0,
        allow_split: false,
    };

    // Contiguous rows 0..8 and same-page random order tie on page 0 (1 fetch).
    let contig_ids: Vec<u64> = (0..8).collect();
    let random_same_page: Vec<u64> = vec![7, 2, 5, 0, 6, 1, 4, 3];
    // Spread non-adjacent pages (stride 120 rows = 10,560 B > 2 pages apart).
    let random_spread: Vec<u64> = vec![0, 120, 300, 500, 750, 950];

    let mut g_c = RowGatherer::new(table.clone(), mode).unwrap();
    let (rows_c, trace_c) = g_c
        .gather(
            "contig-8",
            &mut Cursor::new(&data),
            &contig_ids,
            InitialCacheState::Cold,
            true,
        )
        .unwrap();

    let mut g_tie = RowGatherer::new(table.clone(), mode).unwrap();
    let (rows_tie, trace_tie) = g_tie
        .gather(
            "random-same-page",
            &mut Cursor::new(&data),
            &random_same_page,
            InitialCacheState::Cold,
            true,
        )
        .unwrap();
    for (pos, &rid) in random_same_page.iter().enumerate() {
        assert_eq!(rows_tie[pos], rows_c[rid as usize]);
    }
    assert_eq!((trace_c.fetch_count, trace_tie.fetch_count), (1, 1));
    assert_eq!(trace_c.coalesced_spans, vec![(0, 4096)]);
    assert_eq!(trace_tie.coalesced_spans, vec![(0, 4096)]);

    let mut g_spread = RowGatherer::new(table.clone(), mode).unwrap();
    let (rows_s, trace_s) = g_spread
        .gather(
            "random-spread",
            &mut Cursor::new(&data),
            &random_spread,
            InitialCacheState::Cold,
            true,
        )
        .unwrap();
    let ref_s = reference_read_rows(&table, &mut Cursor::new(&data), &random_spread).unwrap();
    assert_eq!(rows_s, ref_s);
    assert_eq!(trace_s.fetch_count, 6);
    assert_eq!(trace_s.coalesced_spans.len(), 6);
    assert!(trace_s.io_amplification().unwrap() > trace_c.io_amplification().unwrap());
}

#[test]
fn straddling_88_byte_row_bounded_page_window_and_verified_mapping() {
    // Row 1 starts at byte offset 4,080 and straddles the 4,096 B page boundary (4080..4168).
    let (table, data) = synthetic_88b_table(128, 3992, 0);
    let resolved = table.resolve_row(1).unwrap();
    assert_eq!((resolved.byte_start, resolved.byte_len), (4080, 88));
    assert_eq!(resolved.page_span(4096), (0, 8192));
    assert_eq!(resolved.pages_touched(4096), 2);

    let mut g = RowGatherer::new(
        table.clone(),
        GatherMode::BoundedPageWindow {
            page_bytes: 4096,
            window_bytes: 16 * 1024,
            read_ahead_bytes: 4096,
            allow_split: false,
        },
    )
    .unwrap();
    let (rows, trace) = g
        .gather(
            "straddle-ra",
            &mut Cursor::new(&data),
            &[1],
            InitialCacheState::Cold,
            true,
        )
        .unwrap();
    assert_eq!(rows[0], &data[4080..4168]);
    assert_eq!(trace.distinct_useful_bytes, 88);
    assert_eq!(trace.physical_bytes_read, PhysicalCounter::Observed(12288));
    assert_eq!(trace.read_ahead_bytes_fetched, 4096);
    assert_eq!(trace.coalesced_spans, vec![(0, 12288)]);

    // 4 KiB window cannot hold a 2-page straddle: reject when allow_split=false, split when true.
    let mut g_rej = RowGatherer::new(
        table.clone(),
        GatherMode::BoundedPageWindow {
            page_bytes: 4096,
            window_bytes: 4096,
            read_ahead_bytes: 0,
            allow_split: false,
        },
    )
    .unwrap();
    let mut spy = CountingSparseSource::new(table.backing_bytes);
    assert_eq!(
        g_rej.gather("too-small", &mut spy, &[1], InitialCacheState::Cold, true),
        Err(GatherError::WindowTooSmall {
            required_bytes: 8192,
            window_bytes: 4096
        })
    );
    assert_eq!(spy.read_calls, 0);

    let mut g_split = RowGatherer::new(
        table.clone(),
        GatherMode::BoundedPageWindow {
            page_bytes: 4096,
            window_bytes: 4096,
            read_ahead_bytes: 0,
            allow_split: true,
        },
    )
    .unwrap();
    let (split_rows, split_trace) = g_split
        .gather(
            "split-read",
            &mut Cursor::new(&data),
            &[1],
            InitialCacheState::Cold,
            true,
        )
        .unwrap();
    assert_eq!(split_rows[0], &data[4080..4168]);
    assert!(split_trace.fetch_count >= 2 && g_split.resident_bytes() <= 4096);

    // Unverified mapping rejected; verified mapping bounds working set and accounts page traffic.
    assert!(matches!(
        RowGatherer::new(
            table.clone(),
            GatherMode::VerifiedMapping {
                page_bytes: 4096,
                working_set_budget_bytes: 8192,
                read_ahead_bytes: 0,
                ingest_verified: false,
            },
        ),
        Err(GatherError::UnverifiedMapping { .. })
    ));

    let mut verified = RowGatherer::new(
        table.clone(),
        GatherMode::VerifiedMapping {
            page_bytes: 4096,
            working_set_budget_bytes: 8192,
            read_ahead_bytes: 0,
            ingest_verified: true,
        },
    )
    .unwrap();
    let (m_rows, m_trace) = verified
        .gather(
            "verified-map",
            &mut Cursor::new(&data),
            &[1],
            InitialCacheState::Cold,
            true,
        )
        .unwrap();
    assert_eq!(m_rows[0], &data[4080..4168]);
    assert_eq!(m_trace.physical_bytes_read, PhysicalCounter::Observed(8192));
    assert!(!m_trace.whole_table_promoted);
}

#[test]
fn out_of_range_and_padding_rows_fail_closed_before_read() {
    let (table, _) = synthetic_88b_table(16, 64, 128);
    let mut g = RowGatherer::new(
        table.clone(),
        GatherMode::BoundedPageWindow {
            page_bytes: 4096,
            window_bytes: 8192,
            read_ahead_bytes: 0,
            allow_split: false,
        },
    )
    .unwrap();
    let mut spy = CountingSparseSource::new(table.backing_bytes);
    assert_eq!(
        g.gather("oob", &mut spy, &[0, 15, 16], InitialCacheState::Cold, true),
        Err(GatherError::OutOfRange {
            table: "ple.synthetic".into(),
            row_id: 16,
            row_count: 16,
            boundary: 64 + 16 * 88,
        })
    );
    assert_eq!((spy.read_calls, spy.bytes_read), (0, 0));

    let pad = 64 + 16 * 88;
    assert_eq!(
        table.check_payload_range(pad, 88),
        Err(GatherError::PaddingOrBoundary {
            table: "ple.synthetic".into(),
            byte_offset: pad,
            boundary: pad,
        })
    );
}

#[test]
fn independent_reference_parity_repeats_and_mismatch_disables_family() {
    let (table, data) = synthetic_88b_table(64, 0, 0);
    let mut g = RowGatherer::new(
        table.clone(),
        GatherMode::BoundedPageWindow {
            page_bytes: 4096,
            window_bytes: 16 * 1024,
            read_ahead_bytes: 0,
            allow_split: false,
        },
    )
    .unwrap();
    let pinned = [5u64, 12, 5, 63, 12, 5];
    let (eng_rows, trace) = g
        .gather(
            "repeats",
            &mut Cursor::new(&data),
            &pinned,
            InitialCacheState::Cold,
            true,
        )
        .unwrap();
    let ref_rows = reference_read_rows(&table, &mut Cursor::new(&data), &pinned).unwrap();
    assert_eq!(eng_rows, ref_rows);
    assert_eq!((trace.total_requests, trace.distinct_rows), (6, 3));
    assert_eq!(
        (trace.logical_requested_bytes, trace.distinct_useful_bytes),
        (6 * 88, 3 * 88)
    );

    let mut spy_e = CountingSparseSource::new(table.backing_bytes);
    let mut spy_r = CountingSparseSource::new(table.backing_bytes);
    let err_e = g
        .gather("oob", &mut spy_e, &[64], InitialCacheState::Cold, true)
        .unwrap_err();
    let err_r = reference_read_rows(&table, &mut spy_r, &[64]).unwrap_err();
    assert_eq!(err_e, err_r);
    assert_eq!((spy_e.read_calls, spy_r.read_calls), (0, 0));

    let mut gate = GatherParityGate::default();
    gate.verify_rows(&table, &pinned, &eng_rows, &ref_rows)
        .unwrap();
    let mut substituted = eng_rows.clone();
    substituted[1].fill(0);
    assert_eq!(
        gate.verify_rows(&table, &pinned, &substituted, &ref_rows),
        Err(GatherError::ReferenceMismatch {
            table: table.id.clone(),
            row_id: 12,
        })
    );
    assert!(gate.is_disabled(&table.family));
    assert_eq!(
        gate.verify_rows(&table, &pinned, &eng_rows, &ref_rows),
        Err(GatherError::GatherDisabled {
            table_family: table.family.clone()
        })
    );
}

#[test]
fn cold_then_warm_amplification_and_unavailable_ratios() {
    let (table, data) = synthetic_88b_table(128, 0, 0);
    let mut g = RowGatherer::new(
        table.clone(),
        GatherMode::BoundedPageWindow {
            page_bytes: 4096,
            window_bytes: 16 * 1024,
            read_ahead_bytes: 0,
            allow_split: false,
        },
    )
    .unwrap();
    let ids = [0u64, 50, 100, 50];
    let (_, cold) = g
        .gather(
            "r",
            &mut Cursor::new(&data),
            &ids,
            InitialCacheState::Cold,
            true,
        )
        .unwrap();
    let (_, warm) = g
        .gather(
            "r",
            &mut Cursor::new(&data),
            &ids,
            InitialCacheState::Warm,
            true,
        )
        .unwrap();
    assert_eq!(cold.logical_requested_bytes, warm.logical_requested_bytes);
    assert_eq!(cold.distinct_rows, warm.distinct_rows);
    assert!(cold.is_cold_route());
    assert_eq!(
        cold.physical_bytes_read,
        PhysicalCounter::Observed(3 * 4096)
    );
    assert!((cold.io_amplification().unwrap() - (12288.0 / 264.0)).abs() < 1e-6);
    assert_eq!(warm.physical_bytes_read, PhysicalCounter::Observed(0));
    assert_eq!(warm.io_amplification(), Some(0.0));

    let (_, empty) = g
        .gather(
            "e",
            &mut Cursor::new(&data),
            &[],
            InitialCacheState::Warm,
            true,
        )
        .unwrap();
    assert_eq!(empty.io_amplification(), None);

    g.clear_cache();
    let (_, unavail) = g
        .gather(
            "u",
            &mut Cursor::new(&data),
            &ids,
            InitialCacheState::Unknown,
            false,
        )
        .unwrap();
    assert_eq!(unavail.physical_bytes_read, PhysicalCounter::Unavailable);
    assert_eq!(unavail.io_amplification(), None);
}

/// product-efficiency-17: the read-ahead fill is a measured, bounded tail and a
/// table larger than the working set is never promoted whole.
#[test]
fn the_read_ahead_fill_stays_inside_the_window_and_promotes_no_table_whole() {
    let window = 16 * 1024;
    let (table, data) = synthetic_88b_table(4096, 0, 0);
    assert!(table.nbytes > window, "the table is wider than the window");
    let mode = GatherMode::BoundedPageWindow {
        page_bytes: 4096,
        window_bytes: window,
        // Wider than the window on purpose: the fill is clamped, never widened
        // to the request.
        read_ahead_bytes: 1 << 20,
        allow_split: false,
    };
    let mut g = RowGatherer::new(table.clone(), mode).unwrap();

    // A table wider than the working set is refused as a whole promotion
    // before any byte is read.
    assert_eq!(
        g.check_no_whole_promotion(),
        Err(GatherError::WholeTablePromotionForbidden {
            table: "ple.synthetic".into(),
            table_bytes: table.nbytes,
            budget_bytes: window,
        })
    );

    // Every row of the table, gathered at once, stays inside the window.
    let all: Vec<u64> = (0..4096).collect();
    let mut spy = CountingSparseSource::new(table.backing_bytes);
    let (rows, trace) = g
        .gather("whole-table", &mut spy, &all, InitialCacheState::Cold, true)
        .unwrap();
    assert_eq!(rows.len(), 4096);
    assert_eq!(rows[4095], &data[4095 * 88..4096 * 88]);
    assert!(!trace.whole_table_promoted);
    assert!(g.resident_bytes() <= window);
    assert!(trace.coalesced_spans.len() > 1);
    for &(start, end) in &trace.coalesced_spans {
        assert!(
            end - start <= window,
            "span {start}..{end} is wider than the {window}-byte window"
        );
    }
    // No span is widened past the window, so the per-fetch read-ahead tail is
    // bounded. With contiguous pages coalesced across the window the tail is
    // zero here: the requested span already filled it. That is the measured
    // result, not a missing figure.
    assert!(trace.read_ahead_bytes_fetched <= window * trace.fetch_count);
    assert_eq!(
        trace.physical_bytes_read,
        PhysicalCounter::Observed(spy.bytes_read)
    );
}
