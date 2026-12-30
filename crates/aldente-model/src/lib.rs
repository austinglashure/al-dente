//! What the GUI shows (modules, definitions and the calls between them), the
//! JSON envelope, and the schemas of both. The Rust types here are the source
//! of truth for every JSON shape; see `docs/plan/05-cli.md`.

pub mod cache;
pub mod diagnostic;
pub mod doctor;
pub mod envelope;
pub mod graph;
pub mod id;
pub mod path;
pub mod schema;

pub use diagnostic::{Diagnostic, DiagnosticCode};
pub use envelope::{Envelope, ErrorBody, ErrorCode, ExitCode, ServeInfo, SnapshotInfo, schema_tag};
pub use graph::{
    Affected, Edge, FindResult, GraphPayload, ImpactResult, Location, Neighbor, Node, NodeKind,
    ShowResult,
};
pub use id::{IdError, NodeId};
pub use path::{PathError, PathStyle, RepoPath};
