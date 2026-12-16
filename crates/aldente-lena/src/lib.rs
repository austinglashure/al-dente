//! The bridge to Leña's graph store (D13, `13-lena-integration.md`).
//!
//! WPL.2 holds only a probe that proves the crates link and work in this
//! workspace; the bridge proper is WPL.5.

pub mod store;

use std::path::Path;
use std::sync::Arc;

use lena_core::db::LenaDb;
use thiserror::Error;

/// Why the probe failed.
#[derive(Debug, Error)]
pub enum ProbeError {
    #[error("Leña store: {0}")]
    Store(String),
    #[error("async runtime: {0}")]
    Runtime(#[from] std::io::Error),
}

/// One module fact, as a Leña adapter would print it.
const PROBE_TX: &[u8] = b"[[:db/add 1 :entity/type :type/module] [:db/add 1 :entity/language :lang/clojure] [:db/add 1 :symbol/fqsn \"clj:probe\"] [:db/add 1 :symbol/module \"probe\"] [:db/add 1 :symbol/name \"probe\"] [:db/add 1 :symbol/kind :kind/module] [:db/add 1 :location/file \"probe.clj\"]]\n";

/// Opens (or creates) a Leña store in `dir`, ingests one module fact and
/// queries it back. Returns the facts ingested and the query result as JSON.
///
/// Example: `probe(Path::new("/tmp/x"))` gives `Ok((7, "[[1]]"))` or similar.
pub fn probe(dir: &Path) -> Result<(usize, String), ProbeError> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(async {
        let db = Arc::new(LenaDb::open(dir).map_err(|e| ProbeError::Store(e.to_string()))?);
        let n = lena_core::ingest::ingest_stream(&db, PROBE_TX, true, false, "probe")
            .await
            .map_err(|e| ProbeError::Store(e.to_string()))?;
        let rows = db
            .query_json("[:find ?e :where [?e :symbol/fqsn \"clj:probe\"]]")
            .await
            .map_err(|e| ProbeError::Store(e.to_string()))?;
        Ok((n, rows))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fact_goes_in_and_comes_back() {
        let dir = std::env::temp_dir().join(format!("aldente-lena-probe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (n, rows) = probe(&dir).unwrap();
        assert!(n > 0, "{n}");
        assert!(rows.contains('1'), "{rows}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
