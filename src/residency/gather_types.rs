// spec: product-efficiency-07, product-efficiency-08, product-efficiency-09, product-efficiency-10, product-efficiency-11
//! Checked table/row descriptors, gather modes, trace/amplification types, and errors.

use std::fmt;

/// Immutable descriptor for one row-addressed embedding or lookup table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableDescriptor {
    pub id: String,
    pub family: String,
    pub offset: u64,
    pub nbytes: u64,
    pub row_bytes: u64,
    pub rows: u64,
    pub backing_bytes: u64,
}

impl TableDescriptor {
    pub fn new(
        id: impl Into<String>,
        family: impl Into<String>,
        offset: u64,
        nbytes: u64,
        row_bytes: u64,
        rows: u64,
        backing_bytes: u64,
    ) -> Result<Self, GatherError> {
        let id = id.into();
        let family = family.into();
        if row_bytes == 0 || rows == 0 {
            return Err(GatherError::InvalidTable {
                table: id,
                reason: "row_bytes and rows must be nonzero",
            });
        }
        let payload = rows
            .checked_mul(row_bytes)
            .ok_or_else(|| GatherError::InvalidTable {
                table: id.clone(),
                reason: "rows * row_bytes overflows u64",
            })?;
        if payload > nbytes {
            return Err(GatherError::InvalidTable {
                table: id,
                reason: "rows * row_bytes exceeds declared tensor span",
            });
        }
        let tensor_end = offset
            .checked_add(nbytes)
            .ok_or_else(|| GatherError::InvalidTable {
                table: id.clone(),
                reason: "offset + nbytes overflows u64",
            })?;
        if tensor_end > backing_bytes {
            return Err(GatherError::InvalidTable {
                table: id,
                reason: "tensor span extends past backing file extent",
            });
        }
        Ok(Self {
            id,
            family,
            offset,
            nbytes,
            row_bytes,
            rows,
            backing_bytes,
        })
    }

    pub fn payload_bytes(&self) -> u64 {
        self.rows * self.row_bytes
    }

    /// Resolve one row ID to a checked `(table_id, row_id, byte_start..byte_end)` tuple.
    /// Fails closed before any I/O when `row_id` is out of range or addresses padding.
    pub fn resolve_row(&self, row_id: u64) -> Result<ResolvedRow, GatherError> {
        if row_id >= self.rows {
            return Err(GatherError::OutOfRange {
                table: self.id.clone(),
                row_id,
                row_count: self.rows,
                boundary: self.offset + self.payload_bytes(),
            });
        }
        let byte_start = self.offset + row_id * self.row_bytes;
        let payload_end = self.offset + self.payload_bytes();
        if byte_start + self.row_bytes > payload_end {
            return Err(GatherError::PaddingOrBoundary {
                table: self.id.clone(),
                byte_offset: byte_start,
                boundary: payload_end,
            });
        }
        Ok(ResolvedRow {
            table_id: self.id.clone(),
            row_id,
            byte_start,
            byte_len: self.row_bytes,
        })
    }

    /// Reject any direct byte range addressing trailing padding or outside payload.
    pub fn check_payload_range(&self, byte_start: u64, byte_len: u64) -> Result<(), GatherError> {
        let payload_end = self.offset + self.payload_bytes();
        let Some(byte_end) = byte_start.checked_add(byte_len) else {
            return Err(GatherError::PaddingOrBoundary {
                table: self.id.clone(),
                byte_offset: byte_start,
                boundary: payload_end,
            });
        };
        if byte_len == 0 || byte_start < self.offset || byte_end > payload_end {
            return Err(GatherError::PaddingOrBoundary {
                table: self.id.clone(),
                byte_offset: byte_start,
                boundary: payload_end,
            });
        }
        Ok(())
    }
}

/// Checked tuple emitted before any row bytes are read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedRow {
    pub table_id: String,
    pub row_id: u64,
    pub byte_start: u64,
    pub byte_len: u64,
}

impl ResolvedRow {
    /// Aligned page range `[page_start, page_end)` covering this row.
    pub fn page_span(&self, page_bytes: u64) -> (u64, u64) {
        let p_start = (self.byte_start / page_bytes) * page_bytes;
        let p_end = (self.byte_start + self.byte_len).div_ceil(page_bytes) * page_bytes;
        (p_start, p_end)
    }

    pub fn pages_touched(&self, page_bytes: u64) -> u64 {
        let (a, b) = self.page_span(page_bytes);
        (b - a) / page_bytes
    }
}

/// How row gathers read pages. Neither mode promotes a tall table whole by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GatherMode {
    BoundedPageWindow {
        page_bytes: u64,
        window_bytes: u64,
        read_ahead_bytes: u64,
        allow_split: bool,
    },
    /// Virtual mapping mode: a mapping is never evidence of residency or I/O,
    /// requires ingest verification, and bounds working-set and page traffic.
    VerifiedMapping {
        page_bytes: u64,
        working_set_budget_bytes: u64,
        read_ahead_bytes: u64,
        ingest_verified: bool,
    },
}

impl GatherMode {
    pub fn page_bytes(self) -> u64 {
        match self {
            Self::BoundedPageWindow { page_bytes, .. }
            | Self::VerifiedMapping { page_bytes, .. } => page_bytes.max(1),
        }
    }

    pub fn working_set_budget_bytes(self) -> u64 {
        match self {
            Self::BoundedPageWindow { window_bytes, .. } => window_bytes,
            Self::VerifiedMapping {
                working_set_budget_bytes,
                ..
            } => working_set_budget_bytes,
        }
    }

    pub fn read_ahead_bytes(self) -> u64 {
        match self {
            Self::BoundedPageWindow {
                read_ahead_bytes, ..
            }
            | Self::VerifiedMapping {
                read_ahead_bytes, ..
            } => read_ahead_bytes,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitialCacheState {
    Cold,
    Warm,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhysicalCounter {
    Observed(u64),
    Unavailable,
}

/// Recorded gather trace separating logical requests, distinct rows, and physical I/O.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatherTrace {
    pub route: String,
    pub table_id: String,
    pub initial_cache_state: InitialCacheState,
    pub total_requests: u64,
    pub distinct_rows: u64,
    pub logical_requested_bytes: u64,
    pub distinct_useful_bytes: u64,
    pub physical_bytes_read: PhysicalCounter,
    pub fetch_count: u64,
    pub coalesced_spans: Vec<(u64, u64)>,
    pub page_hits: u64,
    pub page_misses: u64,
    pub read_ahead_bytes_fetched: u64,
    pub whole_table_promoted: bool,
}

impl GatherTrace {
    /// IO amplification: physical bytes read / distinct useful bytes.
    /// Undefined denominators or unavailable physical counters return `None`.
    pub fn io_amplification(&self) -> Option<f64> {
        let PhysicalCounter::Observed(phys) = self.physical_bytes_read else {
            return None;
        };
        if self.distinct_useful_bytes == 0 {
            return None;
        }
        Some(phys as f64 / self.distinct_useful_bytes as f64)
    }

    pub fn is_cold_route(&self) -> bool {
        self.page_hits == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GatherError {
    InvalidTable {
        table: String,
        reason: &'static str,
    },
    OutOfRange {
        table: String,
        row_id: u64,
        row_count: u64,
        boundary: u64,
    },
    PaddingOrBoundary {
        table: String,
        byte_offset: u64,
        boundary: u64,
    },
    WindowTooSmall {
        required_bytes: u64,
        window_bytes: u64,
    },
    UnverifiedMapping {
        table: String,
    },
    WholeTablePromotionForbidden {
        table: String,
        table_bytes: u64,
        budget_bytes: u64,
    },
    ReferenceMismatch {
        table: String,
        row_id: u64,
    },
    GatherDisabled {
        table_family: String,
    },
    Io(String),
}

impl fmt::Display for GatherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTable { table, reason } => write!(f, "invalid table {table}: {reason}"),
            Self::OutOfRange {
                table,
                row_id,
                row_count,
                boundary,
            } => write!(
                f,
                "row gather out of range on {table}: row_id={row_id} >= rows={row_count} (boundary={boundary})"
            ),
            Self::PaddingOrBoundary {
                table,
                byte_offset,
                boundary,
            } => write!(
                f,
                "row gather addresses padding or outside {table}: offset={byte_offset} boundary={boundary}"
            ),
            Self::WindowTooSmall {
                required_bytes,
                window_bytes,
            } => write!(
                f,
                "bounded window too small: need {required_bytes} B, window is {window_bytes} B"
            ),
            Self::UnverifiedMapping { table } => {
                write!(f, "virtual mapping on {table} is not ingest-verified")
            }
            Self::WholeTablePromotionForbidden {
                table,
                table_bytes,
                budget_bytes,
            } => write!(
                f,
                "whole-table promotion refused for {table}: {table_bytes} B exceeds budget {budget_bytes} B"
            ),
            Self::ReferenceMismatch { table, row_id } => write!(
                f,
                "row gather disagreed with independent reference on {table} row {row_id}"
            ),
            Self::GatherDisabled { table_family } => {
                write!(f, "row gather disabled for table family {table_family}")
            }
            Self::Io(msg) => write!(f, "row gather I/O error: {msg}"),
        }
    }
}

impl std::error::Error for GatherError {}
