//! WPL.3: the synthetic corpus written into a Leña store and read back,
//! timed next to the SQLite snapshot.

#[cfg(test)]
mod tests {
    use aldente_lena::store;

    use crate::synth::{Spec, synthesize};

    #[test]
    fn a_graph_written_to_the_leña_store_reads_back_unchanged() {
        let spec = Spec {
            units: 3,
            namespaces: 20,
            symbols: 400,
            edges: 3_000,
            hubs: 1,
            big_namespace: 50,
            seed: 4,
        };
        let g = synthesize(&spec).unwrap().graph;
        let contents = store::Contents {
            nodes: g.nodes.values().cloned().collect(),
            edges: g.edges,
            records: Vec::new(),
        };
        let dir = std::env::temp_dir().join(format!("aldente-lena-rt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        store::write_dir(&dir, &contents).unwrap();
        assert_eq!(store::read_dir(&dir).unwrap(), contents);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
