// spec: product-core-01, product-core-06, product-core-07
//! The family seam: the plan names a family, `prepare` checks the graph
//! against what that family declares before any tensor byte is read, and the
//! session runs every family through one executor contract.

#![cfg(unix)]

#[path = "support/graph_fixtures.rs"]
mod fixtures;

use fixtures::{
    BIGRAM, EOS, F32_OP, F32_VECTOR_OP, VOCAB, budget, f32_bytes, graph_file, model_terms, plan,
};
use rustilio_engine::artifact::DType;
use rustilio_engine::graph_state::{
    AdmissionError, BackendKind, FamilyError, FamilyId, FamilyTerms, GraphError, GraphPlan, Kernel,
    MatchError, OperatorCapability, Session, ShapeConstraint, StatePlan, StepLengths, Term,
    open_family, prepare,
};
use rustilio_engine::{Backend, Cpu, Error, Matrix};

/// A norm weight: the vector the F32 vector kernel scales by.
const NORM: [f32; 4] = [2.0, 0.5, -1.0, 3.0];

/// A dense F32 operator that declares no shape constraint, so a tensor of any
/// rank reaches the family's check.
const ANY_F32_OP: OperatorCapability = OperatorCapability {
    name: "any-f32",
    shapes: ShapeConstraint::Any,
    ..F32_OP
};

/// The error of a refused prepare. The prepared graph is not printable, so
/// the test reads the error without formatting the success value.
fn refusal<T>(result: Result<T, GraphError>) -> GraphError {
    result.err().expect("prepare must be refused")
}

/// A backend that answers `Host`: the default every existing implementor has.
struct HostBackend;
impl Backend for HostBackend {
    fn matvec(&self, _weights: Matrix<'_>, _input: &[f32]) -> rustilio_engine::Result<Vec<f32>> {
        unreachable!("a refused match must not execute")
    }
}

/// A plan whose primary tensor is `primary`.
fn primary_plan(primary: &str, operators: &[OperatorCapability]) -> GraphPlan {
    GraphPlan {
        primary: primary.to_owned(),
        ..plan(operators)
    }
}

#[test]
fn an_f32_vector_is_matched_and_scales_element_wise() {
    let cpu = Cpu;
    let file = graph_file(vec![
        ("bigram", DType::F32, vec![4, 4], f32_bytes(&BIGRAM)),
        ("norm", DType::F32, vec![4], f32_bytes(&NORM)),
    ]);
    let graph = prepare(
        &cpu,
        &file.held,
        &file.view,
        &plan(&[F32_OP, F32_VECTOR_OP]),
        &budget(),
    )
    .unwrap();
    assert_eq!(graph.operator_for("norm"), Some("dense-f32-vector"));
    // weights 80 + kv 64 + recurrent 4 + scratch 16 + output 32
    assert_eq!(graph.occupancy().total_bytes, 196);

    let scaled = graph.scale("norm", &[1.0, 2.0, 3.0, 4.0]).unwrap();
    assert_eq!(scaled, vec![2.0, 1.0, -3.0, 12.0]);

    // The facts and the stored bytes are reachable without the projection.
    let norm = graph.tensor("norm").unwrap();
    assert_eq!(norm.name(), "norm");
    assert_eq!(norm.dtype(), DType::F32);
    assert_eq!(norm.shape(), &[4]);
    assert_eq!(norm.bytes(), f32_bytes(&NORM).as_slice());
    assert!(graph.tensor("absent").is_none());

    // A vector kernel runs only on a vector of the input's length, and only
    // the tensor matched to it.
    let short = graph.scale("norm", &[1.0]).unwrap_err();
    assert!(matches!(short, Error::Shape(_)));
    let matrix = graph.scale("bigram", &[1.0; 4]).unwrap_err();
    assert!(matches!(matrix, Error::Backend(_)));
    assert!(graph.scale("absent", &[1.0; 4]).is_err());

    // The vector is not part of the toy scoring: the stream is unchanged.
    assert_eq!(Session::new(&graph).generate(&[0], 8).unwrap(), vec![1, 2]);
}

#[test]
fn a_vector_for_a_backend_that_does_not_provide_it_is_refused_before_any_read() {
    let file = graph_file(vec![("norm", DType::F32, vec![4], f32_bytes(&NORM))]);
    const HOST_VECTOR_OP: OperatorCapability = OperatorCapability {
        name: "host-f32-vector",
        backend: BackendKind::Host,
        ..F32_VECTOR_OP
    };
    let host = GraphPlan {
        backend: BackendKind::Host,
        ..primary_plan("norm", &[HOST_VECTOR_OP])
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
        GraphError::Match(MatchError::Kernel {
            tensor,
            operator: "host-f32-vector",
            kernel: Kernel::F32Vector,
            backend: BackendKind::Host,
        }) if tensor.as_str() == "norm"
    ));
    assert!(
        error.to_string().contains(
            "tensor norm: operator host-f32-vector is bound to kernel f32-vector, which a backend of kind host does not provide"
        )
    );
    assert_eq!(file.held.bytes_read(), 0);
}

#[test]
fn a_graph_no_family_takes_is_refused_by_prepare_naming_the_reason() {
    let cpu = Cpu;
    // A rank-1 vector is matched by its operator and admitted; the bigram
    // family does not declare a vector as its primary tensor.
    let vector = graph_file(vec![("bias", DType::F32, vec![4], f32_bytes(&NORM))]);
    let error = refusal(prepare(
        &cpu,
        &vector.held,
        &vector.view,
        &primary_plan("bias", &[F32_VECTOR_OP]),
        &budget(),
    ));
    let GraphError::Family(FamilyError::Tensor {
        family,
        tensor,
        dtype,
        shape,
        requires,
    }) = &error
    else {
        panic!("unexpected error: {error}")
    };
    assert_eq!(*family, FamilyId::Bigram);
    assert_eq!(tensor.as_str(), "bias");
    assert_eq!(*dtype, DType::F32);
    assert_eq!(shape.as_slice(), &[4]);
    assert_eq!(*requires, "an F32 matrix with one row per vocabulary entry");
    assert_eq!(
        error.to_string(),
        "family bigram does not take the graph: tensor bias is stored as F32 [4], but the family requires an F32 matrix with one row per vocabulary entry"
    );
    assert_eq!(vector.held.bytes_read(), 0);

    // A three-dimensional tensor passes the operator that declares any shape
    // and is refused by the family, still before any byte is read.
    let cube = graph_file(vec![(
        "cube",
        DType::F32,
        vec![2, 2, 2],
        f32_bytes(&[0.0; 8]),
    )]);
    let error = refusal(prepare(
        &cpu,
        &cube.held,
        &cube.view,
        &primary_plan("cube", &[ANY_F32_OP]),
        &budget(),
    ));
    assert!(matches!(
        &error,
        GraphError::Family(FamilyError::Tensor { shape, .. }) if shape.as_slice() == [2, 2, 2]
    ));
    assert_eq!(cube.held.bytes_read(), 0);

    // Two rows for a vocabulary of four tokens do not give one logit per
    // token.
    let wide = graph_file(vec![("wide", DType::F32, vec![2, 2], f32_bytes(&[0.0; 4]))]);
    let error = refusal(prepare(
        &cpu,
        &wide.held,
        &wide.view,
        &primary_plan("wide", &[F32_OP]),
        &budget(),
    ));
    assert!(matches!(
        &error,
        GraphError::Family(FamilyError::Tensor { shape, .. }) if shape.as_slice() == [2, 2]
    ));
    assert_eq!(wide.held.bytes_read(), 0);

    // A tensor the view does not hold is named, never read.
    let absent = primary_plan("absent", &[F32_OP]);
    let error = match open_family(&absent, &vector.view) {
        Err(error) => error,
        Ok(_) => panic!("the bigram family took a graph without its primary tensor"),
    };
    assert_eq!(
        error,
        FamilyError::Missing {
            family: FamilyId::Bigram,
            tensor: "absent".to_owned(),
        }
    );
    assert_eq!(error.family(), FamilyId::Bigram);
    assert!(
        error
            .to_string()
            .contains("tensor absent is not in the artifact view")
    );
}

#[test]
fn the_family_executor_states_its_needs_and_scores_from_the_token_list() {
    let cpu = Cpu;
    let file = graph_file(vec![("bigram", DType::F32, vec![4, 4], f32_bytes(&BIGRAM))]);
    let plan = plan(&[F32_OP]);
    let executor = open_family(&plan, &file.view).unwrap();
    assert_eq!(executor.family(), FamilyId::Bigram);
    // Two logit buffers of four entries and one one-hot input of four.
    assert_eq!(
        executor.step_lengths(),
        StepLengths {
            logits: VOCAB as usize,
            activation: 4,
        }
    );
    // The toy holds one token id per held token and no other family state.
    assert_eq!(
        executor.state_terms(8),
        FamilyTerms {
            kv_bytes_per_token: 4,
            recurrent_bytes: 0,
            sliding_window_bytes: 0,
            engram_bytes: 0,
            nextn_bytes: 0,
        }
    );

    let graph = prepare(&cpu, &file.held, &file.view, &plan, &budget()).unwrap();
    assert_eq!(graph.family(), FamilyId::Bigram);
    let executor = graph.executor();
    // Each call scores from the executor with a state of its own.
    let score = |tokens: &[u32]| {
        let mut state = executor.new_state(8);
        executor.evaluate(&graph, tokens, state.as_mut()).unwrap()
    };
    assert_eq!(score(&[0]), vec![0.0, 3.0, 0.0, 0.0]);
    assert_eq!(score(&[1, 2]), vec![0.0, 0.0, 0.0, 3.0]);
    // A token with no column is refused; it is never scored as zeros.
    let error = executor
        .evaluate(&graph, &[7], executor.new_state(8).as_mut())
        .unwrap_err();
    assert!(error.to_string().contains("token 7 has no column"));
    let error = executor
        .evaluate(&graph, &[], executor.new_state(8).as_mut())
        .unwrap_err();
    assert!(matches!(error, GraphError::Session(_)));
}

#[test]
fn a_plan_that_admits_less_than_the_family_needs_is_refused_before_any_read() {
    let cpu = Cpu;
    let file = graph_file(vec![("bigram", DType::F32, vec![4, 4], f32_bytes(&BIGRAM))]);
    // The family holds 4 B per token; the plan admits none for eight tokens.
    let thin = GraphPlan {
        state: model_terms(StatePlan::declared(8, 0, 4, 16, Term::known(0), 32)),
        ..plan(&[F32_OP])
    };
    let error = refusal(prepare(&cpu, &file.held, &file.view, &thin, &budget()));
    assert!(matches!(
        &error,
        GraphError::Admission(AdmissionError::SessionTerm {
            term: "kv",
            needed_bytes: 32,
            admitted_bytes: 0,
        })
    ));
    assert_eq!(
        error.to_string(),
        "admission refused: a step needs 32 B under the kv term, which admits 0 B"
    );
    assert_eq!(file.held.bytes_read(), 0);

    // An unknown term is still refused as unknown, before the family's needs.
    let unknown = GraphPlan {
        state: StatePlan::declared(8, 0, 4, 16, Term::known(0), 32),
        ..plan(&[F32_OP])
    };
    let error = refusal(prepare(&cpu, &file.held, &file.view, &unknown, &budget()));
    assert!(matches!(
        &error,
        GraphError::Admission(AdmissionError::UnknownTerm {
            term: "sliding_window",
            ..
        })
    ));
    assert_eq!(file.held.bytes_read(), 0);
}

#[test]
fn two_interleaved_sessions_keep_their_own_state_through_the_seam() {
    let cpu = Cpu;
    let file = graph_file(vec![
        ("bigram", DType::F32, vec![4, 4], f32_bytes(&BIGRAM)),
        ("norm", DType::F32, vec![4], f32_bytes(&NORM)),
    ]);
    let graph = prepare(
        &cpu,
        &file.held,
        &file.view,
        &plan(&[F32_OP, F32_VECTOR_OP]),
        &budget(),
    )
    .unwrap();
    let digest = graph.weights_digest();

    let solo_a = Session::new(&graph).generate(&[0], 8).unwrap();
    let solo_b = Session::new(&graph).generate(&[1], 8).unwrap();
    assert_eq!(solo_a, vec![1, 2]);
    assert_eq!(solo_b, vec![2]);

    let mut a = Session::new(&graph);
    let mut b = Session::new(&graph);
    let mut logits_a = a.prefill(&[0]).unwrap();
    let mut logits_b = b.prefill(&[1]).unwrap();
    let mut got_a: Vec<u32> = Vec::new();
    let mut got_b: Vec<u32> = Vec::new();
    for _ in 0..8 {
        let next_a = rustilio_engine::greedy_id(&logits_a, VOCAB).unwrap();
        if next_a != EOS {
            got_a.push(next_a);
            logits_a = a.step(next_a).unwrap();
        }
        let next_b = rustilio_engine::greedy_id(&logits_b, VOCAB).unwrap();
        if next_b != EOS {
            got_b.push(next_b);
            logits_b = b.step(next_b).unwrap();
        }
    }
    assert_eq!(got_a, solo_a);
    assert_eq!(got_b, solo_b);
    assert_ne!(a.held_tokens(), b.held_tokens());
    assert_eq!(a.sampled_steps(), 3);
    assert_eq!(graph.weights_digest(), digest);
}
