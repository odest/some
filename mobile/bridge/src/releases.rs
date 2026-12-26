use some_core::releases::{self, App};

use crate::{Core, Result};

/// A version of the app that can be downloaded.
#[derive(uniffi::Record)]
pub struct Release {
    /// Such as "1.2.3"
    pub version: String,
    /// The address of its page
    pub page: String,
}

#[uniffi::export]
impl Core {
    /// The newest version of the app, if it is newer than `version`, such as "1.2.3".
    pub fn newer(&self, version: &str) -> Result<Option<Release>> {
        let release = releases::newer(&self.http, App::Mobile, version)?;
        Ok(release.map(|release| Release {
            version: release.version,
            page: release.page,
        }))
    }
}
