// spec: product-core-06, product-loopback-02
//! A request session: it borrows the prepared graph immutably and owns every
//! mutable byte a request can touch.
//!
//! The session holds no arithmetic and no branch of a model family. It keeps
//! the token list, checks each token against the vocabulary and the admitted
//! capacity and keeps the logits of the last step, runs the greedy loop, and
//! owns the state object the family's executor declares for one request. It
//! hands that object back at every step and never looks inside it; the graph's
//! family executor turns the token list and the request state into logits.

use crate::graph_state::admission::{AdmissionError, Term};
use crate::graph_state::family::{FamilyExecutor, FamilyTerms, RequestState, StepLengths};
use crate::graph_state::{GraphError, GraphResult, PreparedGraph, StatePlan};
use crate::{Token, greedy_id};

/// Whether the terms the plan admits can hold the buffers of one step, at the
/// lengths the family declares. Two buffers hold the logits after a step, the
/// state's copy and the value returned to the caller, and both count against
/// the output term; the step's activation input counts against the scratch
/// term. `prepare` runs this check before any weight byte is read, so a
/// prepared graph always passes it.
pub(crate) fn check_step_buffers(
    step: StepLengths,
    plan: &StatePlan,
) -> std::result::Result<(), GraphError> {
    let logits = (step.logits as u64).saturating_mul(2 * std::mem::size_of::<f32>() as u64);
    if logits > admitted(plan.output) {
        return Err(too_small("output", logits, plan.output));
    }
    let input = (step.activation as u64).saturating_mul(std::mem::size_of::<f32>() as u64);
    if input > admitted(plan.scratch) {
        return Err(too_small("scratch", input, plan.scratch));
    }
    Ok(())
}

/// Whether the request-state terms the plan admits can hold what the family
/// needs at the admitted token capacity. `prepare` runs this check before any
/// weight byte is read, after the unknown-term refusal of closure.
pub(crate) fn check_state_terms(
    needs: FamilyTerms,
    plan: &StatePlan,
) -> std::result::Result<(), GraphError> {
    let needed_kv = needs.kv_bytes_per_token;
    if needed_kv > plan.kv_bytes_per_token {
        let needed = plan.kv_tokens.saturating_mul(needed_kv);
        let admitted_kv = plan.kv_tokens.saturating_mul(plan.kv_bytes_per_token);
        return Err(too_small("kv", needed, Term::known(admitted_kv)));
    }
    for (term, needed, term_value) in [
        ("recurrent", needs.recurrent_bytes, plan.recurrent),
        (
            "sliding_window",
            needs.sliding_window_bytes,
            plan.sliding_window,
        ),
        ("engram", needs.engram_bytes, plan.engram),
        ("nextn", needs.nextn_bytes, plan.nextn),
    ] {
        if needed > admitted(term_value) {
            return Err(too_small(term, needed, term_value));
        }
    }
    Ok(())
}

/// The refusal for a term that admits less than a step or a family needs.
fn too_small(term: &'static str, needed: u64, term_value: Term) -> GraphError {
    GraphError::Admission(AdmissionError::SessionTerm {
        term,
        needed_bytes: needed,
        admitted_bytes: admitted(term_value),
    })
}

/// The bytes a term admits. An unknown term admits nothing.
fn admitted(term: Term) -> u64 {
    term.value().unwrap_or(0)
}

/// All mutable state one request owns. It is created from the admitted state
/// plan and replaced (not shrunk) when the session is poisoned.
struct Owned {
    /// The state the family's executor declared for this request. It is the
    /// executor's own object: attention keys and values, a recurrent state, or
    /// nothing. The session only hands it back.
    family: Box<dyn RequestState>,
    /// Grows with each accepted token, up to the admitted token capacity.
    kv: Vec<Token>,
    /// Logits of the last completed step. Empty until one completes and
    /// empty again once the session is poisoned, so no refused or failed step
    /// can be read as a result.
    output: Vec<f32>,
    /// Sampler bookkeeping. Only the deterministic greedy rule is used.
    sampler_steps: u64,
    last: Option<Token>,
}

impl Owned {
    fn new(executor: &dyn FamilyExecutor, kv_tokens: u64) -> Self {
        Self {
            family: executor.new_state(kv_tokens),
            kv: Vec::with_capacity(kv_tokens.min(4096) as usize),
            output: Vec::new(),
            sampler_steps: 0,
            last: None,
        }
    }
}

/// A live request. Nothing here reaches the prepared graph mutably.
pub struct Session<'g, 'b> {
    graph: &'g PreparedGraph<'b>,
    state: Owned,
    failed: bool,
}

impl<'g, 'b> Session<'g, 'b> {
    pub fn new(graph: &'g PreparedGraph<'b>) -> Self {
        Self {
            graph,
            state: Owned::new(graph.executor(), graph.state_plan().kv_tokens),
            failed: false,
        }
    }

    /// Whether an earlier error made this session unusable.
    pub fn is_failed(&self) -> bool {
        self.failed
    }

    /// The request state's token count, for independence checks.
    pub fn held_tokens(&self) -> usize {
        self.state.kv.len()
    }

    /// The bytes the request's family state holds. It is the family's own
    /// figure, for the capacity checks; the session adds nothing to it.
    pub fn state_bytes(&self) -> u64 {
        self.state.family.bytes()
    }

    /// The last completed step's logits. Empty before the first step and
    /// after an error.
    pub fn last_logits(&self) -> &[f32] {
        &self.state.output
    }

    /// How many steps the greedy sampler has scored in this request.
    pub fn sampled_steps(&self) -> u64 {
        self.state.sampler_steps
    }

    /// Evaluate the whole prompt and return the next-token logits.
    pub fn prefill(&mut self, prompt: &[Token]) -> GraphResult<Vec<f32>> {
        self.enter()?;
        let result = self.run_prefill(prompt);
        self.finish(result)
    }

    /// Accept one token and return the following step's logits.
    pub fn step(&mut self, token: Token) -> GraphResult<Vec<f32>> {
        self.enter()?;
        let result = self.run_step(token);
        self.finish(result)
    }

    /// Deterministic greedy generation under the admitted capacities.
    pub fn generate(&mut self, prompt: &[Token], max_new: usize) -> GraphResult<Vec<Token>> {
        self.enter()?;
        let result = self.run_generate(prompt, max_new);
        self.finish(result)
    }

    fn enter(&self) -> GraphResult<()> {
        if self.failed {
            return Err(GraphError::Session(
                "session is unusable after an earlier error".to_owned(),
            ));
        }
        if self.graph.spec().vocab == 0 {
            return Err(GraphError::Plan("graph has no vocabulary".to_owned()));
        }
        Ok(())
    }

    fn finish<T>(&mut self, result: GraphResult<T>) -> GraphResult<T> {
        match result {
            Ok(value) => Ok(value),
            Err(error) => {
                self.failed = true;
                // A failed step may have left the family state part-way
                // through a token. The state is replaced, never cleared and
                // reused.
                self.state = Owned::new(self.graph.executor(), self.graph.state_plan().kv_tokens);
                Err(error)
            }
        }
    }

    fn run_prefill(&mut self, prompt: &[Token]) -> GraphResult<Vec<f32>> {
        if prompt.is_empty() {
            return Err(GraphError::Session("prompt must be nonempty".to_owned()));
        }
        self.state.kv.clear();
        self.state.last = None;
        self.state.family.clear();
        for &token in prompt {
            self.accept(token)?;
        }
        self.score()
    }

    fn run_step(&mut self, token: Token) -> GraphResult<Vec<f32>> {
        if self.state.last.is_none() {
            return Err(GraphError::Session(
                "prefill must run before a step".to_owned(),
            ));
        }
        self.accept(token)?;
        self.score()
    }

    fn run_generate(&mut self, prompt: &[Token], max_new: usize) -> GraphResult<Vec<Token>> {
        let spec = self.graph.spec();
        let mut tokens = Vec::new();
        let mut logits = self.run_prefill(prompt)?;
        while tokens.len() < max_new {
            let best = greedy_id(&logits, spec.vocab)?;
            if best == spec.eos {
                break;
            }
            tokens.push(best);
            if tokens.len() == max_new {
                break;
            }
            logits = self.run_step(best)?;
        }
        Ok(tokens)
    }

    fn accept(&mut self, token: Token) -> GraphResult<()> {
        if token >= self.graph.spec().vocab {
            return Err(GraphError::Session(format!(
                "token {token} is outside the graph vocabulary"
            )));
        }
        let capacity = self.graph.state_plan().kv_tokens;
        if self.state.kv.len() as u64 >= capacity {
            return Err(GraphError::Session(format!(
                "request would hold more than the {capacity} admitted kv tokens"
            )));
        }
        self.state.kv.push(token);
        self.state.last = Some(token);
        Ok(())
    }

    /// Run one step: the family executor scores the tokens this session
    /// holds. The logits are kept as the last completed step's output only
    /// once the step has succeeded.
    fn score(&mut self) -> GraphResult<Vec<f32>> {
        let logits = self.graph.executor().evaluate(
            self.graph,
            &self.state.kv,
            self.state.family.as_mut(),
        )?;
        self.state.sampler_steps = self.state.sampler_steps.saturating_add(1);
        self.state.output.clear();
        self.state.output.extend_from_slice(&logits);
        Ok(logits)
    }
}
