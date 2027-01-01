// spec: product-core-06, product-core-07
//! P1.2a ownership, operator matching and admission fixtures.

#![cfg(unix)]

#[path = "support/graph_fixtures.rs"]
mod fixtures;

use fixtures::{
    BIGRAM, EOS, F32_OP, Q6K_OP, VOCAB, budget, f32_bytes, graph_file, model_terms, plan,
    prepare_toy, q6k_block, toy_file,
};
use rustilio_engine::artifact::DType;
use rustilio_engine::graph_state::{
    AdmissionError, BackendKind, Budget, GraphError, GraphPlan, Kernel, MatchError,
    OperatorCapability, Session, ShapeConstraint, StatePlan, Term, Tier, prepare,
};
use rustilio_engine::{Backend, Cpu, Matrix, Token, greedy_id};

/// The error of a refused prepare. The prepared graph is not printable, so
/// the test reads the error without formatting the success value.
fn refusal<T>(result: Result<T, GraphError>) -> GraphError {
    result.err().expect("prepare must be refused")
}

#[test]
fn two_interleaved_sessions_keep_their_own_outputs() {
    let cpu = Cpu;
    let file = toy_file();
    let graph = prepare_toy(&cpu, &file);

    let solo_a = Session::new(&graph).generate(&[0], 8).unwrap();
    let solo_b = Session::new(&graph).generate(&[1], 8).unwrap();
    assert_eq!(solo_a, vec![1, 2]);
    assert_eq!(solo_b, vec![2]);

    let mut a = Session::new(&graph);
    let mut b = Session::new(&graph);
    let mut logits_a = a.prefill(&[0]).unwrap();
    let mut logits_b = b.prefill(&[1]).unwrap();
    let mut got_a: Vec<Token> = Vec::new();
    let mut got_b: Vec<Token> = Vec::new();
    for _ in 0..8 {
        let next_a = greedy_id(&logits_a, VOCAB).unwrap();
        if next_a != EOS {
            got_a.push(next_a);
            logits_a = a.step(next_a).unwrap();
        }
        let next_b = greedy_id(&logits_b, VOCAB).unwrap();
        if next_b != EOS {
            got_b.push(next_b);
            logits_b = b.step(next_b).unwrap();
        }
    }
    assert_eq!(got_a, solo_a);
    assert_eq!(got_b, solo_b);
    assert_ne!(a.held_tokens(), b.held_tokens());
}

#[test]
fn an_errored_session_is_unusable_and_perturbs_nothing() {
    let cpu = Cpu;
    let file = toy_file();
    let graph = prepare_toy(&cpu, &file);
    let digest = graph.weights_digest();

    let mut other = Session::new(&graph);
    let before = other.generate(&[1], 8).unwrap();

    let mut bad = Session::new(&graph);
    bad.prefill(&[0]).unwrap();
    let error = bad.step(99).unwrap_err();
    assert!(error.to_string().contains("outside the graph vocabulary"));
    assert!(bad.is_failed());
    assert_eq!(bad.held_tokens(), 0);
    assert!(bad.step(1).is_err());

    assert_eq!(graph.weights_digest(), digest);
    let after = Session::new(&graph).generate(&[1], 8).unwrap();
    assert_eq!(before, after);
}

#[test]
fn a_request_beyond_the_admitted_state_is_refused_before_execution() {
    let cpu = Cpu;
    let file = toy_file();
    let tight = GraphPlan {
        state: model_terms(StatePlan::declared(2, 8, 4, 16, Term::known(0), 32)),
        ..plan(&[F32_OP])
    };
    let graph = prepare(&cpu, &file.held, &file.view, &tight, &budget()).unwrap();
    // weights + kv (2 tokens) + recurrent + scratch + read-ahead + output
    assert_eq!(graph.occupancy().total_bytes, 64 + 2 * 8 + 4 + 16 + 32);
    assert!(file.held.bytes_read() > 0);

    let mut refused = Session::new(&graph);
    let error = refused.prefill(&[0, 1, 2]).unwrap_err();
    assert!(error.to_string().contains("admitted kv tokens"));
    assert!(refused.last_logits().is_empty());
    assert!(refused.is_failed());

    let mut other = Session::new(&graph);
    other.prefill(&[0]).unwrap();
    other.step(1).unwrap();
    assert!(other.prefill(&[0, 1]).is_ok());
    assert_eq!(other.sampled_steps(), 3);
}

#[test]
fn each_tensor_dispatches_only_to_an_operator_covering_its_dtype() {
    let cpu = Cpu;
    let tensors = vec![
        ("bigram", DType::F32, vec![4, 4], f32_bytes(&BIGRAM)),
        ("block", DType::Q6K, vec![256, 1], q6k_block()),
    ];
    let file = graph_file(tensors);
    if !cfg!(feature = "gguf") {
        // Without the Q6_K kernel the quantized block is refused when the graph
        // is prepared, before any weight byte is read.
        let error = refusal(prepare(
            &cpu,
            &file.held,
            &file.view,
            &plan(&[F32_OP, Q6K_OP]),
            &budget(),
        ));
        assert!(matches!(
            &error,
            GraphError::Match(MatchError::Kernel {
                operator: "q6k-q8k",
                ..
            })
        ));
        assert!(error.to_string().contains("backend of kind cpu"));
        assert_eq!(file.held.bytes_read(), 0);
        return;
    }
    let graph = prepare(
        &cpu,
        &file.held,
        &file.view,
        &plan(&[F32_OP, Q6K_OP]),
        &budget(),
    )
    .unwrap();
    assert_eq!(graph.operator_for("bigram"), Some("dense-f32"));
    assert_eq!(graph.operator_for("block"), Some("q6k-q8k"));

    let mut one_hot = [0.0f32; 4];
    one_hot[0] = 1.0;
    let dense = graph.project("bigram", &one_hot).unwrap();
    assert_eq!(dense, vec![0.0, 3.0, 0.0, 0.0]);

    let ones = vec![1.0f32; 256];
    let values = graph.project("block", &ones).unwrap();
    assert_eq!(values.len(), 1);
    assert!((values[0] + 8192.0).abs() < 1.0, "got {}", values[0]);
}

#[test]
fn a_matrix_that_is_not_square_projects_by_its_stored_rows_in_each_direction() {
    // A tensor's shape is in container order, fastest dimension first: the
    // first count is the length of a stored row, which is the input the
    // projection takes, and the second is the number of stored rows, one per
    // output value. The square matrices of the other tests cannot tell the
    // two counts apart, so both directions are checked here.
    //
    // Two inputs, three outputs: the rows are (1, 0), (0, 1) and (1, 1).
    let wide = [1.0f32, 0.0, 0.0, 1.0, 1.0, 1.0];
    // Three inputs, two outputs: the rows are (1, 0, 0) and (0, 0, 1).
    let narrow = [1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0];
    let cpu = Cpu;
    let file = graph_file(vec![
        ("bigram", DType::F32, vec![4, 4], f32_bytes(&BIGRAM)),
        ("wide", DType::F32, vec![2, 3], f32_bytes(&wide)),
        ("narrow", DType::F32, vec![3, 2], f32_bytes(&narrow)),
    ]);
    let graph = prepare(&cpu, &file.held, &file.view, &plan(&[F32_OP]), &budget()).unwrap();

    // Each projection takes as many inputs as a stored row holds and
    // returns one value per stored row.
    assert_eq!(
        graph.project("wide", &[4.0, 9.0]).unwrap(),
        vec![4.0, 9.0, 13.0]
    );
    assert_eq!(
        graph.project("narrow", &[5.0, 7.0, 2.0]).unwrap(),
        vec![5.0, 2.0]
    );

    // An input of the other count is refused, not padded or cut: reading the
    // two counts the other way round would accept exactly these.
    assert!(graph.project("wide", &[1.0, 1.0, 1.0]).is_err());
    assert!(graph.project("narrow", &[1.0, 1.0]).is_err());
}

#[test]
fn an_uncovered_tensor_is_refused_naming_tensor_operators_and_fact() {
    let cpu = Cpu;
    let file = graph_file(vec![
        ("bigram", DType::F32, vec![4, 4], f32_bytes(&BIGRAM)),
        ("half", DType::F16, vec![4, 4], vec![0u8; 32]),
    ]);
    let error = refusal(prepare(
        &cpu,
        &file.held,
        &file.view,
        &plan(&[F32_OP]),
        &budget(),
    ));
    let GraphError::Match(MatchError::Dtype {
        tensor,
        dtype,
        operators,
    }) = &error
    else {
        panic!("unexpected error: {error}");
    };
    assert_eq!(tensor.as_str(), "half");
    assert_eq!(*dtype, DType::F16);
    assert_eq!(operators.as_slice(), &[F32_OP.name]);
    assert!(error.to_string().contains("half"));
    assert!(error.to_string().contains("dense-f32"));
    assert!(error.to_string().contains("F16"));
}

/// A backend that answers `Host`: the default every existing implementor has.
struct HostBackend;
impl Backend for HostBackend {
    fn matvec(&self, _weights: Matrix<'_>, _input: &[f32]) -> rustilio_engine::Result<Vec<f32>> {
        unreachable!("a refused match must not execute")
    }
}

#[test]
fn a_tensor_with_no_operator_for_the_backend_is_refused() {
    let file = toy_file();
    let host = GraphPlan {
        backend: BackendKind::Host,
        ..plan(&[F32_OP])
    };
    let error = refusal(prepare(
        &HostBackend,
        &file.held,
        &file.view,
        &host,
        &budget(),
    ));
    assert!(matches!(
        &error,
        GraphError::Match(MatchError::Backend {
            backend: BackendKind::Host,
            ..
        })
    ));
    assert!(error.to_string().contains("backend host"));
    assert_eq!(file.held.bytes_read(), 0);
}

#[test]
fn a_backend_of_another_kind_than_the_plan_is_refused() {
    let cpu = Cpu;
    let file = toy_file();
    let device = GraphPlan {
        backend: BackendKind::Device,
        ..plan(&[F32_OP])
    };
    let error = refusal(prepare(&cpu, &file.held, &file.view, &device, &budget()));
    let GraphError::Match(MatchError::PlanKind {
        tensor,
        declared,
        found,
        ..
    }) = &error
    else {
        panic!("unexpected error: {error}")
    };
    assert_eq!(tensor.as_str(), "bigram");
    assert_eq!(*declared, BackendKind::Device);
    assert_eq!(*found, BackendKind::Cpu);
    assert!(error.to_string().contains("declares backend kind device"));
    assert!(error.to_string().contains("backend is of kind cpu"));
    assert!(error.to_string().contains("dense-f32"));
    assert_eq!(file.held.bytes_read(), 0);

    // A host backend under the same plan: both kinds are named again.
    let error = refusal(prepare(
        &HostBackend,
        &file.held,
        &file.view,
        &device,
        &budget(),
    ));
    assert!(matches!(
        &error,
        GraphError::Match(MatchError::PlanKind {
            declared: BackendKind::Device,
            found: BackendKind::Host,
            ..
        })
    ));
    assert_eq!(file.held.bytes_read(), 0);
}

/// A backend that is really the other kind, in the direction that hid a defect:
/// a device backend that inherited the trait's `Host` default matched a host
/// plan, prepared, and ran, so every row that reads `kind` called device work
/// host work.
struct DeviceBackend;
impl Backend for DeviceBackend {
    fn matvec(&self, _weights: Matrix<'_>, _input: &[f32]) -> rustilio_engine::Result<Vec<f32>> {
        unreachable!("a refused match must not execute")
    }
    fn kind(&self) -> BackendKind {
        BackendKind::Device
    }
}

/// Matching is symmetric and the refusal is typed both ways: a plan never
/// accepts a backend of another kind, and the error names the declared kind and
/// the found one. Neither direction re-matches the tensor against the other
/// kind's declarations to make it fit.
#[test]
fn a_device_backend_under_a_host_plan_and_a_host_backend_under_a_device_plan_are_refused() {
    let file = toy_file();
    let host = GraphPlan {
        backend: BackendKind::Host,
        ..plan(&[F32_OP])
    };
    let error = refusal(prepare(
        &DeviceBackend,
        &file.held,
        &file.view,
        &host,
        &budget(),
    ));
    let GraphError::Match(MatchError::PlanKind {
        tensor,
        declared,
        found,
        ..
    }) = &error
    else {
        panic!("unexpected error: {error}")
    };
    assert_eq!(tensor.as_str(), "bigram");
    assert_eq!(*declared, BackendKind::Host);
    assert_eq!(*found, BackendKind::Device);
    assert!(error.to_string().contains("declares backend kind host"));
    assert!(error.to_string().contains("backend is of kind device"));
    assert_eq!(file.held.bytes_read(), 0);

    // The reverse direction, and a device plan is not satisfied by a host one.
    let device = GraphPlan {
        backend: BackendKind::Device,
        ..plan(&[F32_OP])
    };
    let error = refusal(prepare(
        &HostBackend,
        &file.held,
        &file.view,
        &device,
        &budget(),
    ));
    assert!(matches!(
        &error,
        GraphError::Match(MatchError::PlanKind {
            declared: BackendKind::Device,
            found: BackendKind::Host,
            ..
        })
    ));
    assert_eq!(file.held.bytes_read(), 0);
}

/// A device-declared Q6_K operator, for a backend that reports the device kind.
const DEVICE_Q6K_OP: OperatorCapability = OperatorCapability {
    name: "q6k-q8k",
    layouts: &[DType::Q6K],
    shapes: ShapeConstraint::Rank(2),
    backend: BackendKind::Device,
    kernel: Kernel::Q6KQ8KMatvec,
};

/// A device backend that claims the Q6_K kernel. Reporting the device kind does
/// not by itself earn the kernel: the graph is declared per backend kind, and a
/// backend that is not the kind the kernel is declared for is refused by kernel
/// name before any weight byte is read. Publishing a kernel is not the same fact
/// as being matched to one.
struct DeviceKernelBackend;
impl Backend for DeviceKernelBackend {
    fn matvec(&self, _weights: Matrix<'_>, _input: &[f32]) -> rustilio_engine::Result<Vec<f32>> {
        unreachable!("a refused match must not execute")
    }
    fn kind(&self) -> BackendKind {
        BackendKind::Device
    }
    fn supports_q6k_q8k(&self) -> bool {
        true
    }
}

#[test]
fn a_device_backend_is_refused_the_kernel_the_graph_declares_per_kind() {
    let file = graph_file(vec![("block", DType::Q6K, vec![256, 1], q6k_block())]);
    let plan = GraphPlan {
        primary: "block".to_owned(),
        backend: BackendKind::Device,
        ..plan(&[DEVICE_Q6K_OP])
    };
    let error = refusal(prepare(
        &DeviceKernelBackend,
        &file.held,
        &file.view,
        &plan,
        &budget(),
    ));
    let GraphError::Match(MatchError::Kernel {
        kernel, backend, ..
    }) = &error
    else {
        panic!("unexpected error: {error}")
    };
    assert_eq!(*kernel, Kernel::Q6KQ8KMatvec);
    assert_eq!(*backend, BackendKind::Device);
    assert!(error.to_string().contains("q6k-q8k-matvec"));
    assert!(error.to_string().contains("kind device does not provide"));
    assert_eq!(file.held.bytes_read(), 0);
}

#[test]
fn a_tensor_outside_every_operator_shape_is_refused() {
    let cpu = Cpu;
    let file = toy_file();
    const TALL: OperatorCapability = OperatorCapability {
        name: "tall-f32",
        shapes: ShapeConstraint::Exact(&[8, 2]),
        ..F32_OP
    };
    let error = refusal(prepare(
        &cpu,
        &file.held,
        &file.view,
        &plan(&[TALL]),
        &budget(),
    ));
    let GraphError::Match(MatchError::Shape { tensor, shape, .. }) = &error else {
        panic!("unexpected error: {error}")
    };
    assert_eq!(tensor.as_str(), "bigram");
    assert_eq!(shape.as_slice(), &[4, 4]);
    assert!(error.to_string().contains("shape [4x4]"));
    assert!(error.to_string().contains("tall-f32"));
    assert_eq!(file.held.bytes_read(), 0);
}

#[test]
fn an_over_budget_load_is_refused_before_reading_any_tensor_byte() {
    let cpu = Cpu;
    let file = toy_file();
    let tight = Budget {
        tier: Tier::Ram,
        usable_bytes: 100,
        step_tokens: 16,
    };
    let error = refusal(prepare(
        &cpu,
        &file.held,
        &file.view,
        &plan(&[F32_OP]),
        &tight,
    ));
    let GraphError::Admission(AdmissionError::OverBudget {
        limiting,
        demand_bytes,
        ..
    }) = &error
    else {
        panic!("unexpected error: {error}");
    };
    assert_eq!(*limiting, "weights");
    // weights + kv + recurrent + scratch + read-ahead + output
    let (kv, recurrent, scratch, read_ahead, output) = (64, 4, 16, 0, 32);
    assert_eq!(
        *demand_bytes,
        64 + kv + recurrent + scratch + read_ahead + output
    );
    assert_eq!(file.held.bytes_read(), 0);
}

#[test]
fn an_unknown_demand_term_is_refused_before_reading_any_tensor_byte() {
    let cpu = Cpu;
    let file = toy_file();
    let mut state = model_terms(StatePlan::declared(8, 8, 4, 16, Term::known(0), 32));
    state.read_ahead = Term::Unknown("read-ahead window not declared");
    let unknown = GraphPlan {
        state,
        ..plan(&[F32_OP])
    };
    let error = refusal(prepare(&cpu, &file.held, &file.view, &unknown, &budget()));
    match error {
        GraphError::Admission(AdmissionError::UnknownTerm { term, .. }) => {
            assert_eq!(term, "read_ahead");
        }
        other => panic!("unexpected error: {other}"),
    }
    assert_eq!(file.held.bytes_read(), 0);
}

#[test]
fn an_unknown_term_is_refused_even_when_the_load_is_also_over_budget() {
    let cpu = Cpu;
    let file = toy_file();
    let mut state = model_terms(StatePlan::declared(8, 8, 4, 16, Term::known(0), 32));
    state.engram = Term::Unknown("engram tables not declared");
    let unknown = GraphPlan {
        state,
        ..plan(&[F32_OP])
    };
    // The declared demand alone, 180 B, already exceeds this budget.
    let tight = Budget {
        tier: Tier::Ram,
        usable_bytes: 100,
        step_tokens: 16,
    };
    let error = refusal(prepare(&cpu, &file.held, &file.view, &unknown, &tight));
    match error {
        GraphError::Admission(AdmissionError::UnknownTerm { term, .. }) => {
            assert_eq!(term, "engram");
        }
        other => panic!("unexpected error: {other}"),
    }
    assert_eq!(file.held.bytes_read(), 0);
}

#[test]
fn a_plan_that_leaves_a_model_term_undeclared_is_refused() {
    let cpu = Cpu;
    let file = toy_file();
    // `StatePlan::declared` states no sliding-window, engram, nextn or safety
    // term. None of them may be read as zero.
    let undeclared = GraphPlan {
        state: StatePlan::declared(8, 8, 4, 16, Term::known(0), 32),
        ..plan(&[F32_OP])
    };
    let error = refusal(prepare(
        &cpu,
        &file.held,
        &file.view,
        &undeclared,
        &budget(),
    ));
    match error {
        GraphError::Admission(AdmissionError::UnknownTerm { term, .. }) => {
            assert_eq!(term, "sliding_window");
        }
        other => panic!("unexpected error: {other}"),
    }
    assert_eq!(file.held.bytes_read(), 0);
}

#[test]
fn an_operator_bound_to_a_kernel_for_another_dtype_covers_nothing() {
    let cpu = Cpu;
    let file = graph_file(vec![("block", DType::Q6K, vec![256, 1], q6k_block())]);
    // The declaration names Q6_K but binds the kernel that consumes F32.
    const MIXED_UP: OperatorCapability = OperatorCapability {
        name: "mixed-up",
        layouts: &[DType::Q6K],
        shapes: ShapeConstraint::Rank(2),
        backend: BackendKind::Cpu,
        kernel: rustilio_engine::graph_state::capability::Kernel::F32Matvec,
    };
    let mixed = GraphPlan {
        primary: "block".to_owned(),
        ..plan(&[MIXED_UP])
    };
    let error = refusal(prepare(&cpu, &file.held, &file.view, &mixed, &budget()));
    let GraphError::Match(MatchError::Dtype { operators, .. }) = &error else {
        panic!("unexpected error: {error}")
    };
    assert_eq!(operators.as_slice(), &["mixed-up"]);
    assert_eq!(file.held.bytes_read(), 0);
}

#[test]
fn generation_stops_once_the_last_token_is_known() {
    let cpu = Cpu;
    let file = toy_file();
    let tight = GraphPlan {
        state: model_terms(StatePlan::declared(2, 8, 4, 16, Term::known(0), 32)),
        ..plan(&[F32_OP])
    };
    let graph = prepare(&cpu, &file.held, &file.view, &tight, &budget()).unwrap();
    // One prompt token fills the first of two places, and one new token is
    // asked for. Its logits are known after the prompt; no further step runs.
    assert_eq!(Session::new(&graph).generate(&[0], 1).unwrap(), vec![1]);

    // Two new tokens still fit: the last one is known after its step. The
    // toy stream ends there; the same graph with the full state gives [1, 2].
    assert_eq!(Session::new(&graph).generate(&[0], 2).unwrap(), vec![1, 2]);

    // A third new token needs a step that holds three tokens, and the state
    // admits two.
    let mut refused = Session::new(&graph);
    let error = refused.generate(&[0], 3).unwrap_err();
    assert!(error.to_string().contains("admitted kv tokens"));
    assert!(refused.is_failed());
}

#[test]
fn a_token_with_no_column_in_the_primary_tensor_is_refused() {
    let cpu = Cpu;
    // Four tokens in the vocabulary, two columns in the projection. A token
    // is never scored as an all-zero input. The shape is in container order:
    // two columns per stored row, then one row per token.
    let file = graph_file(vec![(
        "bigram",
        DType::F32,
        vec![2, 4],
        f32_bytes(&[0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0]),
    )]);
    let graph = prepare_toy(&cpu, &file);
    let mut session = Session::new(&graph);
    let error = session.generate(&[2], 1).unwrap_err();
    assert!(matches!(&error, GraphError::Plan(_)));
    assert!(error.to_string().contains("token 2 has no column"));
    assert!(session.is_failed());
    // A token with a column is still scored: the one peak is token 1.
    assert_eq!(Session::new(&graph).generate(&[1], 1).unwrap(), vec![1]);
}

#[test]
fn a_session_buffer_past_an_admitted_term_is_refused() {
    let cpu = Cpu;
    let file = toy_file();

    // Two logit buffers of 16 B each; the plan admits one.
    let thin = GraphPlan {
        state: model_terms(StatePlan::declared(8, 8, 4, 16, Term::known(0), 16)),
        ..plan(&[F32_OP])
    };
    let error = refusal(prepare(&cpu, &file.held, &file.view, &thin, &budget()));
    assert!(matches!(
        &error,
        GraphError::Admission(AdmissionError::SessionTerm {
            term: "output",
            needed_bytes: 32,
            admitted_bytes: 16,
        })
    ));
    assert_eq!(
        error.to_string(),
        "admission refused: a step needs 32 B under the output term, which admits 16 B"
    );
    assert_eq!(file.held.bytes_read(), 0);

    // The step's one-hot input needs 16 B of scratch; the plan admits 8.
    let thin = GraphPlan {
        state: model_terms(StatePlan::declared(8, 8, 4, 8, Term::known(0), 32)),
        ..plan(&[F32_OP])
    };
    let error = refusal(prepare(&cpu, &file.held, &file.view, &thin, &budget()));
    assert!(matches!(
        &error,
        GraphError::Admission(AdmissionError::SessionTerm {
            term: "scratch",
            needed_bytes: 16,
            admitted_bytes: 8,
        })
    ));
    assert_eq!(file.held.bytes_read(), 0);

    // An unknown term is still refused as unknown, before either check.
    let mut state = model_terms(StatePlan::declared(8, 8, 4, 8, Term::known(0), 32));
    state.scratch = Term::Unknown("scratch not declared");
    let unknown = GraphPlan {
        state,
        ..plan(&[F32_OP])
    };
    let error = refusal(prepare(&cpu, &file.held, &file.view, &unknown, &budget()));
    assert!(matches!(
        &error,
        GraphError::Admission(AdmissionError::UnknownTerm {
            term: "scratch",
            ..
        })
    ));
    assert_eq!(file.held.bytes_read(), 0);
}

#[test]
fn a_demand_equal_to_the_budget_is_accepted_and_one_byte_more_is_refused() {
    let cpu = Cpu;
    let file = toy_file();
    // weights 64 + kv 64 + recurrent 4 + scratch 16 + output 32
    const DEMAND: u64 = 180;
    let exact = Budget {
        tier: Tier::Ram,
        usable_bytes: DEMAND,
        step_tokens: 16,
    };
    let graph = prepare(&cpu, &file.held, &file.view, &plan(&[F32_OP]), &exact).unwrap();
    let occupancy = graph.occupancy();
    assert_eq!(occupancy.total_bytes, DEMAND);
    assert_eq!(occupancy.budget_bytes, DEMAND);
    assert_eq!(occupancy.limiting, "weights");
    assert_eq!(occupancy.step_tokens, 16);

    let over = Budget {
        tier: Tier::Ram,
        usable_bytes: DEMAND + 1,
        step_tokens: 16,
    };
    prepare(&cpu, &file.held, &file.view, &plan(&[F32_OP]), &over).unwrap();

    let under = Budget {
        tier: Tier::Ram,
        usable_bytes: DEMAND - 1,
        step_tokens: 16,
    };
    let error = refusal(prepare(
        &cpu,
        &file.held,
        &file.view,
        &plan(&[F32_OP]),
        &under,
    ));
    assert!(matches!(
        &error,
        GraphError::Admission(AdmissionError::OverBudget {
            demand_bytes: DEMAND,
            budget_bytes: b,
            ..
        }) if *b == DEMAND - 1
    ));
}
