// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-08, recover-packed-dense-01
//   recover-packed-dense-08 - Text, head and ring boundaries fail closed
//   recover-packed-dense-01 - The head binds only an exact [vocab, hidden] projection

use super::*;

#[test]
fn head_shape_is_the_config_and_nothing_else() {
    for target in Target::ALL {
        let config = config(target);
        let shape = HeadShape::of(&config).unwrap();
        assert_eq!(shape.hidden(), config.hidden());
        assert_eq!(shape.vocab(), config.vocab());
    }
    assert!(HeadShape::new(0, 4).is_err());
    assert!(HeadShape::new(4, 0).is_err());
    assert!(HeadShape::new(usize::MAX, 4).is_err());
}

#[test]
fn tokenizer_boundary_enforces_the_raw_contract() {
    let config = config(Target::Qwen);
    let codec = StubCodec::new(248_070);
    let tokenizer = Tokenizer::bind(&config, &codec).unwrap();
    assert_eq!(tokenizer.vocab(), config.vocab());

    let tokens = tokenizer.prompt("abc def.", 64).unwrap();
    assert_eq!(tokens, vec![0, 1, 2, 26, 3, 4, 5, 27]);
    assert_eq!(tokenizer.decode(&tokens).unwrap(), "abc def.");

    // Exactly the limit is fine; one more is not.
    assert_eq!(tokenizer.prompt("abc", 3).unwrap().len(), 3);
    assert!(tokenizer.prompt("abc", 2).is_err());

    // A codec that inserts specials on its own has no place under this
    // boundary, and one wider than the model vocabulary is refused outright.
    let specials = StubCodec {
        inventory: 248_070,
        specials: vec![248_069],
        emit: None,
    };
    assert!(Tokenizer::bind(&config, &specials).is_err());
    assert!(Tokenizer::bind(&config, &StubCodec::new(248_321)).is_err());
    assert!(Tokenizer::bind(&config, &StubCodec::new(0)).is_err());

    // Empty text, an empty encode, an out-of-range id and a reserved row.
    assert!(tokenizer.prompt("", 64).is_err());
    assert!(tokenizer.prompt("abc", 0).is_err());
    let empty = StubCodec {
        inventory: 248_070,
        specials: Vec::new(),
        emit: Some(Vec::new()),
    };
    let empty_tokenizer = Tokenizer::bind(&config, &empty).unwrap();
    assert!(empty_tokenizer.prompt("abc", 64).is_err());
    let wide = StubCodec {
        inventory: 248_070,
        specials: Vec::new(),
        emit: Some(vec![0, 248_320]),
    };
    let wide_tokenizer = Tokenizer::bind(&config, &wide).unwrap();
    assert!(wide_tokenizer.prompt("abc", 64).is_err());
    assert!(tokenizer.decode(&[248_320]).is_err());
    assert!(tokenizer.decode(&[248_069]).is_err());
}

#[test]
fn head_boundary_scores_the_pinned_vocabulary_without_weights() {
    for target in Target::ALL {
        let config = config(target);
        let shape = HeadShape::of(&config).unwrap();
        let hidden: Vec<f32> = (0..config.hidden())
            .map(|index| index as f32 / 64.0)
            .collect();
        let head = Head::bind(shape, Analytic::exact((config.hidden(), config.vocab()))).unwrap();
        let logits = head.logits(&hidden).unwrap();
        assert_eq!(logits.len(), config.vocab());
        assert!(logits.iter().all(|value| value.is_finite()));
        // Independent recomputation of three positions, including the last.
        for index in [0, 1, config.vocab() - 1] {
            assert_eq!(logits[index], Analytic::value(&hidden, index));
        }
        // Every id the head can score is a row of the same vocabulary.
        assert!(head.check_eos((config.vocab() - 1) as Token).is_ok());
        assert!(head.check_eos(config.vocab() as Token).is_err());

        // One row only, finite only.
        let mut short = hidden.clone();
        short.pop();
        assert!(head.logits(&short).is_err());
        let mut doubled = hidden.clone();
        doubled.extend_from_slice(&hidden);
        assert!(head.logits(&doubled).is_err());
        let mut poisoned = hidden.clone();
        poisoned[0] = f32::INFINITY;
        assert!(head.logits(&poisoned).is_err());
    }
}

#[test]
fn head_rejects_projections_that_do_not_match_the_shape() {
    let config = config(Target::Qwen);
    let shape = HeadShape::of(&config).unwrap();
    let (hidden, vocab) = (config.hidden(), config.vocab());
    assert!(Head::bind(shape, Analytic::exact((hidden, vocab + 1))).is_err());
    assert!(Head::bind(shape, Analytic::exact((hidden, vocab - 1))).is_err());
    assert!(Head::bind(shape, Analytic::exact((hidden + 1, vocab))).is_err());
    assert!(Head::bind(shape, Analytic::exact((vocab, hidden))).is_err());

    // A projection can also lie at run time: too few values, or a NaN.
    let short = Analytic {
        shape: (hidden, vocab),
        emitted: Some(vocab - 1),
        poison: false,
    };
    let poisoned = Analytic {
        shape: (hidden, vocab),
        emitted: None,
        poison: true,
    };
    let row = vec![0.0f32; hidden];
    assert!(matches!(
        Head::bind(shape, short).unwrap().logits(&row),
        Err(Error::InvalidLogits)
    ));
    assert!(matches!(
        Head::bind(shape, poisoned).unwrap().logits(&row),
        Err(Error::InvalidLogits)
    ));
}

#[test]
fn matrix_head_matches_hand_computed_dot_products() {
    // Three vocabulary rows over four hidden values; the expected logits are
    // written out here rather than produced by the code under test.
    let weights = [
        1.0f32, 2.0, 3.0, 4.0, // row 0
        -1.0, 0.5, 0.0, 2.5, // row 1
        0.25, 0.25, 0.25, 0.25, // row 2
    ];
    let hidden = [2.0f32, -1.0, 0.5, 0.0];
    let head = Head::bind(
        HeadShape::new(4, 3).unwrap(),
        MatrixHead::bind(Matrix::new(3, 4, &weights).unwrap()).unwrap(),
    )
    .unwrap();
    // 2 - 2 + 1.5 + 0 = 1.5;  -2 - 0.5 + 0 + 0 = -2.5;  0.5 - 0.25 + 0.125 + 0 = 0.375
    assert_eq!(head.logits(&hidden).unwrap(), vec![1.5, -2.5, 0.375]);

    // Ties resolve to the lowest token id, exactly as the runtime does.
    let zeros = [0.0f32; 12];
    let flat = Head::bind(
        HeadShape::new(2, 6).unwrap(),
        MatrixHead::bind(Matrix::new(6, 2, &zeros).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(flat.greedy(&[0.0; 6]).unwrap(), 0);
    assert_eq!(
        flat.greedy(&[0.0; 6]).unwrap(),
        greedy_id(&[0.0; 6], 6).unwrap()
    );
    let mut tie = vec![0.0f32; 6];
    tie[3] = 2.0;
    tie[5] = 2.0;
    assert_eq!(flat.greedy(&tie).unwrap(), 3);
    assert!(flat.greedy(&[0.0; 5]).is_err());

    // A non-finite weight is refused at bind, not at scoring.
    let mut broken = weights;
    broken[7] = f32::NAN;
    let matrix = Matrix::new(3, 4, &broken).unwrap();
    assert!(MatrixHead::bind(matrix).is_err());
}

#[test]
fn adapter_binds_one_vocabulary_width_for_tokens_and_logits() {
    for target in Target::ALL {
        let config = config(target);
        let codec = StubCodec::new(256);
        let projection = Analytic::exact((config.hidden(), config.vocab()));
        let adapter = Adapter::bind(config, &codec, projection).unwrap();
        let tokens = adapter.prompt("abc def.", 128).unwrap();
        assert_eq!(tokens, vec![0, 1, 2, 26, 3, 4, 5, 27]);
        assert!(
            tokens
                .iter()
                .all(|&id| (id as usize) < adapter.config().vocab())
        );
        let hidden = vec![0.5f32; adapter.config().hidden()];
        let logits = adapter.logits(&hidden).unwrap();
        assert_eq!(logits.len(), adapter.head().shape().vocab());
        assert_eq!(adapter.head().shape().vocab(), adapter.tokenizer().vocab());
    }

    // A head of the other target's width cannot slip in behind the config.
    let glimmer = config(Target::Glimmer);
    let qwen = config(Target::Qwen);
    let wrong = Analytic::exact((qwen.hidden(), qwen.vocab()));
    assert!(Adapter::bind(glimmer.clone(), &StubCodec::new(256), wrong).is_err());
    let wrong_hidden = Analytic::exact((glimmer.hidden(), glimmer.vocab()));
    assert!(Adapter::bind(qwen, &StubCodec::new(256), wrong_hidden).is_err());
    // A codec wider than the model vocabulary is refused before the head.
    assert!(
        Adapter::bind(
            glimmer,
            &StubCodec::new(202_049),
            Analytic::exact((6_656, 202_048))
        )
        .is_err()
    );
}

#[test]
fn reports_the_boundary_contract() {
    let mut report = String::from(
        "target | hidden | vocab | local layers | window | head shape | tokenizer ceiling\n",
    );
    for target in Target::ALL {
        let config = config(target);
        let shape = HeadShape::of(&config).unwrap();
        let codec = StubCodec::new(256);
        let adapter = Adapter::bind(
            config.clone(),
            &codec,
            Analytic::exact((config.hidden(), config.vocab())),
        )
        .unwrap();
        report.push_str(&format!(
            "{} | {} | {} | {} | {} | {}x{} | {}\n",
            config.target().name(),
            config.hidden(),
            config.vocab(),
            config.local_layers(),
            config.window(),
            shape.hidden(),
            shape.vocab(),
            adapter.tokenizer().vocab()
        ));
    }
    println!("{report}");
    assert_eq!(report.lines().count(), 3);
}
