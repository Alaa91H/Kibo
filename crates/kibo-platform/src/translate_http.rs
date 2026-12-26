//! Minimal HTTP transport for translation providers (ureq, 8 s timeout, size cap).

use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use kibo_core::translate::TranslateError;

/// Timeout for one provider request (TL-15).
pub const TIMEOUT: Duration = Duration::from_secs(8);

/// Upper bound for a provider response body (TL-19: replies are untrusted).
pub const MAX_RESPONSE_BYTES: u64 = 256 * 1024;

/// Status and body returned by a provider endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

/// Transport seam so providers can be tested without a network.
pub trait HttpTransport: Send + Sync {
    /// POST `body` as `application/json` and return the reply.
    fn post_json(&self, url: &str, body: &str) -> Result<HttpResponse, TranslateError>;
    /// GET `url` and return the reply.
    fn get(&self, url: &str) -> Result<HttpResponse, TranslateError>;
}

/// Shared transport handle used by provider instances.
pub type SharedTransport = Arc<dyn HttpTransport>;

/// Real transport used by the CLI and the application.
pub struct UreqTransport {
    agent: ureq::Agent,
}

impl UreqTransport {
    pub fn new() -> Self {
        Self {
            // Never follow redirects: a redirect could move a request to
            // another host or downgrade HTTPS to HTTP, bypassing TL-18.
            agent: ureq::AgentBuilder::new()
                .timeout(TIMEOUT)
                .redirects(0)
                .build(),
        }
    }
}

impl Default for UreqTransport {
    fn default() -> Self {
        Self::new()
    }
}

fn bounded(response: ureq::Response) -> Result<HttpResponse, TranslateError> {
    let status = response.status();
    let mut body = String::new();
    response
        .into_reader()
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_string(&mut body)
        .map_err(|err| TranslateError::Network(format!("reading response: {err}")))?;
    if body.len() as u64 > MAX_RESPONSE_BYTES {
        return Err(TranslateError::Protocol(format!(
            "provider response is larger than {MAX_RESPONSE_BYTES} bytes"
        )));
    }
    Ok(HttpResponse { status, body })
}

impl HttpTransport for UreqTransport {
    fn post_json(&self, url: &str, body: &str) -> Result<HttpResponse, TranslateError> {
        match self
            .agent
            .post(url)
            .set("Content-Type", "application/json")
            .send_string(body)
        {
            Ok(response) => bounded(response),
            Err(ureq::Error::Status(_, response)) => bounded(response),
            Err(err) => Err(TranslateError::Network(err.to_string())),
        }
    }

    fn get(&self, url: &str) -> Result<HttpResponse, TranslateError> {
        match self.agent.get(url).call() {
            Ok(response) => bounded(response),
            Err(ureq::Error::Status(_, response)) => bounded(response),
            Err(err) => Err(TranslateError::Network(err.to_string())),
        }
    }
}
