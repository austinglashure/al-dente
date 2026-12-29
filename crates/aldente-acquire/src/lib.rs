//! Getting at a repository safely: hardened git, the file walk, the external
//! tools, and Al Dente's cache directory (`docs/plan/07-safety.md`).

pub mod cache;
pub mod key;
pub mod local_git;
pub mod process;
pub mod remote;
pub mod target;
pub mod tools;
pub mod walk;
