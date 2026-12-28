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
    /// POST `body` as `application/x-www-form-urlencoded` and return the reply.
    /// Transports that only support JSON and GET keep this default error.
    fn post_form(&self, _url: &str, _body: &str) -> Result<HttpResponse, TranslateError> {
        Err(TranslateError::Protocol(
            "POST form is not supported by this transport".into(),
        ))
    }
    /// GET `url` and return the reply.
    fn get(&self, url: &str) -> Result<HttpResponse, TranslateError>;
}

/// Shared transport handle used by provider instances.
pub type SharedTransport = Arc<dyn HttpTransport>;

/// Short, single-line error text from a provider body. HTML error pages
/// (Cloudflare challenges, proxy errors) become `HTML error page: <title>`
/// instead of a raw page dump; other bodies are collapsed and capped.
pub fn error_excerpt(body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return "request failed".to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("<!doctype") || lower.starts_with("<html") || lower.contains("<title") {
        let title_span = lower
            .find("<title")
            .and_then(|start| lower[start..].find('>').map(|open| start + open + 1))
            .and_then(|after| lower[after..].find("</title>").map(|close| (after, close)));
        if let Some((after, close)) = title_span {
            let title: String = trimmed[after..after + close]
                .chars()
                .map(|ch| if ch.is_whitespace() { ' ' } else { ch })
                .filter(|ch| !ch.is_control())
                .collect();
            let title = title.trim();
            if !title.is_empty() {
                let short: String = title.chars().take(80).collect();
                return format!("HTML error page: {short}");
            }
        }
        return "HTML error page".to_string();
    }
    let one_line: String = trimmed
        .chars()
        .map(|ch| if ch.is_whitespace() { ' ' } else { ch })
        .filter(|ch| !ch.is_control())
        .collect();
    let collapsed = one_line.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(160).collect()
}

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

fn finish(result: Result<ureq::Response, ureq::Error>) -> Result<HttpResponse, TranslateError> {
    match result {
        Ok(response) => bounded(response),
        Err(ureq::Error::Status(_, response)) => bounded(response),
        Err(err) => Err(TranslateError::Network(err.to_string())),
    }
}

impl HttpTransport for UreqTransport {
    fn post_json(&self, url: &str, body: &str) -> Result<HttpResponse, TranslateError> {
        finish(
            self.agent
                .post(url)
                .set("Content-Type", "application/json")
                .send_string(body),
        )
    }

    fn post_form(&self, url: &str, body: &str) -> Result<HttpResponse, TranslateError> {
        finish(
            self.agent
                .post(url)
                .set("Content-Type", "application/x-www-form-urlencoded")
                .send_string(body),
        )
    }

    fn get(&self, url: &str) -> Result<HttpResponse, TranslateError> {
        finish(self.agent.get(url).call())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_excerpt_picks_html_title_and_collapses_plain_text() {
        assert_eq!(error_excerpt(""), "request failed");
        assert_eq!(
            error_excerpt(
                "<!DOCTYPE html><html><head><title>Just a moment...</title></head></html>"
            ),
            "HTML error page: Just a moment..."
        );
        assert_eq!(
            error_excerpt("<html><body>bad gateway</body></html>"),
            "HTML error page"
        );
        assert_eq!(
            error_excerpt("  too\n many\t requests  "),
            "too many requests"
        );
        let long = "x".repeat(300);
        assert_eq!(error_excerpt(&long).chars().count(), 160);
    }
}
