//! Prepared BF16 lag updates for one isolated native scalar operator.

/// A checked output and pending lag update. Dropping it leaves the accepted
/// history and any associated operator cursor unchanged.
#[must_use = "dropping the stage abandons the lag update"]
pub struct NativeScalarLagStage<'a, T, const BUFFERS: usize> {
    output: T,
    histories: [(&'a mut [u16], Vec<u16>); BUFFERS],
    position: Option<&'a mut u32>,
}

impl<'a, T, const BUFFERS: usize> NativeScalarLagStage<'a, T, BUFFERS> {
    pub(super) fn new(
        output: T,
        histories: [(&'a mut [u16], Vec<u16>); BUFFERS],
        position: Option<&'a mut u32>,
    ) -> Self {
        debug_assert!(
            histories
                .iter()
                .all(|(history, newest)| history.len() == 3 * newest.len())
        );
        Self {
            output,
            histories,
            position,
        }
    }

    /// Inspect the computed output without committing its lag update.
    pub fn output(&self) -> &T {
        &self.output
    }

    /// Apply the staged lags and cursor update and return the output.
    pub fn commit(self) -> T {
        for (history, newest) in self.histories {
            let width = newest.len();
            history.copy_within(width.., 0);
            history[2 * width..].copy_from_slice(&newest);
        }
        if let Some(position) = self.position {
            *position += 1;
        }
        self.output
    }
}
