// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-08, recover-packed-dense-02
//   recover-packed-dense-08 - Text, head and ring boundaries fail closed
//   recover-packed-dense-02 - The async ring bounds occupancy and emits in source order

//! Async-ring ordering, backpressure and slot reuse. Every case is synthetic:
//! no device, no driver, no file, no thread, no timing claim.

use rustilio_engine::async_ring::{
    ChunkSource, Config, Emitted, MemorySource, Scheduler, SlotState, Stats, digest,
};

/// FNV-1a 64 written independently of the module so a changed constant cannot
/// move both the implementation and the expectation.
fn reference_digest(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The whole expected emission sequence: source order, own bytes only.
fn reference(data: &[u8], chunk_bytes: usize) -> Vec<Emitted> {
    data.chunks(chunk_bytes)
        .enumerate()
        .map(|(chunk, bytes)| Emitted {
            chunk,
            bytes: bytes.len(),
            digest: reference_digest(bytes),
        })
        .collect()
}

/// Deterministic byte pattern; no `rand` dependency.
fn pattern(len: usize) -> Vec<u8> {
    let mut state = 0x1234_5678_9abc_def0u64;
    (0..len)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            state as u8
        })
        .collect()
}

fn scheduler(data: &[u8], chunk_bytes: usize, slots: usize) -> Scheduler<MemorySource> {
    Scheduler::new(
        MemorySource::new(data.to_vec(), chunk_bytes).unwrap(),
        Config { slots, chunk_bytes },
    )
    .unwrap()
}

/// Deterministic pseudo-random completion pick, so a seeded schedule replays
/// exactly.
fn seeded_picker(mut state: u64) -> impl FnMut(&[u64]) -> usize {
    move |held| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state % held.len() as u64) as usize
    }
}

/// Drive the ring to completion, letting `pick` choose which outstanding ticket
/// completes next. Newly free slots are refilled immediately, so the schedule
/// exercises reuse rather than one burst per ring fill.
fn run_with(
    mut pick: impl FnMut(&[u64]) -> usize,
    data: &[u8],
    chunk_bytes: usize,
    slots: usize,
) -> (Vec<Emitted>, Stats) {
    let mut ring = scheduler(data, chunk_bytes, slots);
    let mut held: Vec<u64> = Vec::new();
    let mut emitted = Vec::new();
    while !ring.is_done() {
        if held.is_empty() {
            held = ring.pump().unwrap();
            assert!(
                !held.is_empty(),
                "ring reported work left with no ticket in flight"
            );
        }
        let ticket = held.remove(pick(&held));
        ring.complete(ticket).unwrap();
        emitted.extend(ring.drain());
        held.extend(ring.pump().unwrap());
    }
    assert!(
        held.is_empty(),
        "every ticket must retire before the ring is done"
    );
    (emitted, ring.stats())
}

#[test]
fn in_order_completion_matches_the_independent_reference() {
    let data = pattern(16 * 37 + 11);
    let (emitted, _) = run_with(|_| 0, &data, 37, 3);
    assert_eq!(emitted, reference(&data, 37));
    assert_eq!(digest(b""), reference_digest(b""));
    assert_eq!(digest(&data[..37]), reference_digest(&data[..37]));
}

#[test]
fn newest_first_completion_still_emits_in_source_order() {
    let data = pattern(16 * 37 + 11);
    let (emitted, stats) = run_with(|held| held.len() - 1, &data, 37, 4);
    assert_eq!(emitted, reference(&data, 37));
    // Four slots means four chunks are in flight before the first completion.
    assert_eq!(stats.max_running, 4);
    assert_eq!(stats.max_outstanding, 4);
}

#[test]
fn every_completion_schedule_produces_identical_bytes() {
    let data = pattern(16 * 37 + 11);
    let expected = reference(&data, 37);
    let runs = [
        run_with(|_| 0, &data, 37, 3),
        run_with(|held| held.len() - 1, &data, 37, 3),
        run_with(|held| held.len() / 2, &data, 37, 4),
        run_with(seeded_picker(0x5eed), &data, 37, 4),
        run_with(seeded_picker(0xdead_beef), &data, 37, 2),
    ];
    for (emitted, stats) in runs {
        assert_eq!(emitted, expected);
        assert_eq!(stats.emitted as usize, expected.len());
    }
}

#[test]
fn a_seeded_schedule_replays_exactly() {
    let data = pattern(301);
    let first = run_with(seeded_picker(0x00c0_ffee), &data, 41, 3);
    let second = run_with(seeded_picker(0x00c0_ffee), &data, 41, 3);
    assert_eq!(first, second);
}

#[test]
fn backpressure_blocks_admission_until_a_slot_drains() {
    let data = pattern(20);
    let mut ring = scheduler(&data, 4, 2); // five chunks, two slots
    let tickets = ring.pump().unwrap();
    assert_eq!(tickets.len(), 2);
    assert_eq!(ring.outstanding(), 2);

    assert_eq!(ring.admit().unwrap(), None, "ring is full");
    assert_eq!(ring.dispatch(), None, "nothing is filled");

    // The newer chunk finishes first and must wait behind the older one.
    ring.complete(tickets[1]).unwrap();
    assert!(ring.drain().is_empty(), "head chunk is still running");
    assert_eq!(ring.admit().unwrap(), None, "no slot has drained yet");

    ring.complete(tickets[0]).unwrap();
    let emitted = ring.drain();
    assert_eq!(
        emitted.iter().map(|entry| entry.chunk).collect::<Vec<_>>(),
        vec![0, 1],
        "the early completion joins the head once the head is done"
    );
    assert_eq!(ring.outstanding(), 0);
    assert!(ring.admit().unwrap().is_some(), "drain freed a slot");
    assert_eq!(ring.outstanding(), 1);
}

#[test]
fn drain_releases_a_contiguous_completed_prefix_only() {
    let data = pattern(40);
    let mut ring = scheduler(&data, 8, 4); // five chunks
    let tickets = ring.pump().unwrap();
    assert_eq!(tickets.len(), 4);
    // Complete the last three, leaving the head running.
    for ticket in &tickets[1..] {
        ring.complete(*ticket).unwrap();
    }
    assert!(ring.drain().is_empty());
    ring.complete(tickets[0]).unwrap();
    let emitted = ring.drain();
    assert_eq!(
        emitted.iter().map(|entry| entry.chunk).collect::<Vec<_>>(),
        vec![0, 1, 2, 3]
    );
}

#[test]
fn short_last_chunk_hashes_only_its_own_bytes() {
    let data = pattern(17);
    let (emitted, _) = run_with(|_| 0, &data, 7, 1);
    assert_eq!(emitted, reference(&data, 7));
    assert_eq!(emitted[2].bytes, 3);

    // A one-slot ring refilled slot 0 for the last chunk, so bytes 3..7 of the
    // staging buffer still hold the tail of the previous chunk. They must not
    // enter the digest.
    let mut stale = data[14..17].to_vec();
    stale.extend_from_slice(&data[10..14]);
    assert_eq!(emitted[2].digest, reference_digest(&data[14..17]));
    assert_ne!(emitted[2].digest, reference_digest(&stale));
}

#[test]
fn slot_state_follows_the_documented_lifecycle() {
    let data = pattern(8);
    let mut ring = scheduler(&data, 4, 2);
    assert_eq!(ring.slot_state(0).unwrap(), SlotState::Free);

    let slot = ring.admit().unwrap().unwrap();
    assert_eq!(slot, 0);
    assert_eq!(ring.slot_state(slot).unwrap(), SlotState::Filled);

    let ticket = ring.dispatch().unwrap();
    assert_eq!(ring.slot_state(slot).unwrap(), SlotState::Running);

    ring.complete(ticket).unwrap();
    assert_eq!(ring.slot_state(slot).unwrap(), SlotState::Complete);

    assert_eq!(ring.drain().len(), 1);
    assert_eq!(ring.slot_state(slot).unwrap(), SlotState::Free);
    assert!(ring.slot_state(9).is_err(), "slot index is bounds checked");
}

#[test]
fn tickets_are_issued_in_chunk_order_and_retire_on_completion() {
    let data = pattern(64);
    let mut ring = scheduler(&data, 8, 3); // eight chunks
    let tickets = ring.pump().unwrap();
    assert_eq!(tickets, vec![0, 1, 2]);
    for (chunk, &ticket) in tickets.iter().enumerate() {
        assert_eq!(ring.ticket_chunk(ticket).unwrap(), chunk);
    }

    ring.complete(tickets[0]).unwrap();
    assert!(
        ring.complete(tickets[0]).is_err(),
        "a ticket completes once"
    );
    assert!(
        ring.ticket_chunk(tickets[0]).is_err(),
        "a completed ticket is retired"
    );
    assert!(
        ring.complete(tickets.len() as u64).is_err(),
        "a ticket the ring never issued is rejected"
    );

    ring.complete(tickets[1]).unwrap();
    ring.complete(tickets[2]).unwrap();
    assert_eq!(ring.drain().len(), 3);
    let next = ring.pump().unwrap();
    assert_eq!(next, vec![3, 4, 5], "ticket numbers keep counting up");
    assert_eq!(ring.ticket_chunk(3).unwrap(), 3);
}

#[test]
fn completions_and_dispatches_cannot_race_the_state_machine() {
    let data = pattern(16);
    let mut ring = scheduler(&data, 4, 2);
    assert!(ring.complete(0).is_err(), "no ticket has been issued");

    let slot = ring.admit().unwrap().unwrap();
    assert!(ring.complete(0).is_err(), "a filled slot is not running");
    assert_eq!(ring.slot_state(slot).unwrap(), SlotState::Filled);

    // A failed completion must leave the ring usable.
    let ticket = ring.dispatch().unwrap();
    ring.complete(ticket).unwrap();
    assert_eq!(ring.drain().len(), 1);
}

#[test]
fn geometry_is_validated_up_front() {
    assert!(
        Scheduler::new(
            MemorySource::new(vec![0u8; 8], 4).unwrap(),
            Config {
                slots: 0,
                chunk_bytes: 4,
            },
        )
        .is_err()
    );
    assert!(
        Config {
            slots: 2,
            chunk_bytes: 0,
        }
        .validate()
        .is_err()
    );
    assert!(MemorySource::new(vec![0u8; 8], 0).is_err());
    assert!(
        Scheduler::new(
            MemorySource::new(vec![0u8; 8], 4).unwrap(),
            Config {
                slots: 2,
                chunk_bytes: 8,
            },
        )
        .is_err(),
        "a source width that differs from the ring width is rejected"
    );
}

#[test]
fn memory_source_reads_exact_chunks_and_bounds_its_arguments() {
    let source = MemorySource::new((0..17u8).collect::<Vec<_>>(), 8).unwrap();
    assert_eq!(source.chunk_bytes(), 8);
    assert_eq!(source.chunk_count(), 3);

    let mut full = [0u8; 8];
    assert_eq!(source.read_chunk(0, &mut full).unwrap(), 8);
    assert_eq!(full, [0, 1, 2, 3, 4, 5, 6, 7]);

    let mut last = [0u8; 8];
    assert_eq!(source.read_chunk(2, &mut last).unwrap(), 1);
    assert_eq!(last[0], 16);

    assert!(source.read_chunk(3, &mut last).is_err(), "past the end");
    let mut small = [0u8; 4];
    assert!(
        source.read_chunk(0, &mut small).is_err(),
        "short destination"
    );
}

#[test]
fn empty_source_is_done_without_doing_anything() {
    let mut ring = scheduler(&[], 8, 2);
    assert!(ring.is_done());
    assert_eq!(ring.outstanding(), 0);
    assert!(ring.pump().unwrap().is_empty());
    assert!(ring.drain().is_empty());
    assert!(ring.admit().unwrap().is_none());
    assert_eq!(ring.stats(), Stats::default());
}

#[test]
fn stats_count_every_event_without_exceeding_the_ring() {
    let data = pattern(160);
    let (emitted, stats) = run_with(|_| 0, &data, 16, 3);
    assert_eq!(emitted.len(), 10);
    assert_eq!(stats.admitted, 10);
    assert_eq!(stats.dispatched, 10);
    assert_eq!(stats.completed, 10);
    assert_eq!(stats.emitted, 10);
    assert_eq!(stats.max_running, 3, "three slots were filled at once");
    assert!(stats.max_outstanding <= 3);
}
