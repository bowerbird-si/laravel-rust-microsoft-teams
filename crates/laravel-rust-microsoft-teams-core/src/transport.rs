use std::fmt;

use crate::WebhookUrl;

/// HTTP verb for the request made by PHP's `MicrosoftTeams::send()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HttpMethod {
    /// PHP's `MicrosoftTeams::send()` POST verb.
    Post,
}

impl HttpMethod {
    /// Returns the uppercase verb used by PHP's `MicrosoftTeams::send()` (for example `"POST"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Post => "POST",
        }
    }
}

/// Outbound POST from PHP's `MicrosoftTeams::send()` equivalent.
///
/// Debug output contains only the method and sizes. Invoke [`WebhookUrl::expose_secret`]
/// when constructing the actual HTTP request.
#[derive(Clone)]
pub struct HttpRequest {
    /// HTTP method from PHP's `MicrosoftTeams::send()`.
    pub method: HttpMethod,
    /// Validated bearer destination for PHP's `MicrosoftTeams::send()`.
    pub url: WebhookUrl,
    /// Outbound headers for PHP's `MicrosoftTeams::send()`, as name and value pairs.
    pub headers: Vec<(String, String)>,
    /// UTF-8 JSON bytes sent by PHP's `MicrosoftTeams::send()` equivalent.
    pub body: Vec<u8>,
}

impl fmt::Debug for HttpRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpRequest")
            .field("method", &self.method)
            .field("header_count", &self.headers.len())
            .field("body_bytes", &self.body.len())
            .finish()
    }
}

/// Response to the POST made by PHP's `MicrosoftTeams::send()` equivalent.
///
/// Debug output contains only the status and sizes.
#[derive(Clone)]
pub struct HttpResponse {
    /// HTTP status received by PHP's `MicrosoftTeams::send()` equivalent, for example `202`.
    pub status: u16,
    /// Peer headers received by PHP's `MicrosoftTeams::send()` equivalent.
    pub headers: Vec<(String, String)>,
    /// Raw peer bytes received by PHP's `MicrosoftTeams::send()` equivalent.
    pub body: Vec<u8>,
}

impl fmt::Debug for HttpResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpResponse")
            .field("status", &self.status)
            .field("header_count", &self.headers.len())
            .field("body_bytes", &self.body.len())
            .finish()
    }
}

/// Failure in the HTTP layer used by PHP's `MicrosoftTeams::send()` equivalent.
///
/// Debug and display expose fixed text. For example, `TransportError::Connect` always displays
/// `"Transport connection failed."` regardless of its inner diagnostic.
#[derive(Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TransportError {
    /// Timeout during PHP's `MicrosoftTeams::send()` equivalent.
    #[error("Transport timed out.")]
    Timeout(String),
    /// Connection, TLS, or I/O failure during PHP's `MicrosoftTeams::send()` equivalent.
    #[error("Transport connection failed.")]
    Connect(String),
    /// The streamed response to PHP's `MicrosoftTeams::send()` equivalent exceeded its limit.
    #[error("Transport response exceeded the size limit.")]
    ResponseTooLarge {
        /// Byte limit applied to PHP's `MicrosoftTeams::send()` equivalent.
        limit: usize,
    },
}

impl fmt::Debug for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Timeout(_) => f.write_str("TransportError::Timeout"),
            Self::Connect(_) => f.write_str("TransportError::Connect"),
            Self::ResponseTooLarge { limit } => f
                .debug_struct("TransportError::ResponseTooLarge")
                .field("limit", limit)
                .finish(),
        }
    }
}

/// HTTP layer corresponding to the Laravel HTTP client used by PHP's `MicrosoftTeams::send()`.
///
/// Implementations must verify HTTPS certificates, disable redirects, enforce deadlines,
/// and cap the bytes read at [`crate::MAX_RESPONSE_BYTES`]. They receive secrets and should
/// omit the destination and request or response content from logs.
pub trait Transport: Send + Sync {
    /// Sends one PHP `MicrosoftTeams::send()` equivalent request and returns its response.
    fn send(&self, request: HttpRequest)
    -> impl Future<Output = Result<HttpResponse, TransportError>> + Send;
}
