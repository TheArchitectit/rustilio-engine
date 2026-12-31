// spec: product-efficiency-15
//! Per-tensor placement, guards: the loader refuses a streamed tensor whose
//! copy would change rows, places the whole retainable set on the host tier when
//! the backend retains nothing, and refuses an over-budget or unplaced name.
//!
//! The exactness and attribution cases live in `tests/placement_streaming.rs`;
//! both files share `tests/support/placement_fixture.rs`.
#![cfg(all(unix, feature = "gguf"))]

#[path = "support/placement_fixture.rs"]
mod fixture;

use std::io::Cursor;

use fixture::{
    Artifact, HIDDEN, Q6K_TAG, RetainingCpu, RetainsWithoutStreaming, full_set, head_index,
    head_index_at, hidden, layer_zero, partial_set, without,
};
use rustilio_engine::{
    Cpu,
    graph_state::admission::Tier,
    packed_decoder::QWEN35_VOCAB,
    packed_operators::PreparedGatedDelta,
    qwen35_head::PreparedLmHead,
    residency::{PlacementError, PlacementSet},
};

#[test]
fn a_streamed_tensor_that_would_change_rows_is_refused_by_name() {
    let artifact = Artifact::new(&layer_zero());
    let index = artifact.index();
    // The full device set is servable: the backend retains every packed row and
    // the streamed arm is unused.
    PreparedGatedDelta::prepare_placed(
        &index,
        0,
        &mut artifact.open(),
        &RetainsWithoutStreaming,
        &full_set(),
    )
    .unwrap();
    // Streaming one Q6_K tensor on the same backend would swap the retained
    // Q6_K x Q8_K kernel for an F32 decode, so the loader refuses the tensor
    // instead of changing its rows.
    let refused = PreparedGatedDelta::prepare_placed(
        &index,
        0,
        &mut artifact.open(),
        &RetainsWithoutStreaming,
        &partial_set(),
    );
    let error = match refused {
        Ok(_) => panic!("a row-changing streamed tensor was accepted"),
        Err(error) => error,
    };
    let text = error.to_string();
    assert!(
        text.contains("blk.0.attn_qkv.weight"),
        "the refusal names the streamed tensor: {text}"
    );
    assert!(
        text.contains("rows"),
        "the refusal names the row change: {text}"
    );
}

#[test]
fn a_streamed_tied_head_that_would_change_rows_is_refused_by_name() {
    // The head binds from its header alone, so a header-only index names the
    // whole 417,177,600 B vocabulary matrix without building it.
    let index = head_index_at(
        &[(
            "token_embd.weight",
            [HIDDEN as u64, u64::from(QWEN35_VOCAB)],
            Q6K_TAG,
        )],
        1 << 40,
    );
    let mut streamed_head = PlacementSet::empty();
    streamed_head.place("token_embd.weight", Tier::Ssd);
    // The backend keeps the packed rows but cannot stream them: a streamed head
    // would decode to F32 while the retained one reduces Q6_K x Q8_K, so the
    // bind is refused before the tensor is read and names the tensor and rows.
    let refused = PreparedLmHead::bind_placed(
        &index,
        &RetainsWithoutStreaming,
        &mut Cursor::new(Vec::new()),
        &streamed_head,
    );
    let error = match refused {
        Ok(_) => panic!("a row-changing streamed tied head was accepted"),
        Err(error) => error,
    };
    let text = error.to_string();
    assert!(
        text.contains("token_embd.weight"),
        "the refusal names the streamed head: {text}"
    );
    assert!(
        text.contains("rows"),
        "the refusal names the row change: {text}"
    );
    // A backend that streams the packed rows under the same kernel is served by
    // the same host-tier placement: the tier does not select the arithmetic.
    PreparedLmHead::bind_placed(
        &index,
        &RetainingCpu,
        &mut Cursor::new(Vec::new()),
        &streamed_head,
    )
    .unwrap();
}

#[test]
fn a_backend_that_retains_nothing_places_every_tensor_on_the_host_tier() {
    let artifact = Artifact::new(&layer_zero());
    let index = artifact.index();
    // A non-retaining backend keeps no weight row: the derivation places every
    // retainable tensor on RAM instead of returning an empty set, so the CPU
    // lane streams the file as before.
    let placement =
        rustilio_engine::packed_decoder::device_placement(&index, false, Some(u64::MAX));
    assert_eq!(placement.gpu_bytes(&index).unwrap(), 0);
    assert_eq!(
        placement.streamed_bytes(&index).unwrap(),
        rustilio_engine::packed_decoder::device_weights_bytes(&index, true)
    );
    assert_eq!(placement.names_on(Tier::Gpu).count(), 0);
    assert_eq!(placement.names_on(Tier::Ram).count(), 5);
    // The loader honours it: every projection streams through the source and
    // none fails as "not placed by the declared set".
    let prepared =
        PreparedGatedDelta::prepare_placed(&index, 0, &mut artifact.open(), &Cpu, &placement)
            .unwrap();
    let mut session = prepared.start();
    let row = session.step_with(&mut artifact.open(), &hidden(0)).unwrap();
    assert_eq!(row.len(), HIDDEN);
}

#[test]
fn a_device_budget_admits_the_widest_tensors_and_streams_the_rest() {
    let index = head_index(&[
        ("blk.0.attn_qkv.weight", [256, 512], Q6K_TAG),
        ("blk.0.attn_gate.weight", [256, 256], Q6K_TAG),
        ("blk.0.ssm_out.weight", [256, 128], Q6K_TAG),
    ]);
    let candidates = rustilio_engine::packed_decoder::retainable_weights(&index);
    assert_eq!(candidates.len(), 3, "only the Q6_K tensors are retainable");
    let widest = index.tensors["blk.0.attn_qkv.weight"].nbytes();

    // A budget that holds only the widest tensor admits exactly it.
    let placed = PlacementSet::admit_within(&candidates, widest);
    assert_eq!(placed.tier_of("blk.0.attn_qkv.weight"), Some(Tier::Gpu));
    assert_eq!(placed.tier_of("blk.0.attn_gate.weight"), Some(Tier::Ram));
    assert_eq!(placed.gpu_bytes(&index).unwrap(), widest);

    // A budget below every tensor streams all of them, and the plan says so.
    let none = PlacementSet::admit_within(&candidates, widest - 1);
    assert!(none.names_on(Tier::Gpu).next().is_none());
    assert_eq!(none.gpu_bytes(&index).unwrap(), 0);
    assert!(none.line(&index).unwrap().contains("device_tensors=0"));

    // Admission is widest first: the gate and the output matrix are admitted
    // in their own order once the widest one fits.
    let all = PlacementSet::admit_within(&candidates, u64::MAX);
    let every: u64 = candidates.iter().map(|(_, bytes)| *bytes).sum();
    assert_eq!(all.gpu_bytes(&index).unwrap(), every);

    // A tensor the set says nothing about has no tier, and the loader refuses
    // it instead of guessing one.
    assert_eq!(all.tier_of("blk.24.nextn.eh_proj.weight"), None);
    assert_eq!(
        all.tier_required("blk.24.nextn.eh_proj.weight")
            .unwrap_err(),
        PlacementError::Unknown {
            tensor: "blk.24.nextn.eh_proj.weight".to_owned(),
        }
    );
}

#[test]
fn a_budget_overrun_and_an_unplaced_tensor_are_refused_by_name() {
    let index = head_index(&[
        ("blk.0.attn_qkv.weight", [256, 512], Q6K_TAG),
        ("blk.0.ssm_out.weight", [256, 128], Q6K_TAG),
    ]);
    let mut declared = PlacementSet::empty();
    declared.place("blk.0.attn_qkv.weight", Tier::Gpu);
    declared.place("blk.0.ssm_out.weight", Tier::Gpu);
    let admitted = declared.gpu_bytes(&index).unwrap();

    // A declaration wider than the budget is refused, naming the tier and the
    // widest tensor that does not fit under it.
    let over = declared
        .check_device_budget(&index, admitted - 1)
        .unwrap_err();
    assert_eq!(
        over,
        PlacementError::OverBudget {
            tensor: "blk.0.attn_qkv.weight".to_owned(),
            required_bytes: index.tensors["blk.0.attn_qkv.weight"].nbytes(),
            available_bytes: admitted - 1,
            tier: Tier::Gpu,
        }
    );
    let text = over.to_string();
    assert!(text.contains("gpu"), "the refusal names the tier: {text}");
    assert!(
        text.contains("blk.0.attn_qkv.weight"),
        "the refusal names the tensor: {text}"
    );
    // The same declaration inside the budget is accepted.
    declared.check_device_budget(&index, admitted).unwrap();

    // A prepared mixer refuses a tensor the set does not place, by name.
    let incomplete = without(full_set(), "blk.0.ssm_beta.weight");
    let artifact = Artifact::new(&layer_zero());
    let refused = PreparedGatedDelta::prepare_placed(
        &artifact.index(),
        0,
        &mut artifact.open(),
        &RetainingCpu,
        &incomplete,
    );
    let error = match refused {
        Ok(_) => panic!("an unplaced tensor was accepted"),
        Err(error) => error,
    };
    assert!(
        error.to_string().contains("blk.0.ssm_beta.weight"),
        "the refusal names the unplaced tensor: {error}"
    );
}
