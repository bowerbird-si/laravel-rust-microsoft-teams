#![no_main]

use laravel_rust_microsoft_teams_core::{
    Client, Error, HttpRequest, HttpResponse, MAX_RESPONSE_BYTES, MicrosoftTeamsAdaptiveCard, REDACTED,
    Transport, TransportError, WITHHELD_DESCRIPTION, WebhookUrl, redact_webhook_url, sanitize_peer_message,
    sanitize_transport_message,
};
use libfuzzer_sys::fuzz_target;
use std::task::{Context, Poll, Waker};

const PEER: &[&str] = &[
    "Bad Request",
    "Unauthorized",
    "Forbidden",
    "Not Found",
    "Too Many Requests",
    "Internal Server Error",
    "Bad Gateway",
    "Service Unavailable",
    "Gateway Timeout",
    "Bad payload received by generic incoming webhook.",
    "The authentication credentials are not valid.",
];
const TRANSPORT: &[&str] = &[
    "Connection refused",
    "Connection timed out",
    "Request timed out",
    "Unexpected transport failure",
    "Connection to Microsoft Teams failed",
    "Failed reading Microsoft Teams response body",
];

struct Reply(HttpResponse);
impl Transport for Reply {
    async fn send(&self, _: HttpRequest) -> Result<HttpResponse, TransportError> {
        Ok(self.0.clone())
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((status, rest)) = data.split_first_chunk::<2>() else {
        return;
    };
    let status = u16::from_be_bytes(*status);
    let mut parts = rest.splitn(3, |b| *b == 0);
    let token = String::from_utf8_lossy(parts.next().unwrap_or_default());
    let headers = String::from_utf8_lossy(parts.next().unwrap_or_default());
    let body = parts.next().unwrap_or_default();
    let text = String::from_utf8_lossy(body);
    let token: String = token
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(64)
        .collect();
    let url = WebhookUrl::parse(format!(
        "https://example.test/workflows/path{token}?sig=query{token}"
    ))
    .expect("synthetic webhook");
    let peer = sanitize_peer_message(&text, Some(&url));
    let transport = sanitize_transport_message(&text);
    let redacted = redact_webhook_url(&text, &url);
    assert!(peer == WITHHELD_DESCRIPTION || PEER.contains(&peer.as_str()));
    assert!(transport == WITHHELD_DESCRIPTION || TRANSPORT.contains(&transport.as_str()));
    assert!(
        redacted == REDACTED || PEER.contains(&redacted.as_str()) || TRANSPORT.contains(&redacted.as_str())
    );
    let reflected = format!("{text} {}", url.expose_secret());
    assert_eq!(
        sanitize_peer_message(&reflected, Some(&url)),
        WITHHELD_DESCRIPTION
    );
    assert_eq!(redact_webhook_url(&reflected, &url), REDACTED);
    let headers: Vec<_> = headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    let hints: Vec<_> = headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
        .collect();
    let expected = match hints.as_slice() {
        [(_, v)] if v.trim_matches(' ').bytes().all(|b| b.is_ascii_digit()) => {
            v.trim_matches(' ').parse::<u64>().ok().filter(|s| *s <= 86400)
        }
        _ => None,
    };
    let client = Client::new(Reply(HttpResponse {
        status,
        headers,
        body: body.to_vec(),
    }));
    let card = MicrosoftTeamsAdaptiveCard::create();
    let mut future = std::pin::pin!(client.send(&url, &card));
    let Poll::Ready(result) = future.as_mut().poll(&mut Context::from_waker(Waker::noop())) else {
        panic!("mock must return immediately")
    };
    if body.len() > MAX_RESPONSE_BYTES {
        assert!(matches!(result, Err(Error::ResponseTooLarge)));
        return;
    }
    match status {
        200..=299 => assert_eq!(result.expect("success").body, body),
        400..=599 => {
            let Err(Error::Http {
                status: actual,
                description,
                retry_after,
            }) = result
            else {
                panic!("expected HTTP error")
            };
            assert_eq!(actual, status);
            assert_eq!(
                description,
                if std::str::from_utf8(body).is_ok() {
                    peer.as_str()
                } else {
                    WITHHELD_DESCRIPTION
                }
            );
            assert_eq!(retry_after.map(|d| d.as_secs()), expected);
        }
        _ => assert!(matches!(result, Err(Error::Communication(_)))),
    }
});
