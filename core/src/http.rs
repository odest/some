use std::io::Read;
use std::time::Duration;

use serde_json::Value;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::{Error, Result};

/// The largest answer read, far above any page or picture we ask for.
const LARGEST: u64 = 64 * 1024 * 1024;
/// How much is read before looking whether to go on
const PIECE: u64 = 64 * 1024;

/// Sends requests, keeping connections open for the next ones. Copies share the connections.
#[derive(Clone)]
pub struct Http(Agent);

/// Windows' own TLS and the certificates it trusts.
#[cfg(windows)]
fn tls() -> TlsConfig {
    TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build()
}

/// Mozilla's certificates, so a system too old to know YouTube's can still reach it. The cryptography
/// is named, as it would otherwise depend on whether LocalSend's core has already chosen its own for
/// the whole app.
#[cfg(not(windows))]
fn tls() -> TlsConfig {
    let cryptography = rustls::crypto::aws_lc_rs::default_provider();
    TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(std::sync::Arc::new(cryptography))
        .root_certs(RootCerts::WebPki)
        .build()
}

impl Default for Http {
    fn default() -> Self {
        Self(
            Agent::config_builder()
                .tls_config(tls())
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

    /// The bytes at `url`, unless `stopped` says before the end that they aren't wanted anymore.
    /// They may take minutes to come.
    pub(crate) fn unless(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        stopped: &dyn Fn() -> bool,
    ) -> Result<Vec<u8>> {
        let request = self.0.get(url).config();
        let slowest = Duration::from_secs(300);
        let mut request = request.timeout_recv_body(Some(slowest)).build();
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut answer = request.call()?;
        let mut body = answer.body_mut().with_config().limit(LARGEST).reader();
        let mut bytes = Vec::new();
        loop {
            if stopped() {
                return Err(Error::Stopped);
            }
            let read = body.by_ref().take(PIECE).read_to_end(&mut bytes);
            let read = read.map_err(|error| Error::Network(error.to_string()))?;
            if read == 0 {
                return Ok(bytes);
            }
        }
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
