//! Leña, Al Dente's only analyzer (D17, D18): [`ensure`] runs `lena index`,
//! [`read`] turns the store it wrote into the graph the GUI shows.

mod index;
mod names;
mod read;

pub use index::ensure;
pub use read::read;

use std::path::PathBuf;

use thiserror::Error;

/// Why a repository could not be indexed or its store not be read.
#[derive(Debug, Error)]
pub enum IndexError {
    #[error("cannot run lena: {0}")]
    Run(std::io::Error),
    #[error("lena index failed ({0}); its messages are above")]
    Failed(std::process::ExitStatus),
    #[error("Leña's store: {0}")]
    Store(String),
    #[error("{0}: {1}")]
    Io(PathBuf, std::io::Error),
}
