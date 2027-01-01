// completion audit wiring (2027-01-01): requirements this file proves.
// spec: smollm2-cpu-02
//   smollm2-cpu-02 - Isolated decode in the shared runtime

use rustilio_engine::{
    Backend, Cpu, Error, Generation, Model, ModelSession, ModelSpec, Result, Runtime, Stop, Token,
    fixtures::{BOS, Fixture},
};
use std::cell::RefCell;

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Start,
    Prefill(Vec<Token>),
    Decode(Token),
    Drop,
}
/// A transparent recorder over a real library fixture model. Every score comes
/// from `Fixture::Bigram`; the spy only records the runtime's calls. It can
/// inject a decode failure to prove the request drops without partial success.
struct Spy {
    fixture: Fixture,
    events: RefCell<Vec<Event>>,
    bad_decode: bool,
}
impl Default for Spy {
    fn default() -> Self {
        Self {
            fixture: Fixture::Bigram,
            events: RefCell::new(Vec::new()),
            bad_decode: false,
        }
    }
}
struct SpySession<'a> {
    spy: &'a Spy,
    inner: Box<dyn ModelSession + 'a>,
}

impl Model for Spy {
    fn spec(&self) -> ModelSpec {
        self.fixture.spec()
    }
    fn logits(&self, _: &dyn Backend, _: &[Token]) -> Result<Vec<f32>> {
        panic!("native session must not replay the full prefix")
    }
    fn start<'a>(&'a self, backend: &'a dyn Backend) -> Result<Box<dyn ModelSession + 'a>> {
        self.events.borrow_mut().push(Event::Start);
        let inner = self.fixture.start(backend)?;
        Ok(Box::new(SpySession { spy: self, inner }))
    }
}
impl ModelSession for SpySession<'_> {
    fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        self.spy
            .events
            .borrow_mut()
            .push(Event::Prefill(prompt.to_vec()));
        self.inner.prefill(prompt)
    }
    fn decode(&mut self, token: Token) -> Result<Vec<f32>> {
        self.spy.events.borrow_mut().push(Event::Decode(token));
        if self.spy.bad_decode {
            return Err(Error::Backend("injected decode failure".into()));
        }
        self.inner.decode(token)
    }
}
impl Drop for SpySession<'_> {
    fn drop(&mut self) {
        self.spy.events.borrow_mut().push(Event::Drop);
    }
}

#[test]
fn prefill_once_then_decode_only_accepted_tokens() {
    let spy = Spy::default();
    let result = Runtime::new(&Cpu).generate(&spy, &[0], 3).unwrap();
    assert_eq!(
        result,
        Generation {
            tokens: vec![1, 2],
            stop: Stop::Eos,
            prefill_ms: None,
            total_ms: 0,
            session: Default::default(),
        }
    );
    assert_eq!(
        *spy.events.borrow(),
        [
            Event::Start,
            Event::Prefill(vec![0]),
            Event::Decode(1),
            Event::Decode(2),
            Event::Drop
        ]
    );
}

#[test]
fn limits_and_validation_do_not_do_extra_model_work() {
    let runtime = Runtime::new(&Cpu);
    let spy = Spy::default();
    assert!(runtime.generate(&spy, &[4], 0).is_err());
    // The fixture's context is 16 tokens; a full prompt is refused before a
    // session is opened, and zero budget is refused before any work.
    assert_eq!(
        runtime.generate(&spy, &[0; 16], 4).unwrap().stop,
        Stop::ContextLimit
    );
    assert_eq!(
        runtime.generate(&spy, &[0; 4], 0).unwrap().stop,
        Stop::TokenLimit
    );
    assert!(spy.events.borrow().is_empty());
    assert_eq!(
        runtime.generate(&spy, &[0; 15], 2).unwrap(),
        Generation {
            tokens: vec![1],
            stop: Stop::ContextLimit,
            prefill_ms: None,
            total_ms: 0,
            session: Default::default(),
        }
    );
    assert_eq!(
        spy.events.take(),
        [Event::Start, Event::Prefill(vec![0; 15]), Event::Drop]
    );
    assert_eq!(
        runtime.generate(&spy, &[0], 1).unwrap().stop,
        Stop::TokenLimit
    );
    assert_eq!(
        spy.events.take(),
        [Event::Start, Event::Prefill(vec![0]), Event::Drop]
    );
}

#[test]
fn errors_drop_request_state_without_partial_success() {
    let spy = Spy {
        bad_decode: true,
        ..Default::default()
    };
    assert!(matches!(
        Runtime::new(&Cpu).generate(&spy, &[0], 3),
        Err(Error::Backend(_))
    ));
    assert_eq!(
        *spy.events.borrow(),
        [
            Event::Start,
            Event::Prefill(vec![0]),
            Event::Decode(1),
            Event::Drop
        ]
    );
}

#[test]
fn same_last_token_can_predict_differently_and_requests_are_isolated() {
    let runtime = Runtime::new(&Cpu);
    let fixture = Fixture::Contextual;
    for (prompt, expected) in [([1, BOS], 2), ([2, BOS], 1), ([1, BOS], 2)] {
        assert_eq!(
            runtime.generate(&fixture, &prompt, 3).unwrap(),
            Generation {
                tokens: vec![expected],
                stop: Stop::Eos,
                prefill_ms: None,
                total_ms: 0,
                session: Default::default(),
            }
        );
    }
    let mut one = fixture.start(&Cpu).unwrap();
    let mut two = fixture.start(&Cpu).unwrap();
    assert_eq!(one.prefill(&[1, BOS]).unwrap(), [0., 0., 3., 0.]);
    assert_eq!(two.prefill(&[BOS]).unwrap(), [0., 3., 0., 0.]);
    assert_eq!(one.decode(2).unwrap(), [0., 0., 0., 3.]);
    assert_eq!(two.decode(BOS).unwrap(), [0., 3., 0., 0.]);
}

#[test]
fn extra_stops_are_request_scoped_and_never_fed_back() {
    // Real fixture models, no fabricated scores: Bigram maps a trailing 2 to
    // token 1, and Residual maps the prefix [2, 3] to its EOS.
    let bigram = Fixture::Bigram.prepare(&Cpu).unwrap();
    assert_eq!(
        Runtime::generate_prepared_with_stops(&bigram, &[0], 4, &[1]).unwrap(),
        Generation {
            tokens: vec![],
            stop: Stop::Eos,
            prefill_ms: None,
            total_ms: 0,
            session: Default::default(),
        }
    );
    // Without the request-scoped stop the same prompt produces 1 and continues.
    assert_eq!(
        Runtime::generate_prepared(&bigram, &[0], 2).unwrap(),
        Generation {
            tokens: vec![1, 2],
            stop: Stop::TokenLimit,
            prefill_ms: None,
            total_ms: 0,
            session: Default::default(),
        }
    );
    let residual = Fixture::Residual.prepare(&Cpu).unwrap();
    assert_eq!(
        Runtime::generate_prepared(&residual, &[2, 3], 4).unwrap(),
        Generation {
            tokens: vec![],
            stop: Stop::Eos,
            prefill_ms: None,
            total_ms: 0,
            session: Default::default(),
        }
    );
    // An extra stop outside the vocabulary is refused before any session work.
    assert!(Runtime::generate_prepared_with_stops(&bigram, &[0], 1, &[4]).is_err());
}
