// completion audit wiring (2027-01-01): requirements this file proves.
// spec: product-core-07
//   product-core-07 - Explicit operator capability matching

// spec: product-core-01
//! The `qwen35` family through `prepare` and a session, on synthetic files.
//!
//! Every file here is written by the test process at a size a test builds in
//! a few hundred kilobytes. The hand-computed models place the few weights
//! their arithmetic needs in an otherwise zero model, so each expectation is
//! a short chain a test recomputes in `f64`.
//!
//! One bound is on every expectation here. The projection kernel quantizes
//! its activation to Q8_K per block of 256 values, in steps of the block's
//! largest value over 127, so a logit that one row of the head reads is known
//! to within one such step of the largest value of the normalized state.
//!
//! The Q6_K kernel exists only in a build with the `gguf` feature. The tests
//! that prepare a model are compiled with that feature; a build without it
//! runs the one test that holds the kernel refusal.

#![cfg(unix)]

#[path = "support/mini_qwen35.rs"]
mod mini;

use mini::MiniFile;
#[cfg(feature = "gguf")]
use mini::{BlockKind, Edit, MiniSpec, Placed};
#[cfg(feature = "gguf")]
use rustilio_engine::artifact::DType;
use rustilio_engine::graph_state::executors::qwen35;
#[cfg(not(feature = "gguf"))]
use rustilio_engine::graph_state::{BackendKind, Kernel, MatchError};
use rustilio_engine::graph_state::{Budget, GraphError, PreparedGraph, Term, Tier, prepare};
#[cfg(feature = "gguf")]
use rustilio_engine::graph_state::{FamilyError, FamilyId, FamilyTerms, Session};
use rustilio_engine::{Cpu, ModelSpec};

const VOCAB: u32 = 32;
/// The RMS norm epsilon of the small model.
#[cfg(feature = "gguf")]
const EPSILON: f64 = 1e-6;
/// The smallest value a weight of the synthetic file takes.
#[cfg(feature = "gguf")]
const SIXTEENTH: f32 = 1.0 / 16.0;

fn spec() -> ModelSpec {
    ModelSpec {
        vocab: VOCAB,
        eos: 0,
        max_context: 4096,
    }
}

fn budget() -> Budget {
    Budget {
        tier: Tier::Ram,
        usable_bytes: 400_000_000,
        step_tokens: 8,
    }
}

/// The plan the family declares for `file`, admitting `kv_tokens` tokens.
fn plan_for(file: &MiniFile, kv_tokens: u64) -> rustilio_engine::graph_state::GraphPlan {
    qwen35::plan(
        &file.view,
        spec(),
        "token_embd.weight",
        kv_tokens,
        Term::known(0),
        Term::known(0),
    )
    .unwrap()
}

fn attempt(file: &MiniFile, kv_tokens: u64) -> Result<PreparedGraph<'_>, GraphError> {
    prepare(
        &Cpu,
        &file.held,
        &file.view,
        &plan_for(file, kv_tokens),
        &budget(),
    )
}

#[cfg(feature = "gguf")]
fn prepared(file: &MiniFile, kv_tokens: u64) -> PreparedGraph<'_> {
    attempt(file, kv_tokens).unwrap()
}

/// The error of a refused prepare. The prepared graph is not printable, so
/// the test reads the error without formatting the success value.
fn refusal(result: Result<PreparedGraph<'_>, GraphError>) -> GraphError {
    result.err().expect("prepare must be refused")
}

#[cfg(feature = "gguf")]
/// Whether `actual` is `expected` to within one Q8_K step of `largest`.
fn near(actual: f32, expected: f64, largest: f64) -> bool {
    (f64::from(actual) - expected).abs() <= largest / 127.0 + 1e-5
}

#[cfg(feature = "gguf")]
fn silu(x: f64) -> f64 {
    x / (1.0 + (-x).exp())
}

#[cfg(feature = "gguf")]
fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

#[cfg(feature = "gguf")]
/// The RMS norm of a vector of `n` values that are all zero but one, `x`:
/// the value at its own index.
fn norm_of_one(x: f64, n: f64) -> f64 {
    x / (x * x / n + EPSILON).sqrt()
}

#[cfg(feature = "gguf")]
/// The value at its own index after the delta net's unit-length scaling, for
/// a vector of sixteen values that are all zero but it.
fn unit(x: f64) -> f64 {
    // The scaling is the RMS norm of the vector, times the root of the
    // count; for a vector of one value the two cancel and the value ends at
    // unit length.
    x / ((x * x / 16.0 + EPSILON / 16.0).sqrt() * 4.0)
}

#[cfg(feature = "gguf")]
/// The logits of the last position for `tokens` on their own.
fn score(graph: &PreparedGraph<'_>, tokens: &[u32]) -> Vec<f32> {
    Session::new(graph).prefill(tokens).unwrap()
}

#[test]
#[cfg(feature = "gguf")]
fn the_family_is_chosen_and_every_tensor_is_matched_before_any_byte_is_read() {
    let file = MiniFile::small();
    let graph = prepared(&file, 8);
    assert_eq!(graph.family(), FamilyId::Qwen35);
    assert_eq!(graph.primary(), "token_embd.weight");
    // Every tensor of the file is matched to the one operator its storage
    // takes: a Q6_K matrix, a dense F32 matrix or an F32 vector.
    for tensor in &file.view.tensors {
        let operator = graph
            .operator_for(&tensor.name)
            .expect("every tensor is matched");
        match (tensor.dtype, tensor.shape.len()) {
            (DType::Q6K, 2) => assert_eq!(operator, "q6k-q8k", "{}", tensor.name),
            (DType::F32, 2) => assert_eq!(operator, "dense-f32", "{}", tensor.name),
            (DType::F32, 1) => {
                assert_eq!(operator, "dense-f32-vector", "{}", tensor.name)
            }
            other => panic!("{} is stored as {other:?}", tensor.name),
        }
    }
    // Two delta net blocks and one attention block.
    assert_eq!(
        graph.executor().state_terms(8),
        FamilyTerms {
            // One attention block keeps a key and a value, each of the two
            // heads' 128 values.
            kv_bytes_per_token: 2 * 128 * 4,
            // Per delta net block: the sixteen heads' 16 by 16 state and the
            // three stored inputs of its 288 convolution channels.
            recurrent_bytes: 2 * (16 * 16 * 16 + 3 * 288) * 4,
            sliding_window_bytes: 0,
            engram_bytes: 0,
            nextn_bytes: 0,
        }
    );
    // The family's executor holds no state: a new request starts empty. It
    // holds the hidden vector, the two delta blocks' convolution inputs
    // (three per channel, 288 channels) and their recurrent states (sixteen
    // heads of 16 by 16).
    assert_eq!(
        Session::new(&graph).state_bytes(),
        (256 + 2 * 864 + 2 * 16 * 16 * 16) * 4
    );
    assert_eq!(Session::new(&graph).state_bytes(), 40704);
    // The file was read, once every check had passed.
    let stored: u64 = file.view.tensors.iter().map(|tensor| tensor.span).sum();
    assert!(file.held.bytes_read() >= stored);
    assert!(file.held.bytes_read() < stored + 64 * 1024);
}

#[test]
#[cfg(feature = "gguf")]
fn a_tensor_that_is_not_what_the_family_declares_is_refused_at_zero_bytes() {
    let model = MiniSpec::small();
    // A matrix with the right count of values in the wrong shape. Its rows
    // are still whole blocks of 256, so the container reader takes the file.
    let reshaped = MiniFile::build_edited(
        &model,
        &[],
        &[Edit::shape("blk.0.attn_gate.weight", &[1024, 64])],
    );
    // The container reader read the header when the view was made; the
    // counter stands there until a tensor body is read.
    let read = reshaped.held.bytes_read();
    let error = refusal(attempt(&reshaped, 8));
    assert!(matches!(
        &error,
        GraphError::Family(FamilyError::Tensor {
            family: FamilyId::Qwen35,
            tensor,
            dtype: DType::Q6K,
            shape,
            ..
        }) if tensor == "blk.0.attn_gate.weight" && shape.as_slice() == [1024, 64]
    ));
    assert_eq!(
        error.to_string(),
        "family qwen35 does not take the graph: tensor blk.0.attn_gate.weight is stored as Q6_K [1024x64], but the family requires a Q6_K matrix from the embedding length to the delta net's inner size"
    );
    assert_eq!(reshaped.held.bytes_read(), read);

    // A matrix of the right shape stored as F32. The dense F32 operator
    // takes it; the family does not.
    let dense = MiniFile::build_edited(
        &model,
        &[],
        &[Edit::dtype("blk.1.ssm_out.weight", DType::F32)],
    );
    let read = dense.held.bytes_read();
    let error = refusal(attempt(&dense, 8));
    assert!(matches!(
        &error,
        GraphError::Family(FamilyError::Tensor {
            family: FamilyId::Qwen35,
            tensor,
            dtype: DType::F32,
            shape,
            ..
        }) if tensor == "blk.1.ssm_out.weight" && shape.as_slice() == [256, 256]
    ));
    assert_eq!(dense.held.bytes_read(), read);

    // A vector declared as a matrix: the dense F32 operator takes the rank,
    // the family does not take the shape.
    let squared = MiniFile::build_edited(
        &model,
        &[],
        &[Edit::shape("blk.2.attn_q_norm.weight", &[4, 32])],
    );
    let read = squared.held.bytes_read();
    let error = refusal(attempt(&squared, 8));
    assert!(matches!(
        &error,
        GraphError::Family(FamilyError::Tensor { tensor, shape, .. })
            if tensor == "blk.2.attn_q_norm.weight" && shape.as_slice() == [4, 32]
    ));
    assert_eq!(squared.held.bytes_read(), read);

    // An embedding with fewer rows than the vocabulary of the plan.
    let small = MiniFile::small();
    let narrow = rustilio_engine::graph_state::GraphPlan {
        spec: ModelSpec {
            vocab: VOCAB - 1,
            ..spec()
        },
        ..plan_for(&small, 8)
    };
    let error = refusal(prepare(&Cpu, &small.held, &small.view, &narrow, &budget()));
    assert!(matches!(
        &error,
        GraphError::Family(FamilyError::Tensor {
            tensor,
            requires: "as many rows as the vocabulary of the plan",
            ..
        }) if tensor == "token_embd.weight"
    ));
}

#[test]
#[cfg(feature = "gguf")]
fn a_missing_tensor_and_a_missing_or_mistyped_key_are_refused_by_name() {
    // A plan of a whole file states the same terms for the same sizes, so
    // the refusal is the family's and not the plan's.
    let whole = MiniFile::small();
    let plan = plan_for(&whole, 8);

    let absent = MiniSpec::small().absent("blk.1.ssm_conv1d.weight");
    let file = MiniFile::build(&absent, &[]);
    let read = file.held.bytes_read();
    let error = refusal(prepare(&Cpu, &file.held, &file.view, &plan, &budget()));
    assert!(matches!(
        error,
        GraphError::Family(FamilyError::Missing {
            family: FamilyId::Qwen35,
            ref tensor,
        }) if tensor == "blk.1.ssm_conv1d.weight"
    ));
    assert_eq!(
        error.to_string(),
        "family qwen35 does not take the graph: tensor blk.1.ssm_conv1d.weight is not in the artifact view"
    );
    assert_eq!(file.held.bytes_read(), read);

    let headless = MiniFile::build(&MiniSpec::small().absent("output_norm.weight"), &[]);
    let read = headless.held.bytes_read();
    let error = refusal(prepare(
        &Cpu,
        &headless.held,
        &headless.view,
        &plan,
        &budget(),
    ));
    assert_eq!(headless.held.bytes_read(), read);
    assert!(matches!(
        &error,
        GraphError::Family(FamilyError::Missing { tensor, .. }) if tensor == "output_norm.weight"
    ));

    let thin = MiniFile::build(&MiniSpec::small().without("qwen35.ssm.group_count"), &[]);
    let read = thin.held.bytes_read();
    let error = refusal(prepare(&Cpu, &thin.held, &thin.view, &plan, &budget()));
    assert!(matches!(
        error,
        GraphError::Family(FamilyError::Metadata {
            family: FamilyId::Qwen35,
            ref key,
            found: "absent",
            requires: "a positive whole number",
        }) if key == "qwen35.ssm.group_count"
    ));
    assert_eq!(
        error.to_string(),
        "family qwen35 does not take the graph: metadata qwen35.ssm.group_count is absent, but the family requires a positive whole number"
    );
    assert_eq!(thin.held.bytes_read(), read);

    let text = MiniFile::build(
        &MiniSpec::small().mistyped("qwen35.attention.head_count"),
        &[],
    );
    let read = text.held.bytes_read();
    let error = refusal(prepare(&Cpu, &text.held, &text.view, &plan, &budget()));
    assert!(matches!(
        &error,
        GraphError::Family(FamilyError::Metadata {
            key,
            found: "text",
            ..
        }) if key == "qwen35.attention.head_count"
    ));
    assert_eq!(
        error.to_string(),
        "family qwen35 does not take the graph: metadata qwen35.attention.head_count is text, but the family requires a positive whole number"
    );
    assert_eq!(text.held.bytes_read(), read);
}

#[test]
#[cfg(feature = "gguf")]
fn a_request_past_the_admitted_capacity_is_refused_before_execution() {
    let file = MiniFile::small();
    let graph = prepared(&file, 4);
    let mut session = Session::new(&graph);
    let logits = session.prefill(&[1, 2, 3, 4]).unwrap();
    assert_eq!(logits.len(), VOCAB as usize);
    assert_eq!(session.held_tokens(), 4);
    assert_eq!(session.sampled_steps(), 1);
    // Four tokens hold four keys and four values of 128 values each.
    let fresh = Session::new(&graph).state_bytes();
    assert_eq!(
        session.state_bytes(),
        fresh + 4 * 2 * 128 * 4,
        "the state holds the key and the value of each held token"
    );

    // The fifth token is one past the four admitted. The session refuses it
    // before the family runs a step: no step is scored, and the state it
    // keeps is a fresh one, as after every error, with no token held.
    let error = session.step(5).unwrap_err();
    assert_eq!(
        error.to_string(),
        "request would hold more than the 4 admitted kv tokens"
    );
    assert_eq!(session.held_tokens(), 0);
    assert_eq!(session.sampled_steps(), 0);
    assert_eq!(session.state_bytes(), fresh);
    assert!(session.is_failed());
    assert!(session.last_logits().is_empty());
    // A session that failed refuses every later call before it runs.
    assert_eq!(
        session.step(1).unwrap_err().to_string(),
        "session is unusable after an earlier error"
    );

    // A prompt longer than the capacity is refused the same way.
    let mut session = Session::new(&graph);
    assert!(session.prefill(&[1, 2, 3, 4, 5]).is_err());
    assert_eq!(session.sampled_steps(), 0);
}

#[test]
#[cfg(feature = "gguf")]
fn the_logits_are_finite_and_of_the_vocabulary_length() {
    let file = MiniFile::small();
    let graph = prepared(&file, 8);
    for tokens in [&[0][..], &[7, 11][..], &[3, 4, 5, 6, 7][..]] {
        let logits = score(&graph, tokens);
        assert_eq!(logits.len(), VOCAB as usize);
        assert!(
            logits.iter().all(|logit| logit.is_finite()),
            "{tokens:?}: {logits:?}"
        );
        // The token of the largest logit is not fixed by this test; a
        // vocabulary of finite values has one.
        let best = rustilio_engine::greedy_id(&logits, VOCAB).unwrap();
        assert!(best < VOCAB);
    }
    // Greedy generation returns at most the number asked for: it stops at
    // the end-of-sequence token, which is not returned. Every token it does
    // return is a row of the embedding.
    let generated = Session::new(&graph).generate(&[9], 4).unwrap();
    assert!(!generated.is_empty() && generated.len() <= 4);
    assert!(generated.iter().all(|token| *token < VOCAB));
    let one = Session::new(&graph).generate(&[9], 1).unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(generated[0], one[0]);
}

#[test]
#[cfg(feature = "gguf")]
fn one_prefill_scores_the_same_logits_as_a_prefill_and_single_steps() {
    let file = MiniFile::small();
    let graph = prepared(&file, 16);
    let whole = score(&graph, &[2, 7, 1, 12, 5]);

    let mut stepped = Session::new(&graph);
    let mut logits = stepped.prefill(&[2]).unwrap();
    for token in [7, 1, 12, 5] {
        logits = stepped.step(token).unwrap();
    }
    assert_eq!(logits, whole);

    // A third split of the same list.
    let mut split = Session::new(&graph);
    let mut logits = split.prefill(&[2, 7, 1]).unwrap();
    for token in [12, 5] {
        logits = split.step(token).unwrap();
    }
    assert_eq!(logits, whole);
    assert_eq!(split.held_tokens(), 5);
    // One scoring call for each of the three parts.
    assert_eq!(split.sampled_steps(), 3);
}

#[test]
#[cfg(feature = "gguf")]
fn two_interleaved_sessions_keep_their_own_state() {
    let file = MiniFile::small();
    let graph = prepared(&file, 16);
    let expected_a = score(&graph, &[1, 2, 3]);
    let expected_b = score(&graph, &[9, 8, 7]);
    assert_ne!(expected_a, expected_b);

    let mut a = Session::new(&graph);
    let mut b = Session::new(&graph);
    let fresh = a.state_bytes();
    a.prefill(&[1]).unwrap();
    let mid_b = b.prefill(&[9, 8]).unwrap();
    let mid_a = a.step(2).unwrap();
    // The two requests are not at the same token, and their logits differ.
    assert_ne!(mid_a, mid_b);
    let logits_b = b.step(7).unwrap();
    let logits_a = a.step(3).unwrap();
    assert_eq!(logits_a, expected_a);
    assert_eq!(logits_b, expected_b);
    assert_eq!(a.held_tokens(), 3);
    assert_eq!(b.held_tokens(), 3);
    // The state grew by the key and the value of three tokens: two vectors
    // of 128 values each, four bytes per value. Only the attention block
    // holds tokens; the delta blocks' state does not grow with the length.
    assert_eq!(a.state_bytes(), fresh + 3 * 2 * 128 * 4);
    assert_eq!(b.state_bytes(), fresh + 3 * 2 * 128 * 4);
    assert_ne!(a.last_logits(), b.last_logits());
    // The graph the two sessions share did not change.
    assert_eq!(score(&graph, &[1, 2, 3]), expected_a);
}

#[test]
#[cfg(feature = "gguf")]
fn a_hand_placed_delta_block_carries_its_state_from_one_token_to_the_next() {
    // One delta net block, every weight zero but these. Token 0 reaches
    // query 0, key 0 and value 0 of the block; token 1 reaches the query, the
    // key and twice the value. The gate of both tokens reaches entry 0, the
    // decay is the stored -1, so the state halves, and the value projection
    // takes entry 0 to hidden entry 5.
    let model = MiniSpec::small().with_trunk(&[BlockKind::Ssm]).plain();
    let qkv = "blk.0.attn_qkv.weight";
    let file = MiniFile::build(
        &model,
        &[
            Placed::new(qkv, 0, 0, SIXTEENTH),
            Placed::new(qkv, 16, 0, SIXTEENTH),
            Placed::new(qkv, 32, 0, SIXTEENTH),
            Placed::new(qkv, 0, 1, SIXTEENTH),
            Placed::new(qkv, 16, 1, SIXTEENTH),
            Placed::new(qkv, 32, 1, 2.0 * SIXTEENTH),
            Placed::new("blk.0.attn_gate.weight", 0, 0, SIXTEENTH),
            Placed::new("blk.0.attn_gate.weight", 0, 1, SIXTEENTH),
            Placed::new("blk.0.ssm_out.weight", 5, 0, 1.0),
        ],
    );
    let graph = prepared(&file, 8);

    // The hidden state of a token is its embedding row, one value of one, so
    // the normalized value at that index is `rho`.
    let rho = 1.0 / (1.0 / 256.0 + EPSILON).sqrt();
    // The convolution passes its input, and the activation follows.
    let value_0 = silu(rho / 16.0);
    let value_1 = silu(rho / 8.0);
    // The beta is sigmoid(0) = 1/2 and the decay is e^(-log 2) = 1/2.
    let key = unit(value_0);
    let query = key;
    // Token 0: the empty state takes half the value through the key.
    let state = key * 0.5 * value_0;
    let out_0 = state * query / 4.0;
    let core_0 = norm_of_one(out_0, 16.0) * silu(rho / 16.0);
    // Token 1: the state halves, then takes half the difference between the
    // new value and what the key reads.
    let decayed = state * 0.5;
    let difference = 0.5 * (value_1 - decayed * key);
    let updated = decayed + key * difference;
    let out_1 = updated * key / 4.0;
    let core_1 = norm_of_one(out_1, 16.0) * silu(rho / 16.0);

    // The tied output rounds its input to 8-bit steps before it reads the
    // embedding rows, so each logit is known to within half a step of the
    // largest value of its block: the larger of the two, over 254.
    let first = score(&graph, &[0]);
    let scale_0 = 1.0 / ((1.0 + core_0 * core_0) / 256.0 + EPSILON).sqrt();
    let largest_0 = scale_0 * core_0.max(1.0);
    assert!(near(first[0], scale_0, largest_0), "{first:?}");
    assert!(near(first[5], core_0 * scale_0, largest_0), "{first:?}");
    assert!(near(first[1], 0.0, largest_0), "{first:?}");

    let second = score(&graph, &[0, 1]);
    let scale_1 = 1.0 / ((1.0 + core_1 * core_1) / 256.0 + EPSILON).sqrt();
    let largest_1 = scale_1 * core_1.max(1.0);
    assert!(near(second[1], scale_1, largest_1), "{second:?}");
    assert!(near(second[5], core_1 * scale_1, largest_1), "{second:?}");
    // The hidden state of token 0 is gone: entry 0 no longer scores.
    assert!(near(second[0], 0.0, largest_1), "{second:?}");
    // The second token changed the logits of the first position.
    assert_ne!(first, second);
    assert!(core_1 > core_0, "the state carries the first token");
}

#[test]
#[cfg(feature = "gguf")]
fn a_hand_placed_attention_block_attends_to_the_earlier_token() {
    // One attention block, every weight zero but these. Token 0 reaches
    // key 0 and value 0; token 1 reaches query 0 and gate 0 of the first
    // head. The output of the first head's entry 0 goes to hidden entry 5.
    // The query projection holds each head's query then its gate; the key
    // and the value are their own projections, as the reference reads them.
    let model = MiniSpec::small()
        .with_trunk(&[BlockKind::Attention])
        .plain();
    let file = MiniFile::build(
        &model,
        &[
            Placed::new("blk.0.attn_k.weight", 0, 0, SIXTEENTH),
            Placed::new("blk.0.attn_v.weight", 0, 0, SIXTEENTH),
            Placed::new("blk.0.attn_q.weight", 0, 1, SIXTEENTH),
            Placed::new("blk.0.attn_q.weight", 128, 1, SIXTEENTH),
            Placed::new("blk.0.attn_output.weight", 5, 0, 1.0),
        ],
    );
    let graph = prepared(&file, 8);

    let rho = 1.0 / (1.0 / 256.0 + EPSILON).sqrt();
    // The value is stored as it is projected. The query and the key only
    // decide the weight of the one held token, and with one token that
    // weight is one whatever the rotation makes of them.
    let value = rho / 16.0;
    let attended = value * sigmoid(rho / 16.0);

    // The first token attends to itself alone, with the weight one, and its
    // gate is zero: the sigmoid of zero is one half.
    let alone_value = value * 0.5;
    let alone = score(&graph, &[0]);
    let alone_scale = 1.0 / ((1.0 + alone_value * alone_value) / 256.0 + EPSILON).sqrt();
    assert!(near(alone[0], alone_scale, alone_scale), "{alone:?}");
    assert!(
        near(alone[5], alone_value * alone_scale, alone_scale),
        "{alone:?}"
    );

    let logits = score(&graph, &[0, 1]);
    let scale = 1.0 / ((1.0 + attended * attended) / 256.0 + EPSILON).sqrt();
    assert!(near(logits[1], scale, scale), "{logits:?}");
    assert!(
        near(logits[5], attended * scale, scale * attended.max(1.0)),
        "{logits:?}"
    );
    assert!(near(logits[0], 0.0, scale), "{logits:?}");
}

#[test]
#[cfg(feature = "gguf")]
fn the_feed_forward_block_adds_a_gated_product() {
    // One block whose mixer is zero: hidden entry 0 reaches feed-forward
    // entry 0 through the gate and the up projection, and that entry goes
    // to hidden entry 5 through the down projection.
    let model = MiniSpec::small().with_trunk(&[BlockKind::Ssm]).plain();
    let file = MiniFile::build(
        &model,
        &[
            Placed::new("blk.0.ffn_gate.weight", 0, 0, SIXTEENTH),
            Placed::new("blk.0.ffn_up.weight", 0, 0, SIXTEENTH),
            Placed::new("blk.0.ffn_down.weight", 5, 0, 1.0),
        ],
    );
    let graph = prepared(&file, 8);
    let rho = 1.0 / (1.0 / 256.0 + EPSILON).sqrt();
    let product = silu(rho / 16.0) * (rho / 16.0);
    let logits = score(&graph, &[0]);
    let scale = 1.0 / ((1.0 + product * product) / 256.0 + EPSILON).sqrt();
    assert!(near(logits[0], scale, scale), "{logits:?}");
    assert!(near(logits[5], product * scale, scale), "{logits:?}");
    assert!(near(logits[1], 0.0, scale), "{logits:?}");
}

#[test]
#[cfg(feature = "gguf")]
fn a_model_of_zero_weights_scores_the_embedding_alone() {
    // With every matrix zero the trunk changes nothing: each token scores
    // its own embedding row through the final norm.
    let file = MiniFile::build(&MiniSpec::small().plain(), &[]);
    let graph = prepared(&file, 8);
    let expected = 1.0 / (1.0 / 256.0 + EPSILON).sqrt();
    for token in [0_u32, 7, 31] {
        let logits = score(&graph, &[token]);
        for (index, &logit) in logits.iter().enumerate() {
            let wanted = f64::from(u32::from(index as u32 == token));
            assert!(
                near(logit, wanted * expected, expected),
                "token {token}, entry {index}: {logit}"
            );
        }
    }
}

#[test]
#[cfg(not(feature = "gguf"))]
fn without_the_q6_k_kernel_the_quantized_tensors_are_refused_at_zero_bytes() {
    let file = MiniFile::small();
    let read = file.held.bytes_read();
    let error = refusal(attempt(&file, 8));
    assert!(matches!(
        error,
        GraphError::Match(MatchError::Kernel {
            ref tensor,
            operator: "q6k-q8k",
            kernel: Kernel::Q6KQ8KMatvec,
            backend: BackendKind::Cpu,
        }) if tensor == "blk.0.attn_gate.weight"
    ));
    assert_eq!(file.held.bytes_read(), read);
}

#[test]
#[cfg(feature = "gguf")]
#[ignore = "live-lane LQ-003: reads the held model file named by RUSTILIO_Q35_MODEL"]
fn the_held_file_prepares_and_scores_through_a_session() {
    let Some(path) = std::env::var_os("RUSTILIO_Q35_MODEL") else {
        panic!("RUSTILIO_Q35_MODEL is not set");
    };
    let held = rustilio_engine::artifact::HeldArtifact::open(&path).unwrap();
    let view = rustilio_engine::artifact::ArtifactAdapter::read(
        &rustilio_engine::artifact::gguf::GgufAdapter,
        &held,
    )
    .unwrap();
    for (key, value) in &view.metadata {
        if !key.starts_with("tokenizer.") {
            println!("META {key} = {value:?}");
        }
    }
    for tensor in &view.tensors {
        let block = tensor
            .name
            .strip_prefix("blk.")
            .and_then(|rest| rest.split('.').next());
        // Outside the trunk, and the first block of each kind and the head.
        let kind = match block {
            Some("0") | Some("3") | Some("24") => true,
            Some(_) => false,
            None => !tensor.name.starts_with("blk."),
        };
        if kind {
            println!(
                "TENSOR {} {:?} {:?}",
                tensor.name, tensor.dtype, tensor.shape
            );
        }
    }
    println!("TENSORS {}", view.tensors.len());

    let vocab = u32::try_from(
        view.tensor("token_embd.weight")
            .expect("the embedding")
            .shape[1],
    )
    .unwrap();
    let plan = qwen35::plan(
        &view,
        ModelSpec {
            vocab,
            eos: 0,
            max_context: 262_144,
        },
        "token_embd.weight",
        16,
        Term::known(0),
        Term::known(0),
    )
    .unwrap();
    println!("STATE {:?}", plan.state);
    let budget = Budget {
        tier: Tier::Ram,
        usable_bytes: 8_u64 << 30,
        step_tokens: 16,
    };
    let graph = prepare(&Cpu, &held, &view, &plan, &budget).unwrap();
    let mut session = Session::new(&graph);
    let fresh = session.state_bytes();
    let started = std::time::Instant::now();
    let logits = session.prefill(&[0, 1, 2, 3]).unwrap();
    println!("PREFILL {:?}", started.elapsed());
    let mut best: Vec<(f32, u32)> = logits
        .iter()
        .enumerate()
        .map(|(index, &logit)| (logit, index as u32))
        .collect();
    best.sort_by(|left, right| right.0.total_cmp(&left.0));
    println!("TOP {:?}", &best[..5]);
    assert_eq!(logits.len(), vocab as usize);
    assert!(logits.iter().all(|logit| logit.is_finite()));
    // The trunk holds a full attention block at every fourth place: 3, 7, 11,
    // 15, 19 and 23, six of the twenty-four. Each keeps a key and a value of
    // every token it has read, for each of its two key heads: two vectors of
    // 512 values per block, which is the plan's figure for one token.
    let per_token = plan.state.kv_bytes_per_token;
    assert_eq!(per_token, 6 * 2 * 2 * 256 * 4);
    assert_eq!(session.state_bytes(), fresh + 4 * per_token);
    let started = std::time::Instant::now();
    let next = session.step(4).unwrap();
    println!("STEP {:?}", started.elapsed());
    assert!(next.iter().all(|logit| logit.is_finite()));
    assert_eq!(session.state_bytes(), fresh + 5 * per_token);
}
