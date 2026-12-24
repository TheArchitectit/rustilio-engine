//! Greedy speculative decoding over the pinned SmolLM2 CPU session.
//!
//! The verifier never changes the result: it proposes draft tokens from an
//! n-gram lookup inside the accepted context, scores the whole block in one
//! forward pass, keeps the longest draft prefix that greedy decoding confirms,
//! and rolls the KV cache back to the last accepted position. The emitted
//! sequence, text and stop reason must equal plain greedy decoding for the same
//! prompt and limit.
use super::{Session, SmolLm2, external};
use crate::{Error, Generation, ModelSession, PreparedModel, Result, Stop, Token, greedy_id};
use candle_core::Tensor;
use candle_nn::Module;

/// A deterministic draft source. `context` is the accepted prefix, prompt
/// included. `limit` is the remaining room before the token, context or draft
/// cap. A source may return fewer tokens; the verifier never trusts any of them.
pub trait DraftSource {
    fn propose(&mut self, context: &[Token], limit: usize) -> Vec<Token>;
}

/// Standard prompt lookup: find the longest suffix of the accepted context that
/// occurs earlier, then draft the tokens that followed that earlier occurrence.
///
/// A match must end before the suffix starts, so a proposal can never copy the
/// tokens it will be checked against. The most recent match that still has a
/// continuation in range wins, so generated repetition is preferred over older
/// prompt text; when it has none, a shorter n-gram may still propose.
pub struct PromptLookup {
    pub min_ngram: usize,
    pub max_ngram: usize,
    pub max_draft: usize,
}

impl Default for PromptLookup {
    fn default() -> Self {
        Self {
            min_ngram: 2,
            max_ngram: 4,
            max_draft: 4,
        }
    }
}

impl PromptLookup {
    pub fn new(min_ngram: usize, max_ngram: usize, max_draft: usize) -> Self {
        Self {
            min_ngram,
            max_ngram,
            max_draft,
        }
    }
}

impl DraftSource for PromptLookup {
    fn propose(&mut self, context: &[Token], limit: usize) -> Vec<Token> {
        let limit = limit.min(self.max_draft);
        let min_ngram = self.min_ngram.max(1);
        if limit == 0 || context.len() <= min_ngram {
            return Vec::new();
        }
        let max_ngram = self.max_ngram.max(min_ngram).min(context.len() - 1);
        for n in (min_ngram..=max_ngram).rev() {
            let suffix_start = context.len() - n;
            let suffix = &context[suffix_start..];
            // Most recent match first, but skip matches that leave no room for a
            // continuation before the suffix; otherwise fall back to a shorter
            // n-gram that can still propose a token.
            for p in (0..suffix_start).rev() {
                if &context[p..p + n] == suffix {
                    let start = p + n;
                    let end = (start + limit).min(suffix_start);
                    if end > start {
                        return context[start..end].to_vec();
                    }
                }
            }
        }
        Vec::new()
    }
}

/// One run's speculation outcome. `accepted` counts draft tokens that greedy
/// decoding confirmed; it is zero when every round was rejected at the first
/// draft token.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SpecStats {
    pub rounds: usize,
    pub drafted: usize,
    pub accepted: usize,
    pub rejected_rounds: usize,
    pub rollbacks: usize,
}

/// Compare one draft block against the target logits.
///
/// `rows` holds one row per draft token plus one row after the last draft
/// token: `rows[i]` is the target distribution at the position of `draft[i]`.
/// Returns how many leading draft tokens greedy decoding confirms and the
/// target's own next token at the first disagreement, or after the block when
/// every draft token survived.
pub fn confirm(draft: &[Token], rows: &[Vec<f32>], vocab: u32) -> Result<(usize, Token)> {
    if rows.len() != draft.len() + 1 {
        return Err(Error::Shape(
            "speculative verification needs one row per draft token plus one",
        ));
    }
    for (index, &token) in draft.iter().enumerate() {
        let best = greedy_id(&rows[index], vocab)?;
        if best != token {
            return Ok((index, best));
        }
    }
    Ok((draft.len(), greedy_id(&rows[draft.len()], vocab)?))
}

/// Keep the first `keep` cached positions in every layer cache.
fn trim(caches: &mut [Option<(Tensor, Tensor)>], used: usize, keep: usize) -> Result<()> {
    if keep > used {
        return Err(Error::Request("SmolLM2 rollback beyond the used context"));
    }
    if keep == used {
        return Ok(());
    }
    for cache in caches {
        *cache = if keep == 0 {
            None
        } else {
            let (k, v) = cache
                .take()
                .ok_or(Error::Request("SmolLM2 rollback without a layer cache"))?;
            let narrow = |t: &Tensor| -> Result<Tensor> {
                t.narrow(2, 0, keep)
                    .and_then(|t| t.contiguous())
                    .map_err(|e| external("rollback", e))
            };
            Some((narrow(&k)?, narrow(&v)?))
        };
    }
    Ok(())
}

impl Session<'_> {
    fn rollback(&mut self, keep: usize) -> Result<()> {
        if self.failed {
            return Err(Error::Request("SmolLM2 session failed before rollback"));
        }
        trim(&mut self.kv, self.used, keep)?;
        self.used = keep;
        Ok(())
    }

    /// Score several new positions in one pass, returning the logits at every
    /// position. A rejected draft is rolled back afterwards.
    fn forward_block(&mut self, inputs: &[Token]) -> Result<Vec<Vec<f32>>> {
        self.validate(inputs)?;
        self.failed = true;
        let block = self
            .eval_block(inputs)
            .map_err(|e| external("CPU block forward", e))?;
        self.used += inputs.len();
        self.failed = false;
        Ok(block)
    }

    fn eval_block(&mut self, inputs: &[Token]) -> candle_core::Result<Vec<Vec<f32>>> {
        let m = self.model;
        let x = self.hidden(inputs)?;
        let logits = m.head.forward(&m.norm.forward(&x)?)?;
        logits.squeeze(0)?.to_vec2::<f32>()
    }
}

fn done(tokens: Vec<Token>, stop: Stop, stats: SpecStats) -> Result<(Generation, SpecStats)> {
    Ok((Generation { tokens, stop }, stats))
}

impl SmolLm2 {
    /// Greedy speculative decode. Output tokens, stop reason and decoded text are
    /// identical to `Runtime::generate_prepared` for the same prompt and limit;
    /// the draft source only changes how many positions each forward covers.
    pub fn generate_speculative(
        &self,
        prompt: &[Token],
        max_new: usize,
        source: &mut dyn DraftSource,
    ) -> Result<(Generation, SpecStats)> {
        let spec = self.spec();
        if spec.eos >= spec.vocab || spec.max_context == 0 {
            return Err(Error::Request(
                "model has an invalid token or context specification",
            ));
        }
        if prompt.is_empty() || prompt.len() > spec.max_context {
            return Err(Error::Request(
                "prompt must fit the model's context and be nonempty",
            ));
        }
        if prompt.iter().any(|&token| token >= spec.vocab) {
            return Err(Error::Request(
                "prompt has a token outside the model vocabulary",
            ));
        }
        let mut stats = SpecStats::default();
        let mut out: Vec<Token> = Vec::new();
        if max_new == 0 {
            return Ok((
                Generation {
                    tokens: out,
                    stop: Stop::TokenLimit,
                },
                stats,
            ));
        }
        if prompt.len() == spec.max_context {
            return Ok((
                Generation {
                    tokens: out,
                    stop: Stop::ContextLimit,
                },
                stats,
            ));
        }
        let room = spec.max_context - prompt.len();
        let mut context = prompt.to_vec();
        let mut session = Session {
            model: self,
            kv: vec![None; self.layers.len()],
            used: 0,
            failed: false,
        };
        let mut logits = session.prefill(prompt)?;
        loop {
            // Same priority as the shared runtime: context limit, then EOS.
            if out.len() == room {
                return done(out, Stop::ContextLimit, stats);
            }
            let anchor = greedy_id(&logits, spec.vocab)?;
            if anchor == spec.eos {
                return done(out, Stop::Eos, stats);
            }
            out.push(anchor);
            context.push(anchor);
            if out.len() == max_new {
                return done(out, Stop::TokenLimit, stats);
            }
            if out.len() == room {
                return done(out, Stop::ContextLimit, stats);
            }
            let limit = (max_new - out.len()).min(room - out.len() - 1);
            let draft: Vec<Token> = source
                .propose(&context, limit)
                .into_iter()
                .take(limit)
                .collect();
            stats.rounds += 1;
            if draft.is_empty() {
                logits = session.decode(anchor)?;
                continue;
            }
            stats.drafted += draft.len();
            let base = session.used;
            let mut inputs = Vec::with_capacity(draft.len() + 1);
            inputs.push(anchor);
            inputs.extend_from_slice(&draft);
            let rows = session.forward_block(&inputs)?;
            let (accepted, target) = confirm(&draft, &rows, spec.vocab)?;
            // A confirmed end token is the target's own stop: emit nothing after it.
            if let Some(end) = draft[..accepted].iter().position(|&t| t == spec.eos) {
                stats.accepted += end;
                out.extend_from_slice(&draft[..end]);
                return done(out, Stop::Eos, stats);
            }
            stats.accepted += accepted;
            if accepted < draft.len() {
                stats.rejected_rounds += 1;
                stats.rollbacks += 1;
                // Keep the anchor and the accepted drafts; every rejected
                // position is discarded before the target token is consumed.
                session.rollback(base + 1 + accepted)?;
            }
            out.extend_from_slice(&draft[..accepted]);
            context.extend_from_slice(&draft[..accepted]);
            if target == spec.eos {
                return done(out, Stop::Eos, stats);
            }
            if out.len() == max_new {
                return done(out, Stop::TokenLimit, stats);
            }
            if out.len() == room {
                return done(out, Stop::ContextLimit, stats);
            }
            // `target` is the position after the last accepted draft token, so
            // the KV cache must cover it before the next block is proposed.
            out.push(target);
            context.push(target);
            if out.len() == max_new {
                return done(out, Stop::TokenLimit, stats);
            }
            if out.len() == room {
                return done(out, Stop::ContextLimit, stats);
            }
            logits = session.decode(target)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candle_core::Device;

    fn cache(len: usize, seed: f32) -> (Tensor, Tensor) {
        let values: Vec<f32> = (0..len * 3).map(|i| seed + i as f32 / 100.0).collect();
        let t = Tensor::from_vec(values, (1, 1, len, 3), &Device::Cpu).unwrap();
        (t.clone(), t)
    }

    #[test]
    fn prompt_lookup_uses_the_longest_recent_match() {
        let mut lookup = PromptLookup::new(2, 3, 4);
        // [1,2,3,4,1,2,3]: suffix [1,2,3] matches at 0, continuation is [4].
        assert_eq!(lookup.propose(&[1, 2, 3, 4, 1, 2, 3], 4), vec![4]);
        // The most recent match wins: suffix [2,3] occurs at 1 and 5.
        assert_eq!(lookup.propose(&[9, 2, 3, 7, 8, 2, 3], 2), vec![7, 8]);
    }

    #[test]
    fn prompt_lookup_never_copies_the_suffix() {
        let mut lookup = PromptLookup::new(2, 2, 8);
        // Only suffix [3,4] has no earlier occurrence; [2,3] occurs at 1.
        assert_eq!(lookup.propose(&[1, 2, 3, 4], 8), Vec::<Token>::new());
        // The earlier match ends exactly where the suffix starts, so there is no
        // in-range continuation; the older, complete repetition supplies one.
        assert_eq!(lookup.propose(&[1, 2, 1, 2, 1, 2], 8), vec![1, 2]);
        // Continuation tokens only come from before the suffix start.
        assert_eq!(lookup.propose(&[1, 2, 1, 2, 3, 1, 2], 8), vec![3]);
    }

    #[test]
    fn prompt_lookup_respects_the_limits() {
        let mut lookup = PromptLookup::new(1, 2, 2);
        assert_eq!(lookup.propose(&[5, 6, 5, 6, 5, 6], 0), Vec::<Token>::new());
        assert_eq!(lookup.propose(&[5, 6, 5, 6], 8), vec![5]);
        assert_eq!(lookup.propose(&[5], 4), Vec::<Token>::new());
        let mut lookup = PromptLookup::new(3, 4, 4);
        assert_eq!(lookup.propose(&[1, 2, 1, 2], 4), Vec::<Token>::new());
    }

    #[test]
    fn confirm_stops_at_the_first_disagreement() {
        let rows = vec![vec![0.0, 2.0], vec![3.0, 0.0], vec![0.0, 4.0]];
        // Fully accepted block: target token after the block comes from row 2.
        assert_eq!(confirm(&[1, 0], &rows, 2).unwrap(), (2, 1));
        // First draft token not the argmax: reject immediately, keep target.
        assert_eq!(confirm(&[0, 0], &rows, 2).unwrap(), (0, 1));
        // Second draft token rejected: first is kept, target comes from row 1.
        assert_eq!(confirm(&[1, 1], &rows, 2).unwrap(), (1, 0));
    }

    #[test]
    fn confirm_rejects_malformed_rows_and_logits() {
        assert!(matches!(
            confirm(&[1], &[vec![0.0, 1.0]], 2),
            Err(Error::Shape(_))
        ));
        assert!(matches!(
            confirm(&[1], &[vec![0.0], vec![0.0, 1.0]], 2),
            Err(Error::InvalidLogits)
        ));
        assert!(matches!(
            confirm(&[1], &[vec![0.0, f32::NAN], vec![0.0, 1.0]], 2),
            Err(Error::InvalidLogits)
        ));
    }

    #[test]
    fn trim_keeps_the_accepted_prefix_only() {
        let mut caches = vec![Some(cache(5, 0.0)), Some(cache(5, 1.0))];
        trim(&mut caches, 5, 2).unwrap();
        for cache in &caches {
            let (k, _) = cache.as_ref().unwrap();
            assert_eq!(k.dims(), &[1, 1, 2, 3]);
        }
        let first = caches[1]
            .as_ref()
            .unwrap()
            .0
            .flatten_all()
            .unwrap()
            .to_vec1::<f32>()
            .unwrap();
        assert_eq!(first.len(), 6);
        for (value, expected) in first.iter().zip([1.0, 1.01, 1.02, 1.03, 1.04, 1.05]) {
            assert!((value - expected).abs() < 1e-6);
        }
        trim(&mut caches, 2, 0).unwrap();
        assert!(caches.iter().all(Option::is_none));
        assert!(matches!(trim(&mut caches, 0, 1), Err(Error::Request(_))));
    }
}
