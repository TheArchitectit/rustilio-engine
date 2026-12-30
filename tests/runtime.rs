use rustilio_engine::{
    Backend, Cpu, Error, Generation, Matrix, Model, ModelSpec, Result, Runtime, Stop, Token,
    check_parity,
    fixtures::{BOS, Fixture},
    greedy_id,
};

#[test]
fn two_families_share_one_runtime_with_distinct_expected_generations() {
    let rt = Runtime::new(&Cpu);
    for (model, expected) in [
        (Fixture::Bigram, vec![1, 2]),
        (Fixture::Residual, vec![2, 1]),
    ] {
        assert_eq!(
            rt.generate(&model, &[BOS], 8).unwrap(),
            Generation {
                tokens: expected,
                stop: Stop::Eos,
                prefill_ms: None,
                total_ms: 0,
                session: Default::default(),
            }
        );
    }
}

#[test]
fn row_major_f32_matvec_matches_independent_values() {
    let matrix = Matrix::new(3, 2, &[2.0, -3.0, 4.0, 5.0, -1.0, 8.0]).unwrap();
    assert_eq!(Cpu.matvec(matrix, &[3.0, 2.0]).unwrap(), [0.0, 22.0, 13.0]);
    assert!(matches!(Cpu.matvec(matrix, &[1.0]), Err(Error::Shape(_))));
}

#[test]
fn invalid_matrix_shapes_fail_before_backend_work() {
    assert!(matches!(Matrix::new(0, 2, &[]), Err(Error::Shape(_))));
    assert!(matches!(Matrix::new(2, 3, &[0.0; 5]), Err(Error::Shape(_))));
    assert!(matches!(
        Matrix::new(u32::MAX, u32::MAX, &[]),
        Err(Error::Shape(_))
    ));
}

#[test]
fn runtime_validates_requests_and_stops_at_explicit_limits() {
    let rt = Runtime::new(&Cpu);
    assert!(matches!(
        rt.generate(&Fixture::Bigram, &[], 1),
        Err(Error::Request(_))
    ));
    assert!(matches!(
        rt.generate(&Fixture::Bigram, &[4], 1),
        Err(Error::Request(_))
    ));
    assert!(matches!(
        rt.generate(&Fixture::Bigram, &[BOS; 17], 1),
        Err(Error::Request(_))
    ));
    assert_eq!(
        rt.generate(&Fixture::Bigram, &[BOS], 0).unwrap().stop,
        Stop::TokenLimit
    );
    assert_eq!(
        rt.generate(&Fixture::Bigram, &[BOS], 1).unwrap(),
        Generation {
            tokens: vec![1],
            stop: Stop::TokenLimit,
            prefill_ms: None,
            total_ms: 0,
            session: Default::default(),
        }
    );
    assert_eq!(
        rt.generate(&Fixture::Bigram, &[BOS; 15], usize::MAX)
            .unwrap(),
        Generation {
            tokens: vec![1],
            stop: Stop::ContextLimit,
            prefill_ms: None,
            total_ms: 0,
            session: Default::default(),
        }
    );
}

/// A model whose only purpose is to inject a malformed score vector, so the
/// runtime's refusal path can be exercised. It never supplies a passing score.
struct MalformedLogits {
    spec: ModelSpec,
    logits: Vec<f32>,
}
impl Model for MalformedLogits {
    fn spec(&self) -> ModelSpec {
        self.spec
    }
    fn logits(&self, _: &dyn Backend, _: &[Token]) -> Result<Vec<f32>> {
        Ok(self.logits.clone())
    }
}

#[test]
fn runtime_rejects_bad_logits() {
    let rt = Runtime::new(&Cpu);
    let spec = ModelSpec {
        vocab: 3,
        eos: 2,
        max_context: 5,
    };
    for logits in [
        vec![0., 1.],
        vec![0., f32::NAN, 0.],
        vec![0., 0., f32::INFINITY],
    ] {
        assert!(matches!(
            rt.generate(&MalformedLogits { spec, logits }, &[0], 1),
            Err(Error::InvalidLogits)
        ));
    }
    let malformed_spec = ModelSpec { eos: 3, ..spec };
    assert!(matches!(
        rt.generate(
            &MalformedLogits {
                spec: malformed_spec,
                logits: vec![0.; 3]
            },
            &[0],
            1
        ),
        Err(Error::Request(_))
    ));
}

#[test]
fn greedy_id_breaks_ties_by_lowest_token() {
    // The runtime selects through this exact function, so the tie rule is
    // covered on the real seam without a model that fabricates logits.
    assert_eq!(greedy_id(&[-0.0, 0.0, -0.0], 3).unwrap(), 0);
    assert_eq!(greedy_id(&[1.0, 1.0, 0.5], 3).unwrap(), 0);
    assert_eq!(greedy_id(&[0.5, 1.0, 1.0], 3).unwrap(), 1);
    assert!(greedy_id(&[], 0).is_err());
    assert!(greedy_id(&[0.0, 0.0], 3).is_err());
}

#[test]
fn parity_is_bounded_and_non_finite_values_never_pass() {
    assert_eq!(check_parity(&[0., 1.], &[0., 1.], 0., 0.).unwrap(), 0.);
    assert!(check_parity(&[0., 100.], &[0.1, 101.], 0.1, 0.01).is_ok());
    assert!(check_parity(&[0.], &[0.2], 0.1, 1.0).is_err());
    assert!(check_parity(&[f32::INFINITY], &[f32::INFINITY], 0., 0.).is_err());
    assert!(check_parity(&[1.], &[f32::NAN], 0., 0.).is_err());
    assert!(check_parity(&[1.], &[1.], f32::INFINITY, 0.).is_err());
    assert!(check_parity(&[1.], &[], 0., 0.).is_err());
    assert!(check_parity(&[], &[], 0., 0.).is_err());
}
