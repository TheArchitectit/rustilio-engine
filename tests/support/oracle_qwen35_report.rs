// spec: product-core-08
//! The evaluation and the printed report of one pinned case, for
//! `tests/oracle_qwen35.rs`.
//!
//! The report is one line per fact, each starting with a label, so the log
//! can be read by a program: the digest lines between `ORACLE_DIGEST_BEGIN`
//! and `ORACLE_DIGEST_END` are what fills the digest slots of the pin file.
//!
//! A case whose digest slots are all empty in the pin file is held out of the
//! pin. It is still run, and a `HELD` line reports what the oracle did on it,
//! so a case that is left out is never silent. Its result does not decide
//! whether the test passes.

use std::collections::BTreeMap;
use std::time::Instant;

use rustilio_engine::oracle::{Inventory, Meta, Oracle, PinnedCase, Stop, Trace};

/// What the oracle produced at one compared position.
pub struct Compared {
    pub digest: [u8; 32],
    /// The token with the largest logit, the lowest id on a tie.
    pub largest: u32,
    /// The token with the second largest logit, and the logit of the largest
    /// minus that of the second. `None` for a vocabulary of one token.
    pub second: Option<(u32, f32)>,
    /// The token the pin expects here, and the logit of the largest minus
    /// the logit of that token: the lead of the oracle's choice over the
    /// pinned token, negative when the pinned token leads.
    pub wanted: u32,
    pub lead: f32,
}

/// What the oracle produced for one pinned case.
pub struct Outcome {
    /// Position `p` is the last prompt position for `p = 0`, then one per
    /// expected token already fed.
    pub compared: Vec<Compared>,
    /// The tokens of the free greedy generation, without the stop token.
    pub free: Vec<u32>,
    pub stop: Stop,
    pub seconds: f64,
}

impl Outcome {
    /// The first compared position whose largest logit is not the expected
    /// token, as `(position, largest, expected)`.
    fn first_forced_mismatch(&self, case: &PinnedCase) -> Option<(usize, u32, u32)> {
        self.compared
            .iter()
            .enumerate()
            .find(|(position, compared)| compared.largest != wanted(case, *position))
            .map(|(position, compared)| (position, compared.largest, wanted(case, position)))
    }

    /// The first index where the free stream leaves the expected one.
    fn first_free_mismatch(&self, case: &PinnedCase) -> Option<String> {
        let expected = &case.expected;
        for (index, (&tokens, &wanted)) in self.free.iter().zip(expected).enumerate() {
            if tokens != wanted {
                return Some(format!("{index}: {tokens} then {wanted}"));
            }
        }
        match (self.free.len(), expected.len()) {
            (shorter, longer) if shorter != longer => {
                Some(format!("length: {} generated, {longer} expected", shorter))
            }
            _ => None,
        }
    }
}

/// The token with the second largest logit and the lead of the largest over
/// it: the largest values are compared by value and, on equal values, by the
/// lowest id first, so the order is the one the argmax uses.
fn runner_up(logits: &[f32], largest: u32) -> Option<(u32, f32)> {
    let mut best: Option<(u32, f32)> = None;
    for (index, &value) in logits.iter().enumerate() {
        let index = index as u32;
        if index == largest {
            continue;
        }
        let better = match best {
            None => true,
            Some((id, top)) => value > top || (value == top && index < id),
        };
        if better {
            best = Some((index, value));
        }
    }
    best.map(|(second, value)| (second, logits[largest as usize] - value))
}

/// The token the largest logit must name at `position`.
fn wanted(case: &PinnedCase, position: usize) -> u32 {
    match case.expected.get(position) {
        Some(&token) => token,
        None => case.stop_token,
    }
}

/// Whether the pin file holds no logit digest of the case, so the case is
/// held out of the pin.
pub fn is_held(case: &PinnedCase) -> bool {
    (0..case.compared_positions()).all(|position| case.logit_digest(position).is_none())
}

/// The tokens the oracle evaluated for one case: the prompt and the expected
/// tokens on the forced path, and the prompt and one more generated token than
/// the expected count on the free path.
pub fn evaluated_tokens(case: &PinnedCase) -> usize {
    2 * (case.prompt.len() + case.expected.len()) + 1
}

/// Evaluate one case: the prompt and the expected tokens, then a free
/// generation from the same prompt.
pub fn run_case(case: &PinnedCase, oracle: &mut Oracle) -> Outcome {
    let started = Instant::now();
    let mut logits = oracle
        .evaluate(&case.prompt)
        .unwrap_or_else(|failure| panic!("{}: the prompt is not evaluated: {failure}", case.id));
    let mut compared = Vec::with_capacity(case.compared_positions());
    for position in 0..case.compared_positions() {
        let largest = Oracle::largest(&logits)
            .unwrap_or_else(|| panic!("{}: position {position}: a logit is not finite", case.id));
        compared.push(Compared {
            digest: Oracle::digest(&logits),
            largest,
            second: runner_up(&logits, largest),
            wanted: wanted(case, position),
            lead: logits[largest as usize] - logits[wanted(case, position) as usize],
        });
        if let Some(&token) = case.expected.get(position) {
            logits = oracle.step(token).unwrap_or_else(|failure| {
                panic!(
                    "{}: position {position}: the token is not evaluated: {failure}",
                    case.id
                )
            });
        }
    }
    let stream = oracle
        .generate(&case.prompt, case.stop_token, case.expected.len() + 1)
        .unwrap_or_else(|failure| panic!("{}: the generation failed: {failure}", case.id));
    Outcome {
        compared,
        free: stream.tokens,
        stop: stream.stop,
        seconds: started.elapsed().as_secs_f64(),
    }
}

/// Print the report of one case.
pub fn print_case(case: &PinnedCase, outcome: &Outcome) {
    println!(
        "CASE id={} prompt={} expected={} seconds={:.3}",
        case.id,
        case.prompt.len(),
        case.expected.len(),
        outcome.seconds
    );
    println!("ORACLE_DIGEST_BEGIN");
    for (position, compared) in outcome.compared.iter().enumerate() {
        let pin = match case.logit_digest(position) {
            None => "empty".to_string(),
            Some(pinned) if pinned == compared.digest => "match".to_string(),
            Some(_) => "DIFFERS".to_string(),
        };
        println!(
            "case={} position={} sha256={} argmax={} pin={pin}",
            case.id,
            position,
            hex(&compared.digest),
            compared.largest
        );
    }
    println!("ORACLE_DIGEST_END");
    for (position, compared) in outcome.compared.iter().enumerate() {
        // The two leading logits: a choice that differs from the pin with
        // these close is a near tie, with them far apart it is not.
        match compared.second {
            None => println!(
                "MARGIN case={} position={} largest={} second=none",
                case.id, position, compared.largest
            ),
            Some((second, gap)) => println!(
                "MARGIN case={} position={} largest={} second={} gap={gap:.3e}",
                case.id, position, compared.largest, second
            ),
        }
    }
    let forced = match outcome.first_forced_mismatch(case) {
        None => "none".to_string(),
        Some((position, largest, expected)) => {
            format!("{position}: {largest} then {expected}")
        }
    };
    let free = match outcome.first_free_mismatch(case) {
        None => "none".to_string(),
        Some(first) => first,
    };
    println!(
        "STREAM case={} stop={:?} first_forced_mismatch={forced} first_free_mismatch={free}",
        case.id, outcome.stop
    );
}

/// Print what the oracle did on a case held out of the pin.
///
/// `outcome` says `failed` when the oracle's stream is not the pinned one,
/// and `matches` when it is. Each position where the two differ names the
/// pinned token and the oracle's token with the lead of the oracle's choice
/// over the pinned token.
pub fn print_held(case: &PinnedCase, outcome: &Outcome) {
    let failed: Vec<_> = outcome
        .compared
        .iter()
        .enumerate()
        .filter(|(_, compared)| compared.largest != compared.wanted)
        .collect();
    let outcome_word = if failed.is_empty() && failures_of(case, outcome).is_empty() {
        "matches"
    } else {
        "failed"
    };
    println!(
        "HELD case={} pinned=empty outcome={outcome_word} compared={} expected={} \
         failed_positions={}",
        case.id,
        outcome.compared.len(),
        case.expected.len(),
        failed.len()
    );
    for &(position, compared) in &failed {
        println!(
            "HELD_POSITION case={} position={} pinned_token={} oracle_token={} lead={:.3e}",
            case.id, position, compared.wanted, compared.largest, compared.lead
        );
    }
    let free = match outcome.first_free_mismatch(case) {
        None => "none".to_string(),
        Some(first) => first,
    };
    println!(
        "HELD_STREAM case={} first_free_mismatch={free} stop={:?} pinned_reason={}",
        case.id, outcome.stop, case.stop_reason
    );
}

/// Every way the outcome differs from the pin.
pub fn failures_of(case: &PinnedCase, outcome: &Outcome) -> Vec<String> {
    let mut failures = Vec::new();
    for (position, compared) in outcome.compared.iter().enumerate() {
        let expected = wanted(case, position);
        if compared.largest != expected {
            failures.push(format!(
                "{}: position {position}: the largest logit names {}, expected {expected}",
                case.id, compared.largest
            ));
        }
        if let Some(pinned) = case.logit_digest(position)
            && pinned != compared.digest
        {
            failures.push(format!(
                "{}: position {position}: the logit digest {} differs from the pinned {}",
                case.id,
                hex(&compared.digest),
                hex(&pinned)
            ));
        }
    }
    if let Some(first) = outcome.first_free_mismatch(case) {
        failures.push(format!(
            "{}: the free stream leaves the expected one at {first}",
            case.id
        ));
    }
    if (case.stop_reason == "eos") != (outcome.stop == Stop::Eos) {
        failures.push(format!(
            "{}: the generation stopped on {:?}, the pin records the reason {}",
            case.id, outcome.stop, case.stop_reason
        ));
    }
    failures
}

/// Print the metadata keys, and the values of the architecture's own keys.
pub fn print_metadata(meta: &BTreeMap<String, Meta>) {
    println!("METADATA keys={}", meta.len());
    for (key, value) in meta {
        if key.starts_with("qwen35.") || key == "general.architecture" {
            println!("META key={key} value={value:?}");
        } else {
            println!("META_KEY key={key}");
        }
    }
}

/// Print the tensor inventory: by type, by rank, and by name pattern.
pub fn print_inventory(inventory: &Inventory) {
    println!("INVENTORY tensors={}", inventory.tensors);
    for (label, count) in &inventory.by_dtype {
        println!("INVENTORY dtype={label} count={count}");
    }
    for (rank, count) in &inventory.by_rank {
        println!("INVENTORY rank={rank} count={count}");
    }
    for pattern in &inventory.patterns {
        let shape = pattern
            .example_shape
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join("x");
        println!(
            "INVENTORY pattern={} count={} example={} shape={shape}",
            pattern.pattern, pattern.count, pattern.example
        );
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Print the sizes of the state of the tokens in `trace`, one line per token
/// and one per layer.
pub fn print_trace(trace: &[Trace]) {
    for token in trace {
        println!(
            "TRACE token={} position={} embedding={:.6e} normed={:.6e} layers={}",
            token.token,
            token.position,
            token.embedding,
            token.normed,
            token.layers.len()
        );
        for layer in &token.layers {
            println!(
                "TRACE_LAYER layer={} hidden={:.6e} branch={:.6e} ffn={:.6e}",
                layer.layer, layer.hidden, layer.branch, layer.feed_forward
            );
        }
    }
}
