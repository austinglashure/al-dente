//! The bridge to Leña's graph store (D13, `13-lena-integration.md`).
//!
//! [`adapter`] runs Leña's language adapters, [`facts`] reads what they print,
//! [`map`] turns that into Al Dente's nodes and edges, and [`store`] keeps the
//! finished graph. [`index`] runs `lena index` itself and reads the store it
//! wrote, which is what the GUI shows (D17). The probe proves the crates link and work.

pub mod adapter;
pub mod facts;
pub mod index;
pub mod map;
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
/// queries it back. MesoDB writes its files next to the path it is given, so
/// the store is `dir/db` and everything stays in `dir`. Returns the facts ingested and the query result as JSON.
///
/// Example: `probe(Path::new("/tmp/x"))` gives `Ok((7, "[[1]]"))` or similar.
pub fn probe(dir: &Path) -> Result<(usize, String), ProbeError> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(async {
        let db =
            Arc::new(LenaDb::open(dir.join("db")).map_err(|e| ProbeError::Store(e.to_string()))?);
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
    fn a_fact_goes_in_and_comes_back_and_files_stay_in_the_store_directory() {
        let parent =
            std::env::temp_dir().join(format!("aldente-lena-probe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&parent);
        std::fs::create_dir_all(&parent).unwrap();
        let (n, rows) = probe(&parent.join("store")).unwrap();
        assert!(n > 0, "{n}");
        assert!(rows.contains("\"e\""), "{rows}");
        let beside: Vec<_> = std::fs::read_dir(&parent)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(
            beside,
            ["store"],
            "MesoDB writes next to the path it is given"
        );
        let _ = std::fs::remove_dir_all(&parent);
    }
}
