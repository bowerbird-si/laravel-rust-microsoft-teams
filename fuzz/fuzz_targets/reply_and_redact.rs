#![no_main]

use laravel_rust_microsoft_teams_core::{
    REDACTED, WITHHELD_DESCRIPTION, WebhookUrl, parse_retry_after, redact_webhook_url, sanitize_peer_message,
    sanitize_transport_message,
};
use libfuzzer_sys::fuzz_target;

const PATH_SECRET: &str = "synthetic-webhook-path";
const QUERY_SECRET: &str = "synthetic-workflow-signature";

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let url = WebhookUrl::parse(format!(
        "https://example.test/workflows/{PATH_SECRET}?api-version=1&sig={QUERY_SECRET}"
    ))
    .expect("synthetic webhook fixture must parse");

    for diagnostic in [
        sanitize_peer_message(&text, Some(&url)),
        sanitize_transport_message(&text),
        redact_webhook_url(&text, &url),
    ] {
        assert!(!diagnostic.contains(PATH_SECRET));
        assert!(!diagnostic.contains(QUERY_SECRET));
        assert!(!diagnostic.contains("://"));
        assert!(!diagnostic.chars().any(char::is_control));
    }

    let reflected = format!("{text} {}", url.expose_secret());
    assert_eq!(
        sanitize_peer_message(&reflected, Some(&url)),
        WITHHELD_DESCRIPTION
    );
    assert_eq!(redact_webhook_url(&reflected, &url), REDACTED);
    if let Some(duration) = parse_retry_after(&text) {
        assert!(duration.as_secs() <= 86_400);
    }
});
