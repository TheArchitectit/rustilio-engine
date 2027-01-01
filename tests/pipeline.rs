// completion audit wiring (2027-01-01): requirements this file proves.
// spec: session-resident-activations-01
//   session-resident-activations-01 - Validate the complete FP32 pipeline layout

use rustilio_engine::{
    Backend, Cpu, Error, Matrix, Model, PreparedModel, Result,
    fixtures::Fixture,
    pipeline::{Layer, Pipeline},
};
use std::cell::Cell;

#[test]
fn rejects_invalid_layouts_before_any_backend_call() {
    let narrow = Matrix::new(1, 2, &[1., 1.]).unwrap();
    let two = Matrix::new(2, 2, &[1., 0., 0., 1.]).unwrap();
    for layers in [
        &[][..],
        &[Layer::Relu],
        &[Layer::AddInput, Layer::Linear(two)],
        &[Layer::Linear(narrow), Layer::Linear(two)],
        &[Layer::Linear(narrow), Layer::Relu, Layer::AddInput],
    ] {
        assert!(matches!(Pipeline::new(layers), Err(Error::Shape(_))));
    }
}

#[test]
fn shape_changing_skip_pipeline_matches_exact_independent_values() {
    let layers = [
        Layer::Linear(Matrix::new(3, 2, &[1., 0., 0., -1., 1., 1.]).unwrap()),
        Layer::Relu,
        Layer::Linear(Matrix::new(2, 3, &[1., 1., 0., -1., 0., 1.]).unwrap()),
        Layer::AddInput,
        Layer::Linear(Matrix::new(1, 2, &[2., -1.]).unwrap()),
    ];
    let plan = Pipeline::new(&layers).unwrap();
    assert_eq!(plan.widths(), (2, 1));
    let prepared = Cpu.prepare_pipeline(plan).unwrap();
    assert_eq!(prepared.widths(), (2, 1));
    let mut a = prepared.start().unwrap();
    let mut b = prepared.start().unwrap();
    assert_eq!(a.evaluate(&[2., -1.]).unwrap(), [12.]);
    assert!(matches!(a.evaluate(&[2.]), Err(Error::Shape(_))));
    assert_eq!(b.evaluate(&[-2., 3.]).unwrap(), [-8.]);
    assert_eq!(a.evaluate(&[1., 3.]).unwrap(), [-2.]);
    assert_eq!(b.evaluate(&[2., -1.]).unwrap(), [12.]);
    assert_eq!(a.evaluate(&[2., -1.]).unwrap(), [12.]);
}

#[test]
fn prepared_pipeline_owns_weights_not_the_source_or_plan() {
    let mut weights = vec![2., -1.];
    let prepared = {
        let steps = [Layer::Linear(Matrix::new(1, 2, &weights).unwrap())];
        Cpu.prepare_pipeline(Pipeline::new(&steps).unwrap())
            .unwrap()
    };
    weights.fill(0.0);
    drop(weights);
    assert_eq!(prepared.start().unwrap().evaluate(&[3., 2.]).unwrap(), [4.]);
}

#[derive(Default)]
struct FailsOnce(Cell<usize>);

impl Backend for FailsOnce {
    fn matvec(&self, weights: Matrix<'_>, input: &[f32]) -> Result<Vec<f32>> {
        self.0.set(self.0.get() + 1);
        if self.0.get() == 1 {
            // Violates the backend output contract. The host plan must reject
            // this before the pointwise stage and never reuse this workspace.
            return Ok(vec![]);
        }
        Cpu.matvec(weights, input)
    }
}

#[test]
fn execution_error_stops_the_workspace_without_poisoning_the_weights() {
    let backend = FailsOnce::default();
    let layers = [
        Layer::Linear(Matrix::new(1, 1, &[2.]).unwrap()),
        Layer::AddInput,
    ];
    let prepared = backend
        .prepare_pipeline(Pipeline::new(&layers).unwrap())
        .unwrap();
    let mut a = prepared.start().unwrap();
    let mut b = prepared.start().unwrap();
    assert!(matches!(a.evaluate(&[2.]), Err(Error::Shape(_))));
    assert!(matches!(a.evaluate(&[3.]), Err(Error::Backend(_))));
    assert_eq!(backend.0.get(), 1);
    assert_eq!(b.evaluate(&[3.]).unwrap(), [9.]);
    assert_eq!(backend.0.get(), 2);
}

#[test]
fn prepared_cpu_logits_match_independent_fixture_reference_for_all_tokens() {
    for fixture in Fixture::ALL {
        let prepared = fixture.prepare(&Cpu).unwrap();
        let mut session = prepared.start().unwrap();
        for token in 0..fixture.spec().vocab {
            assert_eq!(
                session.prefill(&[token]).unwrap(),
                fixture.logits(&Cpu, &[token]).unwrap()
            );
        }
        for prompt in [[1, 0], [2, 0]] {
            assert_eq!(
                session.prefill(&prompt).unwrap(),
                fixture.logits(&Cpu, &prompt).unwrap()
            );
            assert_eq!(
                session.decode(0).unwrap(),
                fixture.logits(&Cpu, &[prompt[0], 0, 0]).unwrap()
            );
        }
    }
}
