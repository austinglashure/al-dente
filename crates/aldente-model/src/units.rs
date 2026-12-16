//! The `data` shape of `aldente units`: build units, their source roots and
//! what the file walk skipped.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::diagnostic::Diagnostic;
use crate::id::NodeId;
use crate::kinds::Lang;
use crate::path::RepoPath;

/// Units sorted by directory, diagnostics sorted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(transform = crate::schema::all_keys_required)]
pub struct UnitsReport {
    /// Whether the target is inside a git repository; false means the target
    /// directory itself was used as the root.
    pub git: bool,
    pub units: Vec<UnitInfo>,
    pub diagnostics: Vec<Diagnostic>,
}

/// One build unit: a directory owning one or more manifests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(transform = crate::schema::all_keys_required)]
pub struct UnitInfo {
    /// `unit:<dir>`.
    pub id: NodeId,
    pub dir: RepoPath,
    /// Manifest file names in this directory, sorted, e.g. `["deps.edn"]`.
    /// Empty for the implicit root unit.
    pub manifests: Vec<String>,
    /// Languages of the source files the unit owns.
    pub langs: BTreeSet<Lang>,
    /// Sorted by path.
    pub roots: Vec<SourceRoot>,
    /// Has an entry point declared in a manifest or a `Dockerfile`.
    pub service: bool,
    /// Entry-point symbols declared in manifests (`app.main/init`), sorted.
    pub entry_points: Vec<String>,
    /// Declared Maven dependencies of all the unit's manifests, sorted.
    pub deps: Vec<DeclaredDep>,
    /// Number of source files the unit owns that lie under its roots.
    pub files: usize,
}

/// A Maven dependency as a manifest declares it (names and version strings
/// only; the dependency model is Phase 7).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(transform = crate::schema::all_keys_required)]
pub struct DeclaredDep {
    /// `group/artifact`; a bare `reagent` is `reagent/reagent`.
    pub coord: String,
    /// `:mvn/version` or the Leiningen version string; null for git and
    /// local dependencies.
    pub version: Option<String>,
    /// A deps.edn `:local/root` path as written, relative to the manifest's
    /// directory (`../../libs/common`); null otherwise.
    #[serde(default)]
    pub local: Option<String>,
}

/// A source or test root of a unit.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(transform = crate::schema::all_keys_required)]
pub struct SourceRoot {
    /// Repository-relative.
    pub path: RepoPath,
    pub kind: RootKind,
    /// The manifest that declared it; null for fallback roots and for roots
    /// inferred from a file's `ns` form (those also get an `inferred-root` diagnostic).
    pub manifest: Option<String>,
    /// The deps.edn alias or Leiningen profile that adds it, without the colon.
    pub alias: Option<String>,
}

/// Whether a root holds tests.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum RootKind {
    Source,
    Test,
}
