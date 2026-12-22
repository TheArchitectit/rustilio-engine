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
#[derive(Default)]
struct Spy {
    events: RefCell<Vec<Event>>,
    bad_decode: bool,
}
struct SpySession<'a>(&'a Spy);

impl Model for Spy {
    fn spec(&self) -> ModelSpec {
        ModelSpec {
            vocab: 4,
            eos: 3,
            max_context: 4,
        }
    }
    fn logits(&self, _: &dyn Backend, _: &[Token]) -> Result<Vec<f32>> {
        panic!("native session must not replay the full prefix")
    }
    fn start<'a>(&'a self, _: &'a dyn Backend) -> Result<Box<dyn ModelSession + 'a>> {
        self.events.borrow_mut().push(Event::Start);
        Ok(Box::new(SpySession(self)))
    }
}
impl ModelSession for SpySession<'_> {
    fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        self.0
            .events
            .borrow_mut()
            .push(Event::Prefill(prompt.to_vec()));
        Ok(vec![0., 1., 0., 0.])
    }
    fn decode(&mut self, token: Token) -> Result<Vec<f32>> {
        self.0.events.borrow_mut().push(Event::Decode(token));
        if self.0.bad_decode {
            return Err(Error::Backend("injected decode failure".into()));
        }
        Ok(vec![0., 0., 0., 1.])
    }
}
impl Drop for SpySession<'_> {
    fn drop(&mut self) {
        self.0.events.borrow_mut().push(Event::Drop);
    }
}

#[test]
fn prefill_once_then_decode_only_accepted_tokens() {
    let spy = Spy::default();
    let result = Runtime::new(&Cpu).generate(&spy, &[0, 2], 3).unwrap();
    assert_eq!(
        result,
        Generation {
            tokens: vec![1],
            stop: Stop::Eos
        }
    );
    assert_eq!(
        *spy.events.borrow(),
        [
            Event::Start,
            Event::Prefill(vec![0, 2]),
            Event::Decode(1),
            Event::Drop
        ]
    );
}

#[test]
fn limits_and_validation_do_not_do_extra_model_work() {
    let runtime = Runtime::new(&Cpu);
    let spy = Spy::default();
    assert!(runtime.generate(&spy, &[4], 0).is_err());
    assert_eq!(
        runtime.generate(&spy, &[0; 4], 0).unwrap().stop,
        Stop::TokenLimit
    );
    assert_eq!(
        runtime.generate(&spy, &[0; 4], 4).unwrap().stop,
        Stop::ContextLimit
    );
    assert!(spy.events.borrow().is_empty());
    assert_eq!(
        runtime.generate(&spy, &[0; 3], 2).unwrap(),
        Generation {
            tokens: vec![1],
            stop: Stop::ContextLimit
        }
    );
    assert_eq!(
        spy.events.take(),
        [Event::Start, Event::Prefill(vec![0; 3]), Event::Drop]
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
                stop: Stop::Eos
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
    use rustilio_engine::PreparedModel;
    struct EndModel {
        first: Token,
        second: Token,
        events: RefCell<Vec<Event>>,
    }
    struct EndSession<'a>(&'a EndModel);
    impl PreparedModel for EndModel {
        fn spec(&self) -> ModelSpec {
            ModelSpec {
                vocab: 4,
                eos: 3,
                max_context: 8,
            }
        }
        fn start(&self) -> Result<Box<dyn ModelSession + '_>> {
            self.events.borrow_mut().push(Event::Start);
            Ok(Box::new(EndSession(self)))
        }
    }
    fn scores(winner: Token) -> Vec<f32> {
        let mut logits = vec![0.; 4];
        logits[winner as usize] = 1.;
        logits
    }
    impl ModelSession for EndSession<'_> {
        fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
            self.0
                .events
                .borrow_mut()
                .push(Event::Prefill(prompt.to_vec()));
            Ok(scores(self.0.first))
        }
        fn decode(&mut self, token: Token) -> Result<Vec<f32>> {
            self.0.events.borrow_mut().push(Event::Decode(token));
            Ok(scores(self.0.second))
        }
    }
    for end in [2, 3] {
        let model = EndModel {
            first: 1,
            second: end,
            events: RefCell::new(Vec::new()),
        };
        assert_eq!(
            Runtime::generate_prepared_with_stops(&model, &[2, 3], 4, &[2]).unwrap(),
            Generation {
                tokens: vec![1],
                stop: Stop::Eos
            }
        );
        assert_eq!(
            model.events.take(),
            [Event::Start, Event::Prefill(vec![2, 3]), Event::Decode(1)]
        );
    }
    let model = EndModel {
        first: 2,
        second: 3,
        events: RefCell::new(Vec::new()),
    };
    assert_eq!(
        Runtime::generate_prepared(&model, &[0], 4).unwrap(),
        Generation {
            tokens: vec![2],
            stop: Stop::Eos
        }
    );
    assert_eq!(
        model.events.take(),
        [Event::Start, Event::Prefill(vec![0]), Event::Decode(2)]
    );
    assert_eq!(
        Runtime::generate_prepared_with_stops(&model, &[0], 4, &[2]).unwrap(),
        Generation {
            tokens: vec![],
            stop: Stop::Eos
        }
    );
    assert_eq!(model.events.take(), [Event::Start, Event::Prefill(vec![0])]);
    assert!(Runtime::generate_prepared_with_stops(&model, &[0], 0, &[4]).is_err());
    assert!(model.events.borrow().is_empty());
}
