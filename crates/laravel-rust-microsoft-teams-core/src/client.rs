use std::time::Duration;

use serde_json::Value;

use crate::diagnostic::sanitize_transport_for_webhook;
use crate::{
    Error, HostPattern, HttpMethod, HttpRequest, HttpResponse, MicrosoftTeamsAdaptiveCard, Transport,
    TransportError, WITHHELD_DESCRIPTION, WebhookUrl, sanitize_peer_message,
};

/// Maximum response body size for the POST corresponding to PHP's `MicrosoftTeams::send()`.
pub const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

/// Default request deadline for a transport implementing PHP's `MicrosoftTeams::send()` equivalent.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Default connection deadline for a transport implementing PHP's `MicrosoftTeams::send()` equivalent.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Successful delivery, corresponding to the response from PHP's `MicrosoftTeams::send()`.
pub type SendResponse = HttpResponse;

/// Framework-free equivalent of the PHP `MicrosoftTeams` webhook client.
///
/// Construct it with `Client::new(transport)`. The transport owns the HTTP connection policy.
pub struct Client<T> {
    transport: T,
    allowed_hosts: Option<Vec<HostPattern>>,
}

impl<T: Transport> Client<T> {
    /// Creates a client corresponding to PHP's `MicrosoftTeams` service.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            allowed_hosts: None,
        }
    }

    /// Enforces a host allowlist for PHP's `MicrosoftTeams::send()` equivalent.
    ///
    /// For example, pass `DEFAULT_TEAMS_ALLOWED_HOSTS.to_vec()` to allow the bundled host patterns.
    /// An explicitly empty list denies all destinations.
    #[must_use]
    pub fn with_allowed_hosts(mut self, allowed_hosts: Vec<HostPattern>) -> Self {
        self.allowed_hosts = Some(allowed_hosts);
        self
    }

    /// Posts a card to a validated URL, as PHP's `MicrosoftTeams::send()` does.
    pub async fn send(
        &self,
        webhook_url: &WebhookUrl,
        card: &MicrosoftTeamsAdaptiveCard,
    ) -> Result<SendResponse, Error> {
        self.send_payload(webhook_url, &card.to_value()).await
    }

    /// Posts a JSON value, as PHP's `MicrosoftTeams::send($url, $data)` does.
    pub async fn send_payload(
        &self,
        webhook_url: &WebhookUrl,
        payload: &Value,
    ) -> Result<SendResponse, Error> {
        if self
            .allowed_hosts
            .as_ref()
            .is_some_and(|allowed| !webhook_url.matches_allowed_hosts(allowed))
        {
            return Err(Error::DisallowedHost);
        }

        let request = HttpRequest {
            method: HttpMethod::Post,
            url: webhook_url.clone(),
            headers: vec![("content-type".to_owned(), "application/json".to_owned())],
            body: serde_json::to_vec(payload)
                .map_err(|_| Error::Serialization("JSON encoding failed".to_owned()))?,
        };
        let response = self.transport.send(request).await.map_err(|error| match error {
            TransportError::ResponseTooLarge { .. } => Error::ResponseTooLarge,
            TransportError::Connect(raw) | TransportError::Timeout(raw) => {
                Error::Communication(sanitize_transport_for_webhook(&raw, webhook_url))
            }
        })?;
        decode_response(response, webhook_url)
    }

    /// Sends to the destination set by PHP's `MicrosoftTeamsAdaptiveCard::to()` equivalent.
    ///
    /// An unset destination produces [`Error::WebhookUrlMissing`].
    pub async fn send_card(&self, card: &MicrosoftTeamsAdaptiveCard) -> Result<SendResponse, Error> {
        let webhook_url = card.webhook_url().ok_or(Error::WebhookUrlMissing)?;
        self.send(webhook_url, card).await
    }
}

fn decode_response(response: HttpResponse, webhook: &WebhookUrl) -> Result<SendResponse, Error> {
    if response.body.len() > MAX_RESPONSE_BYTES {
        return Err(Error::ResponseTooLarge);
    }

    match response.status {
        200..=299 => Ok(response),
        300..=399 => Err(Error::Communication("HTTP redirect refused".to_owned())),
        400..=599 => {
            let description = std::str::from_utf8(&response.body)
                .map(|body| sanitize_peer_message(body, Some(webhook)))
                .unwrap_or_else(|_| WITHHELD_DESCRIPTION.to_owned());
            let mut retry_headers = response
                .headers
                .iter()
                .filter(|(name, _)| name.eq_ignore_ascii_case("retry-after"));
            let retry_after = retry_headers
                .next()
                .and_then(|(_, value)| parse_retry_after(value));
            let retry_after = if retry_headers.next().is_none() {
                retry_after
            } else {
                None
            };
            Err(Error::Http {
                status: response.status,
                description,
                retry_after,
            })
        }
        _ => Err(Error::Communication("Unexpected HTTP status".to_owned())),
    }
}

/// Reads a delta-seconds retry hint from a response to PHP's `MicrosoftTeams::send()` equivalent.
///
/// For example, `parse_retry_after("5")` yields five seconds. The accepted range is 0–86,400
/// seconds. HTTP dates, signed numbers, control characters, and multiple values are rejected.
#[must_use]
pub fn parse_retry_after(value: &str) -> Option<Duration> {
    let seconds = value.trim_matches(' ');
    if seconds.is_empty() || !seconds.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let seconds: u64 = seconds.parse().ok()?;
    (seconds <= 86_400).then(|| Duration::from_secs(seconds))
}
