use std::io::Read;
use std::time::Duration;

use serde_json::Value;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::{Error, Result};

/// The largest answer read, far above any page or picture we ask for.
const LARGEST: u64 = 64 * 1024 * 1024;

/// Sends requests, keeping connections open for the next ones. Copies share the connections.
#[derive(Clone)]
pub struct Http(Agent);

impl Default for Http {
    fn default() -> Self {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        Self(
            Agent::config_builder()
                .tls_config(tls)
                .timeout_connect(Some(Duration::from_secs(10)))
                .timeout_recv_response(Some(Duration::from_secs(20)))
                .timeout_recv_body(Some(Duration::from_secs(60)))
                // Each picture comes from one of a few hosts, many at a time.
                .max_idle_connections_per_host(8)
                .max_idle_connections(32)
                .build()
                .new_agent(),
        )
    }
}

impl Http {
    /// The bytes at `url`.
    pub fn bytes(&self, url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>> {
        let mut request = self.0.get(url);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut bytes = Vec::new();
        request
            .call()?
            .body_mut()
            .with_config()
            .limit(LARGEST)
            .reader()
            .read_to_end(&mut bytes)
            .map_err(|error| Error::Network(error.to_string()))?;
        Ok(bytes)
    }

    /// The text at `url`.
    pub fn text(&self, url: &str, headers: &[(&str, &str)]) -> Result<String> {
        String::from_utf8(self.bytes(url, headers)?)
            .map_err(|error| Error::unreadable(error.to_string()))
    }

    /// The JSON answer to `body`, sent as JSON.
    pub(crate) fn post(&self, url: &str, headers: &[(&str, &str)], body: &Value) -> Result<Value> {
        let mut request = self.0.post(url).header("Content-Type", "application/json");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut bytes = Vec::new();
        request
            .send(body.to_string())?
            .body_mut()
            .with_config()
            .limit(LARGEST)
            .reader()
            .read_to_end(&mut bytes)
            .map_err(|error| Error::Network(error.to_string()))?;
        Ok(serde_json::from_slice(&bytes)?)
    }
}
