//! What others know this device by: a certificate it made itself.

use std::{fs, io, path::Path};

use localsend::{crypto::cert, discovery::DeviceIdentity, http::server::TlsConfig};
use serde::{Deserialize, Serialize};

const FILE: &str = "nearby.json";

#[derive(Clone, Serialize, Deserialize)]
pub struct Identity {
    certificate: String,
    key: String,
    /// The hash of the certificate
    pub id: String,
}

impl Identity {
    /// The one in `folder`, if there is one already.
    pub fn kept(folder: &Path) -> Option<Self> {
        serde_json::from_slice(&fs::read(folder.join(FILE)).ok()?).ok()
    }

    /// The one in `folder`, which is made if there is none. That takes a moment.
    pub fn of(folder: &Path) -> io::Result<Self> {
        if let Some(kept) = Self::kept(folder) {
            return Ok(kept);
        }
        let made = cert::generate_self_signed().map_err(io::Error::other)?;
        let made = Self {
            certificate: made.certificate_pem,
            key: made.private_key_pem,
            id: made.fingerprint,
        };
        fs::create_dir_all(folder)?;
        // Kept whole or not at all, even if the app ends right now
        let coming = folder.join(FILE).with_extension("new");
        fs::write(&coming, serde_json::to_vec(&made)?)?;
        fs::rename(&coming, folder.join(FILE))?;
        Ok(made)
    }

    pub fn for_discovery(&self) -> DeviceIdentity {
        DeviceIdentity {
            cert_pem: self.certificate.clone(),
            private_key_pem: self.key.clone(),
        }
    }

    pub fn for_server(&self) -> TlsConfig {
        TlsConfig {
            cert: self.certificate.clone(),
            private_key: self.key.clone(),
        }
    }

    /// Its key and its certificate, as a client gives them.
    pub fn pair(&self) -> (&str, &str) {
        (&self.key, &self.certificate)
    }
}
