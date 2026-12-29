// spec: product-loopback-02
//! Per-session state ownership on both graphs.
//!
//! The prepared graph is immutable and shared; each session owns its own
//! request state. Two sessions interleave A, B, A on the primary graph and on
//! the second graph, and a session that failed or was dropped leaves no
//! residue: a later request matches a fresh oracle run.

#![cfg(all(unix, feature = "gguf"))]

#[path = "support/graph_fixtures.rs"]
mod fixtures;
#[path = "support/mini_qwen35.rs"]
mod mini;

use fixtures::{prepare_toy, toy_file};
use mini::MiniFile;
use rustilio_engine::graph_state::executors::qwen35;
use rustilio_engine::graph_state::{Budget, Session, Term, Tier, prepare};
use rustilio_engine::{Cpu, ModelSpec, Token};

fn session_tokens(session: &mut Session<'_, '_>, prompt: &[Token], max_new: usize) -> Vec<Token> {
    session.generate(prompt, max_new).unwrap()
}

#[test]
fn the_primary_graph_interleaves_a_b_a_without_crossing_state() {
    let cpu = Cpu;
    let file = toy_file();
    let graph = prepare_toy(&cpu, &file);
    let oracle_a = Session::new(&graph).generate(&[0], 8).unwrap();
    let oracle_b = Session::new(&graph).generate(&[1], 8).unwrap();
    assert_ne!(oracle_a, oracle_b);

    let digest = graph.weights_digest();
    let mut a = Session::new(&graph);
    let mut b = Session::new(&graph);
    let first_a = session_tokens(&mut a, &[0], 8);
    let first_b = session_tokens(&mut b, &[1], 8);
    // A second round trip on A must not read B's KV or logits.
    let second_a = session_tokens(&mut a, &[0], 8);
    assert_eq!(first_a, oracle_a);
    assert_eq!(first_b, oracle_b);
    assert_eq!(second_a, oracle_a);
    assert_eq!(graph.weights_digest(), digest);
}

#[test]
fn the_second_graph_interleaves_a_b_a_without_crossing_state() {
    let file = MiniFile::small();
    let spec = ModelSpec {
        vocab: 32,
        eos: 0,
        max_context: 4096,
    };
    let budget = Budget {
        tier: Tier::Ram,
        usable_bytes: 400_000_000,
        step_tokens: 8,
    };
    let graph_plan = qwen35::plan(
        &file.view,
        spec,
        "token_embd.weight",
        16,
        Term::known(0),
        Term::known(0),
    )
    .unwrap();
    let graph = prepare(&Cpu, &file.held, &file.view, &graph_plan, &budget).unwrap();
    let oracle_a = Session::new(&graph).generate(&[2, 8, 2], 4).unwrap();
    let oracle_b = Session::new(&graph).generate(&[8, 2, 8], 4).unwrap();
    assert_ne!(oracle_a, oracle_b);

    let mut a = Session::new(&graph);
    let mut b = Session::new(&graph);
    let first_a = session_tokens(&mut a, &[2, 8, 2], 4);
    let first_b = session_tokens(&mut b, &[8, 2, 8], 4);
    let second_a = session_tokens(&mut a, &[2, 8, 2], 4);
    assert_eq!(first_a, oracle_a);
    assert_eq!(first_b, oracle_b);
    assert_eq!(second_a, oracle_a);
    // Cap-terminated generation samples its last token but does not feed
    // it back into the KV, so the request holds prompt + generated - 1.
    assert_eq!(a.held_tokens(), 3 + first_a.len() - 1);
    assert_eq!(b.held_tokens(), 3 + first_b.len() - 1);
}

#[test]
fn a_failed_or_dropped_session_leaves_no_residue() {
    let cpu = Cpu;
    let file = toy_file();
    let graph = prepare_toy(&cpu, &file);
    let before = Session::new(&graph).generate(&[1], 8).unwrap();
    let fresh = Session::new(&graph).state_bytes();

    {
        let mut bad = Session::new(&graph);
        bad.prefill(&[0]).unwrap();
        bad.step(99).unwrap_err();
        assert!(bad.is_failed());
        assert_eq!(bad.held_tokens(), 0);
        assert!(bad.last_logits().is_empty());
    }
    // The failed session is dropped; the next request matches the oracle.
    let after = Session::new(&graph).generate(&[1], 8).unwrap();
    assert_eq!(before, after);
    assert_eq!(Session::new(&graph).state_bytes(), fresh);
}

#[test]
fn a_failed_second_graph_session_leaves_no_residue() {
    let file = MiniFile::small();
    let spec = ModelSpec {
        vocab: 32,
        eos: 0,
        max_context: 4096,
    };
    let budget = Budget {
        tier: Tier::Ram,
        usable_bytes: 400_000_000,
        step_tokens: 8,
    };
    let graph_plan = qwen35::plan(
        &file.view,
        spec,
        "token_embd.weight",
        4,
        Term::known(0),
        Term::known(0),
    )
    .unwrap();
    let graph = prepare(&Cpu, &file.held, &file.view, &graph_plan, &budget).unwrap();
    let before = Session::new(&graph).generate(&[1, 2], 2).unwrap();
    let fresh = Session::new(&graph).state_bytes();
    {
        // One token past the admitted capacity fails and poisons the session.
        let mut bad = Session::new(&graph);
        bad.prefill(&[1, 2, 3, 4, 5]).unwrap_err();
        assert!(bad.is_failed());
        assert_eq!(bad.held_tokens(), 0);
    }
    assert_eq!(Session::new(&graph).generate(&[1, 2], 2).unwrap(), before);
    assert_eq!(Session::new(&graph).state_bytes(), fresh);
}
