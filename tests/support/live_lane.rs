//! Live-lane policy core: pin, grant and budget for direct-inference tests.
//!
//! A live lane is a test that can only pass on the real cell it names: a held
//! GGUF artifact, or a CUDA device. The default suite must never need either.
//! Every such test is `#[ignore]`d with a `live-lane LQ-nnn` marker and has
//! exactly one row in `tests/live-lane.json`; `tests/live_lane_policy.rs` is
//! the always-run enforcement.
//!
//! [`plan`] is the fail-closed core. A missing environment variable, an
//! artifact whose size or SHA-256 is not the pinned one, an unknown row, cell
//! or pin, a row that is not opt-in, a cell whose backend is not compiled in,
//! or a manifest that does not parse all return [`Refusal`] and no [`Grant`].
//! [`acquire`] renders exactly one machine-readable `LIVE` row for the
//! attempt, whether it was granted or refused.
//!
//! This module names no artifact path itself and selects no device: it reads
//! the environment and the pinned identity, and it refuses rather than
//! guessing. The always-run policy test compiles it today; a live test adopts
//! it when the row moves to an invocation. A grant is not evidence that the
//! cell ran.

#![allow(dead_code)] // Shared by test binaries that use only part of the policy.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The marker that must open every live test's `#[ignore]` reason.
pub const MARKER: &str = "live-lane";

/// The one manifest, embedded so a test cannot read a different file.
pub const MANIFEST: &str = include_str!("../live-lane.json");

/// The only manifest schema this module understands.
pub const SCHEMA: &str = "rustilio-live-lane/v1";

/// A pinned artifact: the environment variable that names a local copy, and
/// the identity that copy must have before a lane may use it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub id: String,
    pub env: String,
    pub bytes: u64,
    pub sha256: String,
}

/// A qualification cell. A cell with a backend other than `cpu` must declare
/// the Cargo feature that compiles that backend in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub id: String,
    pub backend: String,
    pub feature: Option<String>,
    pub status: String,
    pub blocker: String,
}

/// The spend a row authorises, declared in the manifest rather than chosen by
/// the test. Both limits are positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    max_tokens: u64,
    max_seconds: u64,
}

impl Budget {
    /// A budget is valid only with a positive token and time limit.
    pub fn new(max_tokens: u64, max_seconds: u64) -> Result<Self, Refusal> {
        if max_tokens == 0 {
            return Err(Refusal::Manifest {
                problem: "a budget's max_tokens must be positive".to_string(),
            });
        }
        if max_seconds == 0 {
            return Err(Refusal::Manifest {
                problem: "a budget's max_seconds must be positive".to_string(),
            });
        }
        Ok(Self {
            max_tokens,
            max_seconds,
        })
    }

    pub fn max_tokens(&self) -> u64 {
        self.max_tokens
    }

    pub fn max_seconds(&self) -> u64 {
        self.max_seconds
    }
}

/// One manifest row: the single test it covers, the pin and cell it needs, and
/// the blocker that keeps it opt-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub file: String,
    pub test: String,
    /// The artifact pin this row needs, or `None` for a device-only row.
    pub pin: Option<String>,
    pub cell: String,
    pub opt_in: bool,
    pub blocker: String,
    pub budget: Budget,
}

/// The parsed manifest. `parse` rejects a duplicate id, a dangling reference,
/// an unknown backend or a non-opt-in row, so a well-formed manifest is the
/// only one this type can hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub pins: Vec<Pin>,
    pub cells: Vec<Cell>,
    pub rows: Vec<Row>,
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, Refusal> {
        let root: Value = serde_json::from_str(text).map_err(|failure| Refusal::Manifest {
            problem: format!("tests/live-lane.json is not JSON: {failure}"),
        })?;
        let schema = text_at(&root, "schema", "manifest")?;
        if schema != SCHEMA {
            return Err(Refusal::Manifest {
                problem: format!("manifest.schema is {schema:?}, expected {SCHEMA:?}"),
            });
        }

        let mut pins = Vec::new();
        for (index, entry) in array_at(&root, "pins", "manifest")?.iter().enumerate() {
            let at = format!("manifest.pins[{index}]");
            let pin = Pin {
                id: text_at(entry, "id", &at)?.to_string(),
                env: text_at(entry, "env", &at)?.to_string(),
                bytes: number_at(entry, "bytes", &at)?,
                sha256: text_at(entry, "sha256", &at)?.to_ascii_lowercase(),
            };
            if !pin.env.starts_with("RUSTILIO_") {
                return Err(Refusal::Manifest {
                    problem: format!("{at}.env must be a RUSTILIO_ variable, found {:?}", pin.env),
                });
            }
            if pin.bytes == 0 {
                return Err(Refusal::Manifest {
                    problem: format!("{at}.bytes must be positive"),
                });
            }
            if pin.sha256.len() != 64 || !pin.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(Refusal::Manifest {
                    problem: format!("{at}.sha256 must be 64 hex digits"),
                });
            }
            if pins.iter().any(|other: &Pin| other.id == pin.id) {
                return Err(Refusal::Manifest {
                    problem: format!("{at}.id duplicates {:?}", pin.id),
                });
            }
            pins.push(pin);
        }

        let mut cells = Vec::new();
        for (index, entry) in array_at(&root, "cells", "manifest")?.iter().enumerate() {
            let at = format!("manifest.cells[{index}]");
            let feature = entry
                .get("feature")
                .filter(|value| !value.is_null())
                .map(|value| {
                    value
                        .as_str()
                        .map(str::to_string)
                        .ok_or_else(|| Refusal::Manifest {
                            problem: format!("{at}.feature must be a string or null"),
                        })
                })
                .transpose()?;
            let cell = Cell {
                id: text_at(entry, "id", &at)?.to_string(),
                backend: text_at(entry, "backend", &at)?.to_string(),
                feature,
                status: text_at(entry, "status", &at)?.to_string(),
                blocker: text_at(entry, "blocker", &at)?.to_string(),
            };
            match cell.backend.as_str() {
                "cpu" => {}
                "cuda" => {
                    if cell.feature.as_deref() != Some("cuda") {
                        return Err(Refusal::Manifest {
                            problem: format!(
                                "{at} is a cuda cell and must declare feature \"cuda\""
                            ),
                        });
                    }
                }
                other => {
                    return Err(Refusal::Manifest {
                        problem: format!("{at}.backend {other:?} is not cpu or cuda"),
                    });
                }
            }
            if cells.iter().any(|other: &Cell| other.id == cell.id) {
                return Err(Refusal::Manifest {
                    problem: format!("{at}.id duplicates {:?}", cell.id),
                });
            }
            cells.push(cell);
        }

        let mut rows = Vec::new();
        for (index, entry) in array_at(&root, "rows", "manifest")?.iter().enumerate() {
            let at = format!("manifest.rows[{index}]");
            let budget_at = format!("{at}.budget");
            let budget = entry.get("budget").ok_or_else(|| Refusal::Manifest {
                problem: format!("{budget_at} is missing"),
            })?;
            let row = Row {
                id: text_at(entry, "id", &at)?.to_string(),
                file: text_at(entry, "file", &at)?.to_string(),
                test: text_at(entry, "test", &at)?.to_string(),
                pin: optional_text(entry, "pin", &at)?,
                cell: text_at(entry, "cell", &at)?.to_string(),
                opt_in: entry
                    .get("opt_in")
                    .and_then(Value::as_bool)
                    .ok_or_else(|| Refusal::Manifest {
                        problem: format!("{at}.opt_in must be a boolean"),
                    })?,
                blocker: text_at(entry, "blocker", &at)?.to_string(),
                budget: Budget::new(
                    number_at(budget, "max_tokens", &budget_at)?,
                    number_at(budget, "max_seconds", &budget_at)?,
                )?,
            };
            if !row.opt_in || row.blocker.trim().is_empty() {
                return Err(Refusal::Manifest {
                    problem: format!("{at} must be opt-in and name its blocker"),
                });
            }
            if rows.iter().any(|other: &Row| other.id == row.id) {
                return Err(Refusal::Manifest {
                    problem: format!("{at}.id duplicates {:?}", row.id),
                });
            }
            if let Some(pin) = &row.pin
                && !pins.iter().any(|declared| declared.id == *pin)
            {
                return Err(Refusal::Manifest {
                    problem: format!("{at}.pin {pin:?} is not declared"),
                });
            }
            if !cells.iter().any(|cell| cell.id == row.cell) {
                return Err(Refusal::Manifest {
                    problem: format!("{at}.cell {:?} is not declared", row.cell),
                });
            }
            rows.push(row);
        }

        Ok(Self { pins, cells, rows })
    }

    pub fn pin(&self, id: &str) -> Option<&Pin> {
        self.pins.iter().find(|pin| pin.id == id)
    }

    pub fn cell(&self, id: &str) -> Option<&Cell> {
        self.cells.iter().find(|cell| cell.id == id)
    }

    pub fn row(&self, id: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row.id == id)
    }
}

fn text_at<'a>(value: &'a Value, key: &str, at: &str) -> Result<&'a str, Refusal> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| Refusal::Manifest {
            problem: format!("{at}.{key} must be a non-empty string"),
        })
}

fn number_at(value: &Value, key: &str, at: &str) -> Result<u64, Refusal> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| Refusal::Manifest {
            problem: format!("{at}.{key} must be a non-negative integer"),
        })
}

fn optional_text(value: &Value, key: &str, at: &str) -> Result<Option<String>, Refusal> {
    match value.get(key) {
        // The key must be present: a row states `null` when it needs no pin,
        // so an omitted pin is a manifest defect rather than a silent device
        // row.
        None => Err(Refusal::Manifest {
            problem: format!("{at}.{key} must be present (a string or null)"),
        }),
        Some(Value::Null) => Ok(None),
        Some(Value::String(text)) if !text.trim().is_empty() => Ok(Some(text.clone())),
        Some(_) => Err(Refusal::Manifest {
            problem: format!("{at}.{key} must be a non-empty string or null"),
        }),
    }
}

fn array_at<'a>(value: &'a Value, key: &str, at: &str) -> Result<&'a Vec<Value>, Refusal> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| Refusal::Manifest {
            problem: format!("{at}.{key} must be an array"),
        })
}

/// The parse of the embedded manifest. A test that cannot parse it has no row
/// to grant.
pub fn manifest() -> Result<Manifest, Refusal> {
    Manifest::parse(MANIFEST)
}

/// Where a plan looks for the environment, the artifact bytes and the compiled
/// feature set. The host is one implementation; a policy test injects a fake so
/// every refusal path is proven offline, with no model and no device.
pub trait Sources {
    fn env(&self, name: &str) -> Option<String>;
    /// Size and lowercase hex SHA-256 of the file at `path`.
    fn digest(&self, path: &Path) -> Result<(u64, String), String>;
    fn feature_enabled(&self, feature: &str) -> bool;
}

/// The real environment, filesystem and compile-time feature set.
pub struct HostSources;

impl Sources for HostSources {
    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn digest(&self, path: &Path) -> Result<(u64, String), String> {
        let mut file = File::open(path).map_err(|failure| failure.to_string())?;
        let mut hasher = Sha256::new();
        let mut bytes = 0u64;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = file
                .read(&mut buffer)
                .map_err(|failure| failure.to_string())?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            bytes += read as u64;
        }
        Ok((bytes, format!("{:x}", hasher.finalize())))
    }

    fn feature_enabled(&self, feature: &str) -> bool {
        match feature {
            "cuda" => cfg!(feature = "cuda"),
            // An unknown feature is not assumed present: that is fail-closed.
            _ => false,
        }
    }
}

/// What a plan needs: the row, the cell it names, the pin, the local artifact,
/// and the spend the row authorises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub row: Row,
    pub cell: Cell,
    pub pin: Option<Pin>,
    pub artifact: Option<PathBuf>,
    pub observed_bytes: Option<u64>,
    pub observed_sha256: Option<String>,
}

impl Grant {
    pub fn budget(&self) -> Budget {
        self.row.budget
    }

    /// The one machine-readable row a granted attempt emits.
    pub fn live_line(&self) -> String {
        let pin = self.pin.as_ref().map_or("none", |pin| pin.id.as_str());
        let bytes = self
            .observed_bytes
            .map_or_else(|| "none".to_string(), |bytes| bytes.to_string());
        let sha256 = self.observed_sha256.as_deref().unwrap_or("none");
        format!(
            "LIVE row={} status=GRANTED pin={} cell={} backend={} artifact_bytes={} artifact_sha256={} budget_tokens={} budget_seconds={}",
            self.row.id,
            pin,
            self.cell.id,
            self.cell.backend,
            bytes,
            sha256,
            self.budget().max_tokens(),
            self.budget().max_seconds()
        )
    }
}

/// Why a grant was refused. Each variant is a distinct, testable failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    UnknownRow {
        row: String,
    },
    UnknownPin {
        pin: String,
    },
    UnknownCell {
        cell: String,
    },
    NotOptIn {
        row: String,
    },
    MissingEnv {
        env: String,
    },
    ArtifactUnreadable {
        path: String,
        problem: String,
    },
    ArtifactMismatch {
        pin: String,
        expected_bytes: u64,
        actual_bytes: u64,
        expected_sha256: String,
        actual_sha256: String,
    },
    BackendWithoutFeature {
        backend: String,
        feature: String,
    },
    Manifest {
        problem: String,
    },
}

impl Refusal {
    /// The stable token a machine reads after `reason=`.
    pub fn code(&self) -> &'static str {
        match self {
            Refusal::UnknownRow { .. } => "unknown-row",
            Refusal::UnknownPin { .. } => "unknown-pin",
            Refusal::UnknownCell { .. } => "unknown-cell",
            Refusal::NotOptIn { .. } => "not-opt-in",
            Refusal::MissingEnv { .. } => "missing-env",
            Refusal::ArtifactUnreadable { .. } => "artifact-unreadable",
            Refusal::ArtifactMismatch { .. } => "artifact-mismatch",
            Refusal::BackendWithoutFeature { .. } => "backend-without-feature",
            Refusal::Manifest { .. } => "manifest-invalid",
        }
    }

    /// The one machine-readable row a refused attempt emits.
    pub fn live_line(&self, requested_row: &str) -> String {
        format!(
            "LIVE row={} status=REFUSED reason={}",
            token(requested_row),
            self.code()
        )
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::UnknownRow { row } => write!(f, "no live-lane row is named {row:?}"),
            Refusal::UnknownPin { pin } => write!(f, "the row names an undeclared pin {pin:?}"),
            Refusal::UnknownCell { cell } => write!(f, "the row names an undeclared cell {cell:?}"),
            Refusal::NotOptIn { row } => write!(f, "row {row:?} is not opt-in"),
            Refusal::MissingEnv { env } => {
                write!(f, "{env} is not set, so no artifact is named")
            }
            Refusal::ArtifactUnreadable { path, problem } => {
                write!(f, "the artifact at {path} cannot be read: {problem}")
            }
            Refusal::ArtifactMismatch {
                pin,
                expected_bytes,
                actual_bytes,
                expected_sha256,
                actual_sha256,
            } => write!(
                f,
                "the artifact is not pin {pin}: {actual_bytes} bytes / {actual_sha256}, expected {expected_bytes} bytes / {expected_sha256}"
            ),
            Refusal::BackendWithoutFeature { backend, feature } => write!(
                f,
                "cell backend {backend:?} needs Cargo feature {feature:?}, which is not compiled in"
            ),
            Refusal::Manifest { problem } => {
                write!(f, "the live-lane manifest is invalid: {problem}")
            }
        }
    }
}

/// One token for a `LIVE` row: no space, no quote, no newline.
fn token(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "unknown".to_string()
    } else {
        cleaned
    }
}

/// The fail-closed core: resolve a manifest row to a verified grant. Nothing is
/// printed and nothing is executed.
pub fn plan(manifest: &Manifest, row_id: &str, sources: &dyn Sources) -> Result<Grant, Refusal> {
    let row = manifest.row(row_id).ok_or_else(|| Refusal::UnknownRow {
        row: row_id.to_string(),
    })?;
    if !row.opt_in {
        return Err(Refusal::NotOptIn {
            row: row.id.clone(),
        });
    }
    let pin = match &row.pin {
        Some(id) => Some(
            manifest
                .pin(id)
                .ok_or_else(|| Refusal::UnknownPin { pin: id.clone() })?,
        ),
        None => None,
    };
    let cell = manifest
        .cell(&row.cell)
        .ok_or_else(|| Refusal::UnknownCell {
            cell: row.cell.clone(),
        })?;
    if let Some(feature) = &cell.feature
        && !sources.feature_enabled(feature)
    {
        return Err(Refusal::BackendWithoutFeature {
            backend: cell.backend.clone(),
            feature: feature.clone(),
        });
    }
    let Some(pin) = pin else {
        return Ok(Grant {
            row: row.clone(),
            cell: cell.clone(),
            pin: None,
            artifact: None,
            observed_bytes: None,
            observed_sha256: None,
        });
    };
    let artifact = sources
        .env(&pin.env)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| Refusal::MissingEnv {
            env: pin.env.clone(),
        })?;
    let artifact = PathBuf::from(artifact);
    let (bytes, sha256) =
        sources
            .digest(&artifact)
            .map_err(|problem| Refusal::ArtifactUnreadable {
                path: artifact.display().to_string(),
                problem,
            })?;
    if bytes != pin.bytes || !sha256.eq_ignore_ascii_case(&pin.sha256) {
        return Err(Refusal::ArtifactMismatch {
            pin: pin.id.clone(),
            expected_bytes: pin.bytes,
            actual_bytes: bytes,
            expected_sha256: pin.sha256.clone(),
            actual_sha256: sha256,
        });
    }
    Ok(Grant {
        row: row.clone(),
        cell: cell.clone(),
        pin: Some(pin.clone()),
        artifact: Some(artifact),
        observed_bytes: Some(bytes),
        observed_sha256: Some(sha256.to_ascii_lowercase()),
    })
}

/// Resolve a row against the host and emit exactly one `LIVE` row: `GRANTED`
/// with the verified identity, or `REFUSED` with its reason code. A refusal is
/// returned, never swallowed, so a live test fails closed.
pub fn acquire(row_id: &str) -> Result<Grant, Refusal> {
    let outcome = manifest().and_then(|manifest| plan(&manifest, row_id, &HostSources));
    match &outcome {
        Ok(grant) => println!("{}", grant.live_line()),
        Err(refusal) => println!("{}", refusal.live_line(row_id)),
    }
    outcome
}
