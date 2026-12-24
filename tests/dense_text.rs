//! Queue item 36 — dense text adapter scaffold: config, tokenizer, head boundary.
//!
//! The item gate is "no weights; exact tokenizer/head contract". The tests below
//! exercise that contract, not a model:
//!
//! - **config** — the closed text block is an assertion against the pinned table
//!   for the target it names, so every published value is checked and every
//!   mismatch is refused;
//! - **tokenizer boundary** — raw ids only, no automatic specials, inventory
//!   never wider than the model vocabulary, ids never outside it, prompt never
//!   empty and never longer than the caller's context limit;
//! - **head boundary** — exactly one finite hidden row of the configured width,
//!   a projection of exactly `hidden × vocab`, all-finite logits of exactly
//!   `vocab`, the runtime's own lowest-id tie-break, and an end id inside the
//!   same vocabulary.
//!
//! No pack is opened, no tokenizer artifact is read, no weight matrix of a real
//! target is allocated, and there is no device, driver or download. The pinned
//! shapes are exercised through an analytic projection; the numeric logit check
//! uses a four-by-three matrix whose dot products are written out by hand.

use rustilio_engine::dense_text::{
    Adapter, Config, HEADER, Head, HeadProjection, HeadShape, LocalAttention, MAX_BYTES,
    MatrixHead, Target, TextCodec, Tokenizer,
};
use rustilio_engine::{Error, Matrix, Result, Token, greedy_id};

/// Every value the two pinned configs must carry, from
/// `docs/research/dense-targets.md`.
struct Pinned {
    name: &'static str,
    revision: &'static str,
    architecture: &'static str,
    layers: usize,
    hidden: usize,
    intermediate: usize,
    heads: usize,
    kv_heads: usize,
    head_dim: usize,
    full_layers: usize,
    vocab: usize,
}

const PINNED: [Pinned; 2] = [
    Pinned {
        name: "muse-glimmer-1.5-30b",
        revision: "4bc2b4050e6e7ea0d989131dbe55d7eb5b1a72aa",
        architecture: "muse-glimmer",
        layers: 52,
        hidden: 6_656,
        intermediate: 19_968,
        heads: 32,
        kv_heads: 2,
        head_dim: 128,
        full_layers: 13,
        vocab: 202_048,
    },
    Pinned {
        name: "qwen3.8-27b",
        revision: "37561816e66b5b9153b1b64c10968c18c1e6f4a0",
        architecture: "qwen3_5",
        layers: 64,
        hidden: 5_120,
        intermediate: 17_408,
        heads: 24,
        kv_heads: 4,
        head_dim: 256,
        full_layers: 16,
        vocab: 248_320,
    },
];

fn config(target: Target) -> Config {
    target.config()
}

/// Canonical text with one line's value replaced, for negative cases. The line
/// must exist, so a typo in a test cannot silently produce a valid config.
fn with_value(text: &str, key: &str, value: &str) -> String {
    let mut found = false;
    let replaced: Vec<String> = text
        .lines()
        .map(|line| {
            if line.split(' ').next() == Some(key) {
                found = true;
                format!("{key} {value}")
            } else {
                line.to_string()
            }
        })
        .collect();
    assert!(found, "config text has no `{key}` line");
    format!("{}\n", replaced.join("\n"))
}

/// A codec that maps `a..=z`/`A..=Z` to `0..=25`, space to 26, and anything else
/// to 27. `emit` overrides the encoding, for out-of-range and empty cases.
struct StubCodec {
    inventory: u32,
    specials: Vec<Token>,
    emit: Option<Vec<Token>>,
}

impl StubCodec {
    fn new(inventory: u32) -> Self {
        Self {
            inventory,
            specials: Vec::new(),
            emit: None,
        }
    }
}

impl TextCodec for StubCodec {
    fn vocab_len(&self) -> u32 {
        self.inventory
    }

    fn auto_specials(&self) -> &[Token] {
        &self.specials
    }

    fn encode_raw(&self, text: &str) -> Result<Vec<Token>> {
        if let Some(ids) = &self.emit {
            return Ok(ids.clone());
        }
        Ok(text
            .chars()
            .map(|character| match character {
                'a'..='z' => character as u32 - 'a' as u32,
                'A'..='Z' => character as u32 - 'A' as u32,
                ' ' => 26,
                _ => 27,
            })
            .collect())
    }

    fn decode(&self, ids: &[Token]) -> Result<String> {
        ids.iter()
            .map(|&id| match id {
                0..=25 => Ok(char::from(b'a' + id as u8)),
                26 => Ok(' '),
                27 => Ok('.'),
                _ => Err(Error::Backend(format!("stub: no text token for id {id}"))),
            })
            .collect()
    }
}

/// An analytic projection with a declared shape, used where allocating a real
/// head would mean 1.3 G values. It computes `hidden[i % h] / 2 + i / 4`, which
/// the tests check independently, and it can be told to emit too few values or a
/// NaN.
struct Analytic {
    shape: (usize, usize),
    emitted: Option<usize>,
    poison: bool,
}

impl Analytic {
    fn exact(shape: (usize, usize)) -> Self {
        Self {
            shape,
            emitted: None,
            poison: false,
        }
    }

    fn value(hidden: &[f32], index: usize) -> f32 {
        (f64::from(hidden[index % hidden.len()]) / 2.0 + index as f64 / 4.0) as f32
    }
}

impl HeadProjection for Analytic {
    fn shape(&self) -> (usize, usize) {
        self.shape
    }

    fn project(&self, hidden: &[f32]) -> Result<Vec<f32>> {
        let (_, vocab) = self.shape;
        let count = self.emitted.unwrap_or(vocab);
        let mut logits: Vec<f32> = (0..count).map(|index| Self::value(hidden, index)).collect();
        if self.poison && !logits.is_empty() {
            logits[0] = f32::NAN;
        }
        Ok(logits)
    }
}

#[test]
fn pinned_configs_match_the_published_metadata() {
    assert_eq!(Target::ALL.len(), PINNED.len());
    for pinned in &PINNED {
        let target = Target::from_name(pinned.name).expect("published target name");
        let config = config(target);
        assert_eq!(config.target(), target);
        assert_eq!(target.name(), pinned.name);
        assert_eq!(config.revision(), pinned.revision);
        assert_eq!(config.architecture(), pinned.architecture);
        assert_eq!(config.layers(), pinned.layers);
        assert_eq!(config.hidden(), pinned.hidden);
        assert_eq!(config.intermediate(), pinned.intermediate);
        assert_eq!(config.heads(), pinned.heads);
        assert_eq!(config.kv_heads(), pinned.kv_heads);
        assert_eq!(config.head_dim(), pinned.head_dim);
        assert_eq!(config.full_layers(), pinned.full_layers);
        assert_eq!(config.local_layers(), pinned.layers - pinned.full_layers);
        assert_eq!(config.vocab(), pinned.vocab);
        assert_eq!(config.license(), "Apache-2.0");
        assert_eq!(
            HeadShape::of(&config).unwrap(),
            HeadShape::new(pinned.hidden, pinned.vocab).unwrap()
        );
    }
}

#[test]
fn the_two_targets_differ_in_attention_kind_not_in_one_catch_all_field() {
    let glimmer = config(Target::Glimmer);
    let qwen = config(Target::Qwen);
    assert_eq!(glimmer.local_attention(), LocalAttention::SlidingWindow);
    assert_eq!(glimmer.window(), 2_048);
    assert_eq!(qwen.local_attention(), LocalAttention::GatedDeltaNet);
    assert_eq!(qwen.window(), 0);
    assert_ne!(glimmer.local_attention(), qwen.local_attention());
}

#[test]
fn pinned_config_text_round_trips() {
    for target in Target::ALL {
        let config = config(target);
        let text = config.to_text();
        assert_eq!(text.lines().next(), Some(HEADER));
        assert!(text.ends_with('\n'));
        assert_eq!(Config::parse(&text).unwrap(), config);
        // A config line order is part of the format, not a preference.
        assert_eq!(text.lines().count(), 16);
    }
    // The canonical text of one target is not the other's.
    assert_ne!(
        config(Target::Glimmer).to_text(),
        config(Target::Qwen).to_text()
    );
}

#[test]
fn rejects_malformed_config_text() {
    let base = config(Target::Glimmer).to_text();
    let mut cases: Vec<(&str, String)> = vec![
        ("empty text", String::new()),
        ("blank first line", format!("\n{base}")),
        (
            "wrong header",
            base.replace(HEADER, "rustilio-dense-config v2"),
        ),
        ("header only", format!("{HEADER}\n")),
        ("unknown target", with_value(&base, "target", "llama-3-70b")),
        (
            "missing line",
            base.lines()
                .filter(|line| !line.starts_with("window "))
                .collect::<Vec<_>>()
                .join("\n")
                + "\n",
        ),
        (
            "duplicated line",
            base.replace("hidden 6656", "hidden 6656\nhidden 6656"),
        ),
        ("extra line", format!("{base}note hello\n")),
        (
            "unknown key",
            with_value(&base, "heads", "32").replace("heads 32", "head-count 32"),
        ),
        ("no value", with_value(&base, "hidden", "")),
        ("three fields", with_value(&base, "hidden", "6656 1")),
        ("doubled space", base.replace("hidden 6656", "hidden  6656")),
        ("leading zero", with_value(&base, "hidden", "06656")),
        ("plus sign", with_value(&base, "hidden", "+6656")),
        ("hex value", with_value(&base, "hidden", "0x1a00")),
        ("zero dimension", with_value(&base, "layers", "0")),
        ("index overflow", with_value(&base, "hidden", "3000000000")),
        ("short revision", with_value(&base, "revision", "4bc2b405")),
        (
            "uppercase revision",
            with_value(
                &base,
                "revision",
                "4BC2B4050E6E7EA0D989131DBE55D7EB5B1A72AA",
            ),
        ),
        (
            "non-hex revision",
            with_value(
                &base,
                "revision",
                "4bc2b4050e6e7ea0d989131dbe55d7eb5b1a72az",
            ),
        ),
        (
            "unknown attention kind",
            with_value(&base, "local-attention", "mqa"),
        ),
        ("window without a value", with_value(&base, "window", "")),
        ("NUL byte", format!("{base}\0")),
        ("tab control", base.replace("hidden 6656", "hidden\t6656")),
        ("oversize text", format!("{base}{}", "x".repeat(MAX_BYTES))),
    ];
    // Reordering the two geometry lines must be refused, not tolerated.
    cases.push((
        "reordered lines",
        base.replace(
            "hidden 6656\nintermediate 19968",
            "intermediate 19968\nhidden 6656",
        ),
    ));
    for (label, text) in cases {
        assert!(
            Config::parse(&text).is_err(),
            "malformed case `{label}` was accepted"
        );
    }
}

#[test]
fn rejects_values_that_are_not_pinned() {
    let glimmer = config(Target::Glimmer).to_text();
    let qwen = config(Target::Qwen).to_text();
    let cases: Vec<(&str, String)> = vec![
        (
            "glimmer hidden 5120",
            with_value(&glimmer, "hidden", "5120"),
        ),
        (
            "glimmer intermediate 17408",
            with_value(&glimmer, "intermediate", "17408"),
        ),
        (
            "glimmer vocab 248320",
            with_value(&glimmer, "vocab", "248320"),
        ),
        ("glimmer layers 64", with_value(&glimmer, "layers", "64")),
        ("glimmer heads 24", with_value(&glimmer, "heads", "24")),
        ("glimmer kv-heads 4", with_value(&glimmer, "kv-heads", "4")),
        (
            "glimmer head-dim 256",
            with_value(&glimmer, "head-dim", "256"),
        ),
        (
            "glimmer full-layers 12",
            with_value(&glimmer, "full-layers", "12"),
        ),
        (
            "glimmer window 4096",
            with_value(&glimmer, "window", "4096"),
        ),
        (
            "glimmer architecture",
            with_value(&glimmer, "architecture", "qwen3_5"),
        ),
        (
            "glimmer foreign revision",
            with_value(
                &glimmer,
                "revision",
                "37561816e66b5b9153b1b64c10968c18c1e6f4a0",
            ),
        ),
        ("glimmer license", with_value(&glimmer, "license", "MIT")),
        ("glimmer tied head", with_value(&glimmer, "head", "tied")),
        ("qwen window 2048", with_value(&qwen, "window", "2048")),
        (
            "qwen full-layers 13",
            with_value(&qwen, "full-layers", "13"),
        ),
        (
            "qwen attention kind",
            with_value(&qwen, "local-attention", "sliding-window"),
        ),
        ("qwen hidden 6656", with_value(&qwen, "hidden", "6656")),
    ];
    for (label, text) in cases {
        assert!(
            Config::parse(&text).is_err(),
            "unpinned case `{label}` was accepted"
        );
    }
}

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
