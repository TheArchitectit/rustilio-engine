//! P1.2b oracle contract: pinned inputs and the logit comparison.
//!
//! This module holds no model arithmetic. It is the contract that the CPU
//! oracle and the graph-state runtime are both measured against, and the
//! loader for the pinned inputs written by
//! `scripts/gen-graph-oracle-pins.py`.

mod contract;

pub use contract::{
    EMPTY_DIGEST, LogitReport, LogitTolerance, PinnedCase, Pins, WC03_TOLERANCE, compare_logits,
    corpus_freeze_hash,
};
