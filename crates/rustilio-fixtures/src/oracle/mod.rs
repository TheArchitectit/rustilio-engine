//! The CPU oracle and the contract it is measured against.
//!
//! `contract` is the comparison contract that the CPU oracle and the
//! graph-state runtime are both measured against, and the loader for the
//! pinned inputs written by `scripts/gen-graph-oracle-pins.py`. It holds no
//! model arithmetic.
//!
//! `qwen35` is the CPU oracle itself: a scalar F32 forward pass over the
//! pinned artifact, written apart from the runtime and sharing none of its
//! codecs or operators.

#[cfg(unix)]
mod config;
mod contract;
#[cfg(unix)]
mod inventory;
#[cfg(unix)]
mod meta;
#[cfg(unix)]
mod ops;
#[cfg(unix)]
mod q6k;
#[cfg(unix)]
mod qwen35_model;
#[cfg(unix)]
mod qwen35_step;

pub use contract::{
    EMPTY_DIGEST, LogitReport, LogitTolerance, PinnedCase, Pins, WC03_TOLERANCE, compare_logits,
    corpus_freeze_hash,
};
#[cfg(unix)]
pub use inventory::{Inventory, Pattern};
#[cfg(unix)]
pub use meta::Meta;
#[cfg(unix)]
pub use qwen35::{Header, Identity, Oracle, Stop, Stream};
#[cfg(unix)]
pub use qwen35_step::{LayerTrace, State, Trace};
#[cfg(unix)]
pub mod qwen35;
