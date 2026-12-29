//! A stand-in for `lena` in tests: `fake_lena index TARGET --all --db-path DB`
//! writes a real Leña store from the facts recorded in `TARGET/recorded/`
//! (`fixtures/poly-mini/record.sh`), so tests need no Leña installed.

use std::path::PathBuf;
use std::sync::Arc;

use lena_core::db::LenaDb;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--version"] {
        println!("lena 0.3.0");
        return Ok(());
    }
    let [index, target, all, flag, db] = args.as_slice() else {
        return Err(format!("unexpected arguments: {args:?}").into());
    };
    if (index.as_str(), all.as_str(), flag.as_str()) != ("index", "--all", "--db-path") {
        return Err(format!("unexpected arguments: {args:?}").into());
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(PathBuf::from(target).join("recorded"))?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    files.sort();
    let db = Arc::new(LenaDb::open(db)?);
    for file in files {
        let facts: &'static [u8] = std::fs::read(&file)?.leak();
        lena_core::ingest::ingest_stream(&db, facts, true, false, "fake").await?;
    }
    eprintln!("fake lena: indexed {target}");
    Ok(())
}
