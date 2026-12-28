//! The family executors: one module per family, behind
//! [`FamilyExecutor`](super::family::FamilyExecutor).
//!
//! Each module holds the family's factory (the tensor facts it declares) and
//! its executor (its arithmetic). Nothing here is reached before the factory
//! has accepted the graph in `prepare`.

pub mod bigram;
pub mod qwen35;
