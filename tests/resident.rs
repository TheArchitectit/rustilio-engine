use rustilio_engine::{
    Backend, Cpu, Error, Matrix, PreparedMatvec, PreparedModel, Result, Runtime,
    fixtures::{BOS, Fixture},
};
use std::cell::Cell;

#[test]
fn prepared_cpu_matrix_owns_its_weights_and_checks_each_input() {
    let mut source = vec![2., -3., 4., 5.];
    let prepared = Cpu
        .prepare_matvec(Matrix::new(2, 2, &source).unwrap())
        .unwrap();
    source.fill(0.);
    drop(source);
    assert_eq!(prepared.shape(), (2, 2));
    assert_eq!(prepared.apply(&[3., 2.]).unwrap(), [0., 22.]);
    assert!(matches!(prepared.apply(&[1.]), Err(Error::Shape(_))));
    assert_eq!(prepared.apply(&[0., 1.]).unwrap(), [-3., 5.]);
}

#[derive(Default)]
struct CountingBackend {
    loads: Cell<usize>,
    dispatches: Cell<usize>,
    releases: Cell<usize>,
    fail_on_load: Option<usize>,
}
struct CountingProjection<'a> {
    counts: &'a CountingBackend,
    matrix: Box<dyn PreparedMatvec>,
}
impl Backend for CountingBackend {
    fn matvec(&self, _: Matrix<'_>, _: &[f32]) -> Result<Vec<f32>> {
        panic!("prepared inference must not dispatch through host-weight path")
    }
    fn prepare_matvec<'a>(&'a self, weights: Matrix<'_>) -> Result<Box<dyn PreparedMatvec + 'a>> {
        let loads = self.loads.get() + 1;
        self.loads.set(loads);
        if Some(loads) == self.fail_on_load {
            return Err(Error::Backend("injected weight upload failure".into()));
        }
        Ok(Box::new(CountingProjection {
            counts: self,
            matrix: Cpu.prepare_matvec(weights)?,
        }))
    }
}
impl PreparedMatvec for CountingProjection<'_> {
    fn shape(&self) -> (u32, u32) {
        self.matrix.shape()
    }
    fn apply(&self, input: &[f32]) -> Result<Vec<f32>> {
        self.counts.dispatches.set(self.counts.dispatches.get() + 1);
        self.matrix.apply(input)
    }
}
impl Drop for CountingProjection<'_> {
    fn drop(&mut self) {
        self.counts.releases.set(self.counts.releases.get() + 1);
    }
}

// spec: session-resident-activations-02
#[test]
fn one_prepared_model_reuses_weights_across_independent_requests() {
    for (fixture, loads, dispatches) in [
        (Fixture::Bigram, 1, 6),
        (Fixture::Residual, 3, 18),
        (Fixture::Contextual, 1, 4),
    ] {
        let backend = CountingBackend::default();
        let model = fixture.prepare(&backend).unwrap();
        assert_eq!(backend.loads.get(), loads);
        for prompt in [[0, BOS], [1, BOS]] {
            let actual = Runtime::generate_prepared(&model, &prompt, 8).unwrap();
            let cpu_reference = Runtime::new(&Cpu).generate(&fixture, &prompt, 8).unwrap();
            assert_eq!(actual, cpu_reference);
        }
        assert_eq!(backend.loads.get(), loads);
        assert_eq!(backend.dispatches.get(), dispatches);
        assert_eq!(backend.releases.get(), 0);
        drop(model);
        assert_eq!(backend.releases.get(), loads);
    }
}

#[test]
fn partial_prepare_releases_weights_and_does_not_fall_back() {
    let backend = CountingBackend {
        fail_on_load: Some(2),
        ..Default::default()
    };
    assert!(matches!(
        Fixture::Residual.prepare(&backend),
        Err(Error::Backend(_))
    ));
    assert_eq!(backend.loads.get(), 2);
    assert_eq!(backend.dispatches.get(), 0);
    assert_eq!(backend.releases.get(), 1);
}

#[test]
fn prepared_sessions_share_weights_but_not_token_state() {
    let backend = CountingBackend::default();
    let model = Fixture::Contextual.prepare(&backend).unwrap();
    let mut one = model.start().unwrap();
    let mut two = model.start().unwrap();
    assert_eq!(one.prefill(&[1, BOS]).unwrap(), [0., 0., 3., 0.]);
    assert_eq!(two.prefill(&[BOS]).unwrap(), [0., 3., 0., 0.]);
    assert_eq!(one.decode(BOS).unwrap(), [0., 0., 3., 0.]);
    assert_eq!(two.decode(1).unwrap(), [0., 0., 0., 3.]);
    assert_eq!(backend.loads.get(), 1);
    assert_eq!(backend.dispatches.get(), 4);
}
