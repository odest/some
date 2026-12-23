use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A song or a video on this computer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub path: PathBuf,
    /// In bytes
    pub size: u64,
    /// When it got here, in seconds since 1970
    pub added: i64,
}
