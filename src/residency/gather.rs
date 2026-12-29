// spec: product-efficiency-07, product-efficiency-08, product-efficiency-09, product-efficiency-10, product-efficiency-11
//! Bounded page-window / verified-mapping row gatherer and independent reference parity gate.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek, SeekFrom};

pub use super::gather_types::{
    GatherError, GatherMode, GatherTrace, InitialCacheState, PhysicalCounter, ResolvedRow,
    TableDescriptor,
};

/// Bounded page-window / verified-mapping row gatherer with LRU page eviction.
pub struct RowGatherer {
    table: TableDescriptor,
    mode: GatherMode,
    pages: BTreeMap<u64, (Box<[u8]>, u64)>,
    used_bytes: u64,
    tick: u64,
    evictions: u64,
}

impl RowGatherer {
    pub fn new(table: TableDescriptor, mode: GatherMode) -> Result<Self, GatherError> {
        if let GatherMode::VerifiedMapping {
            ingest_verified: false,
            ..
        } = mode
        {
            return Err(GatherError::UnverifiedMapping { table: table.id });
        }
        if mode.page_bytes() == 0 {
            return Err(GatherError::InvalidTable {
                table: table.id,
                reason: "page_bytes must be nonzero",
            });
        }
        Ok(Self {
            table,
            mode,
            pages: BTreeMap::new(),
            used_bytes: 0,
            tick: 0,
            evictions: 0,
        })
    }

    pub fn table(&self) -> &TableDescriptor {
        &self.table
    }

    pub fn mode(&self) -> GatherMode {
        self.mode
    }

    pub fn resident_bytes(&self) -> u64 {
        self.used_bytes
    }

    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    pub fn clear_cache(&mut self) {
        self.pages.clear();
        self.used_bytes = 0;
    }

    /// Reject explicit whole-table promotion when the table exceeds the budget.
    pub fn check_no_whole_promotion(&self) -> Result<(), GatherError> {
        let budget = self.mode.working_set_budget_bytes();
        if self.table.nbytes > budget {
            return Err(GatherError::WholeTablePromotionForbidden {
                table: self.table.id.clone(),
                table_bytes: self.table.nbytes,
                budget_bytes: budget,
            });
        }
        Ok(())
    }

    /// Gather all requested rows, validating every ID before performing any read.
    pub fn gather<S: Read + Seek>(
        &mut self,
        route: &str,
        source: &mut S,
        row_ids: &[u64],
        initial_cache_state: InitialCacheState,
        physical_counter_available: bool,
    ) -> Result<(Vec<Vec<u8>>, GatherTrace), GatherError> {
        let mut resolved = Vec::with_capacity(row_ids.len());
        let mut distinct_ids = BTreeSet::new();
        for &rid in row_ids {
            resolved.push(self.table.resolve_row(rid)?);
            distinct_ids.insert(rid);
        }

        let page_bytes = self.mode.page_bytes();
        let budget = self.mode.working_set_budget_bytes();
        let ra = self.mode.read_ahead_bytes();
        let allow_split = match self.mode {
            GatherMode::BoundedPageWindow { allow_split, .. } => allow_split,
            GatherMode::VerifiedMapping { .. } => true,
        };

        for r in &resolved {
            let (p_start, p_end) = r.page_span(page_bytes);
            let span_len = p_end - p_start;
            if span_len > budget && !allow_split {
                return Err(GatherError::WindowTooSmall {
                    required_bytes: span_len,
                    window_bytes: budget,
                });
            }
            if allow_split && page_bytes > budget {
                return Err(GatherError::WindowTooSmall {
                    required_bytes: page_bytes,
                    window_bytes: budget,
                });
            }
        }

        let mut page_hits = 0u64;
        let mut page_misses = 0u64;
        let mut fetch_count = 0u64;
        let mut phys_read = 0u64;
        let mut ra_fetched = 0u64;
        let mut coalesced_spans: Vec<(u64, u64)> = Vec::new();
        let mut missing_pages: BTreeSet<u64> = BTreeSet::new();

        for r in &resolved {
            let (p_start, p_end) = r.page_span(page_bytes);
            let mut p = p_start;
            while p < p_end {
                if self.pages.contains_key(&p) {
                    page_hits += 1;
                } else {
                    page_misses += 1;
                    missing_pages.insert(p);
                }
                p += page_bytes;
            }
        }

        let mut pending: Vec<(u64, u64)> = Vec::new();
        for p in missing_pages {
            let p_end = (p + page_bytes).min(self.table.backing_bytes);
            if let Some(last) = pending.last_mut()
                && last.1 == p
                && (p_end - last.0) <= budget
            {
                last.1 = p_end;
                continue;
            }
            pending.push((p, p_end));
        }

        let max_end = self
            .table
            .offset
            .saturating_add(self.table.nbytes)
            .min(self.table.backing_bytes);
        for (span_start, mut span_end) in pending {
            let orig_end = span_end;
            if ra > 0 {
                let extra = ra.min(budget.saturating_sub(span_end - span_start));
                let target_end = span_end
                    .saturating_add(extra)
                    .min(max_end)
                    .div_ceil(page_bytes)
                    .saturating_mul(page_bytes)
                    .min(self.table.backing_bytes);
                if target_end > span_end && (target_end - span_start) <= budget {
                    span_end = target_end;
                }
            }
            let len = usize::try_from(span_end - span_start)
                .map_err(|_| GatherError::Io("fetch span exceeds usize".into()))?;
            let mut buf = vec![0u8; len];
            source
                .seek(SeekFrom::Start(span_start))
                .map_err(|e| GatherError::Io(e.to_string()))?;
            source
                .read_exact(&mut buf)
                .map_err(|e| GatherError::Io(e.to_string()))?;
            fetch_count += 1;
            phys_read += len as u64;
            ra_fetched += span_end.saturating_sub(orig_end);
            coalesced_spans.push((span_start, span_end));

            let mut off = 0usize;
            let mut page_off = span_start;
            while off < len {
                let chunk = (len - off).min(page_bytes as usize);
                self.insert_page(page_off, buf[off..off + chunk].to_vec().into_boxed_slice());
                off += chunk;
                page_off += page_bytes;
            }
        }

        let mut out = Vec::with_capacity(resolved.len());
        for r in &resolved {
            let mut row = Vec::with_capacity(r.byte_len as usize);
            let mut cur = r.byte_start;
            let end = r.byte_start + r.byte_len;
            while cur < end {
                let p_off = (cur / page_bytes) * page_bytes;
                let in_page = (cur - p_off) as usize;
                let take = ((p_off + page_bytes).min(end) - cur) as usize;
                if let Some((data, tick)) = self.pages.get_mut(&p_off) {
                    self.tick += 1;
                    *tick = self.tick;
                    row.extend_from_slice(&data[in_page..in_page + take]);
                } else {
                    let plen = page_bytes.min(self.table.backing_bytes - p_off) as usize;
                    let mut pbuf = vec![0u8; plen];
                    source
                        .seek(SeekFrom::Start(p_off))
                        .map_err(|e| GatherError::Io(e.to_string()))?;
                    source
                        .read_exact(&mut pbuf)
                        .map_err(|e| GatherError::Io(e.to_string()))?;
                    fetch_count += 1;
                    phys_read += plen as u64;
                    coalesced_spans.push((p_off, p_off + plen as u64));
                    row.extend_from_slice(&pbuf[in_page..in_page + take]);
                    self.insert_page(p_off, pbuf.into_boxed_slice());
                }
                cur += take as u64;
            }
            out.push(row);
        }

        let total_requests = row_ids.len() as u64;
        let distinct_rows = distinct_ids.len() as u64;
        let trace = GatherTrace {
            route: route.to_owned(),
            table_id: self.table.id.clone(),
            initial_cache_state,
            total_requests,
            distinct_rows,
            logical_requested_bytes: total_requests * self.table.row_bytes,
            distinct_useful_bytes: distinct_rows * self.table.row_bytes,
            physical_bytes_read: if physical_counter_available {
                PhysicalCounter::Observed(phys_read)
            } else {
                PhysicalCounter::Unavailable
            },
            fetch_count,
            coalesced_spans,
            page_hits,
            page_misses,
            read_ahead_bytes_fetched: ra_fetched,
            whole_table_promoted: false,
        };
        Ok((out, trace))
    }

    fn insert_page(&mut self, page_off: u64, data: Box<[u8]>) {
        let budget = self.mode.working_set_budget_bytes();
        let len = data.len() as u64;
        if let Some((old, _)) = self.pages.remove(&page_off) {
            self.used_bytes -= old.len() as u64;
        }
        while self.used_bytes + len > budget {
            let Some((&victim, _)) = self.pages.iter().min_by_key(|(_, (_, tick))| *tick) else {
                break;
            };
            if let Some((old, _)) = self.pages.remove(&victim) {
                self.used_bytes -= old.len() as u64;
                self.evictions += 1;
            }
        }
        if len <= budget {
            self.tick += 1;
            self.used_bytes += len;
            self.pages.insert(page_off, (data, self.tick));
        }
    }
}

/// Independent uncached row reference used to verify gather parity before graph use.
pub fn reference_read_rows<S: Read + Seek>(
    table: &TableDescriptor,
    source: &mut S,
    row_ids: &[u64],
) -> Result<Vec<Vec<u8>>, GatherError> {
    let mut resolved = Vec::with_capacity(row_ids.len());
    for &rid in row_ids {
        resolved.push(table.resolve_row(rid)?);
    }
    let mut out = Vec::with_capacity(resolved.len());
    for r in resolved {
        let mut buf = vec![0u8; r.byte_len as usize];
        source
            .seek(SeekFrom::Start(r.byte_start))
            .map_err(|e| GatherError::Io(e.to_string()))?;
        source
            .read_exact(&mut buf)
            .map_err(|e| GatherError::Io(e.to_string()))?;
        out.push(buf);
    }
    Ok(out)
}

/// Parity gate that disables a table family permanently on any reference disagreement.
#[derive(Default)]
pub struct GatherParityGate {
    disabled_families: BTreeSet<String>,
}

impl GatherParityGate {
    pub fn is_disabled(&self, family: &str) -> bool {
        self.disabled_families.contains(family)
    }

    /// Compare engine rows against independent reference rows; disable family on mismatch.
    pub fn verify_rows(
        &mut self,
        table: &TableDescriptor,
        row_ids: &[u64],
        engine_rows: &[Vec<u8>],
        reference_rows: &[Vec<u8>],
    ) -> Result<(), GatherError> {
        if self.is_disabled(&table.family) {
            return Err(GatherError::GatherDisabled {
                table_family: table.family.clone(),
            });
        }
        if engine_rows.len() != reference_rows.len() || engine_rows.len() != row_ids.len() {
            self.disabled_families.insert(table.family.clone());
            return Err(GatherError::ReferenceMismatch {
                table: table.id.clone(),
                row_id: row_ids.first().copied().unwrap_or(0),
            });
        }
        for ((&rid, eng), ref_row) in row_ids.iter().zip(engine_rows).zip(reference_rows) {
            if eng != ref_row {
                self.disabled_families.insert(table.family.clone());
                return Err(GatherError::ReferenceMismatch {
                    table: table.id.clone(),
                    row_id: rid,
                });
            }
        }
        Ok(())
    }
}
