//! The JSON envelope every `--json` command and API response uses, plus
//! error and exit codes. See `docs/plan/05-cli.md`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Process exit codes. The numbers are part of the CLI contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ExitCode {
    Success = 0,
    Internal = 1,
    Usage = 2,
    /// No such node.
    NotFound = 3,
    ToolMissing = 5,
}

impl ExitCode {
    /// The numeric process exit code.
    ///
    /// Example: `ExitCode::ToolMissing.code()` is `5`.
    pub fn code(self) -> u8 {
        self as u8
    }
}

/// The machine-readable kind of a failed command.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    Internal,
    Usage,
    NotFound,
    ToolMissing,
}

impl ErrorCode {
    /// The exit code a command failing this way returns.
    ///
    /// Example: `ErrorCode::NotFound.exit_code()` is `ExitCode::NotFound` (3).
    pub fn exit_code(self) -> ExitCode {
        match self {
            ErrorCode::Internal => ExitCode::Internal,
            ErrorCode::Usage => ExitCode::Usage,
            ErrorCode::NotFound => ExitCode::NotFound,
            ErrorCode::ToolMissing => ExitCode::ToolMissing,
        }
    }
}

/// The `error` field of a failed envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ErrorBody {
    pub code: ErrorCode,
    pub message: String,
}

/// Which index a result came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(transform = crate::schema::all_keys_required)]
pub struct SnapshotInfo {
    pub key: String,
    pub repo: String,
    pub rev: Option<String>,
    /// Leña and its version, e.g. `lena 0.3.0`.
    pub analyzer: String,
}

/// The envelope around every JSON result. All keys are always present;
/// `snapshot` is null for commands that do not read an index (e.g. `schema`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(transform = crate::schema::all_keys_required)]
pub struct Envelope<T> {
    /// `aldente/<name>/v<version>`, e.g. `aldente/graph/v2`.
    pub schema: String,
    pub ok: bool,
    pub snapshot: Option<SnapshotInfo>,
    pub data: Option<T>,
    pub error: Option<ErrorBody>,
}

/// What `aldente --json` prints once the server listens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(transform = crate::schema::all_keys_required)]
pub struct ServeInfo {
    /// The UI address, token included: `http://127.0.0.1:<port>/?token=…`.
    pub url: String,
    pub port: u16,
}

/// The `schema` value for a data shape. Version 1 was the analyzer's (D18).
///
/// Example: `schema_tag("graph")` is `"aldente/graph/v2"`.
pub fn schema_tag(name: &str) -> String {
    format!("aldente/{name}/v2")
}

impl<T> Envelope<T> {
    /// A successful result.
    ///
    /// Example: `Envelope::success("schema", None, data)` has `ok: true`,
    /// `schema: "aldente/schema/v2"` and `error: null`.
    pub fn success(name: &str, snapshot: Option<SnapshotInfo>, data: T) -> Envelope<T> {
        Envelope {
            schema: schema_tag(name),
            ok: true,
            snapshot,
            data: Some(data),
            error: None,
        }
    }

    /// A failed result.
    ///
    /// Example: `Envelope::<()>::failure("schema", ErrorCode::Usage, "unknown schema")`
    /// has `ok: false`, `data: null` and `error.code: "usage"`.
    pub fn failure(name: &str, code: ErrorCode, message: &str) -> Envelope<T> {
        Envelope {
            schema: schema_tag(name),
            ok: false,
            snapshot: None,
            data: None,
            error: Some(ErrorBody {
                code,
                message: message.to_owned(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exit_codes_match_the_cli_contract() {
        let codes = [
            ExitCode::Success,
            ExitCode::Internal,
            ExitCode::Usage,
            ExitCode::NotFound,
            ExitCode::ToolMissing,
        ];
        let numbers: Vec<u8> = codes.iter().map(|c| c.code()).collect();
        assert_eq!(numbers, vec![0, 1, 2, 3, 5]);
    }

    #[test]
    fn error_codes_map_to_exit_codes() {
        assert_eq!(ErrorCode::Usage.exit_code().code(), 2);
        assert_eq!(ErrorCode::NotFound.exit_code().code(), 3);
        assert_eq!(ErrorCode::ToolMissing.exit_code().code(), 5);
    }

    #[test]
    fn failure_has_the_plan_shape() {
        let env = Envelope::<()>::failure("show", ErrorCode::NotFound, "no such node");
        assert_eq!(
            serde_json::to_value(&env).unwrap(),
            json!({
                "schema": "aldente/show/v2", "ok": false, "snapshot": null, "data": null,
                "error": { "code": "not-found", "message": "no such node" }
            })
        );
    }
}
