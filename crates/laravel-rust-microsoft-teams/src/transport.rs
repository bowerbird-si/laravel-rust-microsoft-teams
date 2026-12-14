use std::fmt;

use laravel::http::client::reqwest;
use laravel_rust_microsoft_teams_core::{
    HttpRequest, HttpResponse, MAX_RESPONSE_BYTES, Transport, TransportError,
};

use crate::{ConfigError, MicrosoftTeamsConfig};

/// Dedicated HTTP transport for PHP's `MicrosoftTeams::send()` equivalent.
///
/// Uses TLS verification, bounded request and connection timeouts, and a streamed response cap.
/// Redirects and retries are disabled. Numeric loopback HTTP bypasses ambient proxies.
#[derive(Clone)]
pub struct MicrosoftTeamsTransport {
    http: reqwest::Client,
    direct: reqwest::Client,
}

impl MicrosoftTeamsTransport {
    /// Builds the dedicated clients for PHP's `MicrosoftTeams::send()` equivalent.
    pub fn new(config: &MicrosoftTeamsConfig) -> Result<Self, ConfigError> {
        config.validate_timeouts()?;
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            #[allow(deprecated, reason = "matches the TLS provider installed by laravel-rust")]
            let provider = rustls::crypto::ring::default_provider();
            let _ = provider.install_default();
        }

        let builder = || {
            reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .connect_timeout(*config.connect_timeout)
                .timeout(*config.timeout)
        };
        Ok(Self {
            http: builder().build().map_err(|_| ConfigError::Transport)?,
            direct: builder().no_proxy().build().map_err(|_| ConfigError::Transport)?,
        })
    }
}

impl fmt::Debug for MicrosoftTeamsTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MicrosoftTeamsTransport").finish_non_exhaustive()
    }
}

impl Transport for MicrosoftTeamsTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        let url = request.url.expose_secret();
        // WebhookUrl has already verified that any HTTP address is numeric loopback.
        let http = if url
            .get(..7)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("http://"))
            && request.url.is_loopback()
        {
            &self.direct
        } else {
            &self.http
        };

        let mut builder = http.post(url);
        for (name, value) in request.headers {
            builder = builder.header(name, value);
        }
        let mut response = builder.body(request.body).send().await.map_err(transport_error)?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                let header_name = name.as_str();
                match value.to_str() {
                    Ok(text) => Some((header_name.to_owned(), text.to_owned())),
                    Err(_) if header_name.eq_ignore_ascii_case("retry-after") => {
                        Some((header_name.to_owned(), String::new()))
                    }
                    Err(_) => None,
                }
            })
            .collect();

        let mut body = Vec::new();
        if !response.status().is_redirection() {
            while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
                if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
                    return Err(TransportError::ResponseTooLarge {
                        limit: MAX_RESPONSE_BYTES,
                    });
                }
                body.extend_from_slice(&chunk);
            }
        }

        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}

fn transport_error(error: reqwest::Error) -> TransportError {
    if error.is_timeout() {
        TransportError::Timeout("Request timed out".to_owned())
    } else if error.is_connect() {
        TransportError::Connect("Connection to Microsoft Teams failed".to_owned())
    } else if error.is_body() || error.is_decode() {
        TransportError::Connect("Failed reading Microsoft Teams response body".to_owned())
    } else {
        TransportError::Connect("Unexpected transport failure".to_owned())
    }
}
