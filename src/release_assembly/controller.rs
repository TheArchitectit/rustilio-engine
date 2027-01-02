// spec: product-release-07
//! Offline packaged operator-control controller (TK-0081).
//!
//! Exercises pinned runtime and model identity, offline launch without
//! download, model selection, start/stop, status, pre-allocation fit/reject,
//! logs, restart preserving persisted state, and rollback preserving the exact
//! prior package without silently substituting another model or backend.

use crate::graph_state::admission::{Budget, Demand, Occupancy, close};
use crate::release_assembly::AssemblyError;
use crate::release_assembly::pin_verify::{
    read_state, validate_package, verify_model_pin, write_state_atomic,
};
use std::fs;
use std::path::{Path, PathBuf};

/// Product backend families permitted in a packaged release. CPU is rejected
/// at validation because CPU is an oracle only (D-LI-06).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductBackendKind {
    GpuCuda,
    GpuVulkan,
    /// Explicitly rejected on product paths; present so tests can prove refusal.
    CpuForbidden,
}

impl ProductBackendKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::GpuCuda => "gpu-cuda",
            Self::GpuVulkan => "gpu-vulkan",
            Self::CpuForbidden => "cpu-forbidden",
        }
    }
}

/// Pinned product backend identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackendPin {
    pub kind: ProductBackendKind,
    pub device_id: String,
    pub driver_lane: String,
}

impl BackendPin {
    pub fn summary(&self) -> String {
        format!(
            "{}:{}:{}",
            self.kind.label(),
            self.device_id,
            self.driver_lane
        )
    }

    pub fn validate(&self) -> Result<(), AssemblyError> {
        if self.kind == ProductBackendKind::CpuForbidden {
            return Err(AssemblyError::CpuProductFallbackForbidden {
                context: "packaged backend pin",
            });
        }
        if self.device_id.trim().is_empty() || self.driver_lane.trim().is_empty() {
            return Err(AssemblyError::IdentityMismatch {
                target: "backend".to_owned(),
                detail: "device_id and driver_lane must be non-empty".to_owned(),
            });
        }
        Ok(())
    }
}

/// Pinned runtime binary identity inside an offline release package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimePin {
    pub version: String,
    pub binary_path: PathBuf,
    pub binary_sha256: String,
}

/// Pinned model artifact identity and resource demand inside an offline package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelPin {
    pub model_id: String,
    pub artifact_path: PathBuf,
    pub expected_dev: u64,
    pub expected_ino: u64,
    pub expected_len: u64,
    pub expected_sha256: String,
    pub required_demand: Demand,
}

/// Complete offline release package specification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageSpec {
    pub package_id: String,
    pub runtime: RuntimePin,
    pub backend: BackendPin,
    pub models: Vec<ModelPin>,
    pub default_model_id: String,
    pub budget: Budget,
    pub offline_only: bool,
}

/// Observed service lifecycle state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceState {
    Stopped,
    Running,
}

impl ServiceState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Running => "running",
        }
    }
}

/// Observed operator status snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusSnapshot {
    pub package_id: String,
    pub runtime_version: String,
    pub runtime_sha256: String,
    pub selected_model_id: String,
    pub selected_model_sha256: String,
    pub backend: BackendPin,
    pub state: ServiceState,
    pub admitted_occupancy: Option<Occupancy>,
    pub allocations_performed: u64,
    pub restart_count: u64,
    pub previous_package_id: Option<String>,
}

/// Structured log entry recording every operator control action and outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub seq: u64,
    pub action: String,
    pub package_id: String,
    pub model_id: String,
    pub backend: String,
    pub outcome: String,
}

/// Offline packaged operator-control state machine backed by atomic on-disk state.
pub struct OperatorPackageControl {
    state_dir: PathBuf,
    active: PackageSpec,
    previous: Option<PackageSpec>,
    previous_selected_model_id: Option<String>,
    selected_model_id: String,
    state: ServiceState,
    admitted_occupancy: Option<Occupancy>,
    allocations_performed: u64,
    restart_count: u64,
    logs: Vec<LogEntry>,
}

impl OperatorPackageControl {
    /// Install an offline package into `state_dir`, verifying runtime and model
    /// pins without any network or download path. Leaves service stopped.
    pub fn install(
        state_dir: impl AsRef<Path>,
        package: PackageSpec,
    ) -> Result<Self, AssemblyError> {
        validate_package(&package)?;
        let state_dir = state_dir.as_ref().to_path_buf();
        fs::create_dir_all(&state_dir).map_err(|e| AssemblyError::Io {
            op: "create state_dir",
            detail: e.to_string(),
        })?;
        let selected_model_id = package.default_model_id.clone();
        let mut ctrl = Self {
            state_dir,
            active: package,
            previous: None,
            previous_selected_model_id: None,
            selected_model_id,
            state: ServiceState::Stopped,
            admitted_occupancy: None,
            allocations_performed: 0,
            restart_count: 0,
            logs: Vec::new(),
        };
        ctrl.persist_state()?;
        ctrl.record_log("install", "ok");
        Ok(ctrl)
    }

    /// Upgrade to a new offline package while preserving the exact prior package
    /// and its selected model for rollback.
    pub fn upgrade(&mut self, next_package: PackageSpec) -> Result<(), AssemblyError> {
        validate_package(&next_package)?;
        if self.state == ServiceState::Running {
            self.stop()?;
        }
        let prior = std::mem::replace(&mut self.active, next_package);
        let prior_model = std::mem::replace(
            &mut self.selected_model_id,
            self.active.default_model_id.clone(),
        );
        self.previous = Some(prior);
        self.previous_selected_model_id = Some(prior_model);
        self.persist_state()?;
        self.record_log("upgrade", "ok");
        Ok(())
    }

    /// Select one pinned model from the active package after re-verifying its
    /// on-disk identity.
    pub fn select_model(&mut self, model_id: &str) -> Result<(), AssemblyError> {
        let model = self
            .active
            .models
            .iter()
            .find(|m| m.model_id == model_id)
            .ok_or_else(|| AssemblyError::UnknownModel {
                model_id: model_id.to_owned(),
            })?;
        verify_model_pin(model)?;
        self.selected_model_id = model.model_id.clone();
        self.persist_state()?;
        self.record_log("select_model", "ok");
        Ok(())
    }

    /// Pre-allocation fit/reject check using the P3.2a resource admission contract.
    pub fn check_fit(&self) -> Result<Occupancy, AssemblyError> {
        let model = self.selected_model()?;
        close(&self.active.budget, &model.required_demand).map_err(|error| {
            AssemblyError::FitRejected {
                model_id: model.model_id.clone(),
                error,
            }
        })
    }

    /// Start the packaged runtime offline: re-verifies runtime and model pins,
    /// checks fit BEFORE allocation, and refuses over-budget configs cleanly.
    pub fn start(&mut self) -> Result<Occupancy, AssemblyError> {
        validate_package(&self.active)?;
        let model = self.selected_model()?.clone();
        verify_model_pin(&model)?;
        let occupancy = match self.check_fit() {
            Ok(occ) => occ,
            Err(err) => {
                self.record_log("start", &format!("rejected: {err}"));
                return Err(err);
            }
        };
        self.allocations_performed += 1;
        self.state = ServiceState::Running;
        self.admitted_occupancy = Some(occupancy);
        self.persist_state()?;
        self.record_log("start", "running");
        Ok(occupancy)
    }

    /// Stop the packaged runtime and release active occupancy.
    pub fn stop(&mut self) -> Result<(), AssemblyError> {
        self.state = ServiceState::Stopped;
        self.admitted_occupancy = None;
        self.persist_state()?;
        self.record_log("stop", "stopped");
        Ok(())
    }

    /// Restart the runtime, verifying persisted state on disk matches the active
    /// package, selected model, and backend pin before re-admitting.
    pub fn restart(&mut self) -> Result<Occupancy, AssemblyError> {
        let saved = read_state(&self.state_file_path())?;
        if saved.package_id != self.active.package_id {
            return Err(AssemblyError::RestartStateLost {
                detail: format!(
                    "persisted package_id {} does not match active {}",
                    saved.package_id, self.active.package_id
                ),
            });
        }
        if saved.selected_model_id != self.selected_model_id {
            return Err(AssemblyError::SilentSubstitution {
                field: "model",
                expected: self.selected_model_id.clone(),
                observed: saved.selected_model_id,
            });
        }
        let expected_backend = self.active.backend.summary();
        if saved.backend_summary != expected_backend {
            return Err(AssemblyError::SilentSubstitution {
                field: "backend",
                expected: expected_backend,
                observed: saved.backend_summary,
            });
        }
        if self.state == ServiceState::Running {
            self.stop()?;
        }
        self.restart_count += 1;
        let occ = self.start()?;
        self.record_log("restart", "running");
        Ok(occ)
    }

    /// Roll back to the exact retained prior package, refusing if no prior
    /// package exists or if model or backend would silently substitute.
    pub fn rollback(
        &mut self,
        expected_prior_model_id: &str,
        expected_prior_backend: &BackendPin,
    ) -> Result<StatusSnapshot, AssemblyError> {
        let prior = self
            .previous
            .as_ref()
            .ok_or(AssemblyError::NoPriorPackage)?
            .clone();
        let prior_model_id = self
            .previous_selected_model_id
            .clone()
            .unwrap_or_else(|| prior.default_model_id.clone());

        if prior_model_id != expected_prior_model_id {
            self.record_log("rollback", "refused: model substitution");
            return Err(AssemblyError::SilentSubstitution {
                field: "model",
                expected: expected_prior_model_id.to_owned(),
                observed: prior_model_id,
            });
        }
        if &prior.backend != expected_prior_backend {
            self.record_log("rollback", "refused: backend substitution");
            return Err(AssemblyError::SilentSubstitution {
                field: "backend",
                expected: expected_prior_backend.summary(),
                observed: prior.backend.summary(),
            });
        }
        validate_package(&prior)?;
        if self.state == ServiceState::Running {
            self.stop()?;
        }
        self.active = prior;
        self.selected_model_id = prior_model_id;
        self.previous = None;
        self.previous_selected_model_id = None;
        self.persist_state()?;
        self.start()?;
        self.record_log("rollback", "restored-and-running");
        Ok(self.status())
    }

    /// Observe current status snapshot matching active runtime and model pins.
    pub fn status(&self) -> StatusSnapshot {
        let selected_sha = self
            .selected_model()
            .map(|m| m.expected_sha256.clone())
            .unwrap_or_default();
        StatusSnapshot {
            package_id: self.active.package_id.clone(),
            runtime_version: self.active.runtime.version.clone(),
            runtime_sha256: self.active.runtime.binary_sha256.clone(),
            selected_model_id: self.selected_model_id.clone(),
            selected_model_sha256: selected_sha,
            backend: self.active.backend.clone(),
            state: self.state,
            admitted_occupancy: self.admitted_occupancy,
            allocations_performed: self.allocations_performed,
            restart_count: self.restart_count,
            previous_package_id: self.previous.as_ref().map(|p| p.package_id.clone()),
        }
    }

    /// Observe the full operator control log trail.
    pub fn logs(&self) -> &[LogEntry] {
        &self.logs
    }

    /// Path of the persisted operator state file inside `state_dir`.
    pub fn state_file_path(&self) -> PathBuf {
        self.state_dir.join("package_state.kv")
    }

    fn selected_model(&self) -> Result<&ModelPin, AssemblyError> {
        self.active
            .models
            .iter()
            .find(|m| m.model_id == self.selected_model_id)
            .ok_or_else(|| AssemblyError::UnknownModel {
                model_id: self.selected_model_id.clone(),
            })
    }

    fn record_log(&mut self, action: &str, outcome: &str) {
        let seq = self.logs.len() as u64 + 1;
        self.logs.push(LogEntry {
            seq,
            action: action.to_owned(),
            package_id: self.active.package_id.clone(),
            model_id: self.selected_model_id.clone(),
            backend: self.active.backend.summary(),
            outcome: outcome.to_owned(),
        });
    }

    fn persist_state(&self) -> Result<(), AssemblyError> {
        write_state_atomic(
            &self.state_dir,
            &self.state_file_path(),
            &self.active.package_id,
            &self.selected_model_id,
            &self.active.backend.summary(),
            self.state.label(),
        )
    }
}
