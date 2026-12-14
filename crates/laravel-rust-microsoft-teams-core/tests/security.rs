//! Security regression tests for webhook ingestion, diagnostics, and transport boundaries.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use laravel_rust_microsoft_teams_core::{
    Client, DEFAULT_TEAMS_ALLOWED_HOSTS, Error, HostPattern, HttpMethod, HttpRequest, HttpResponse,
    MAX_RESPONSE_BYTES, MicrosoftTeamsAdaptiveCard as Card, REDACTED, Transport, TransportError,
    WITHHELD_DESCRIPTION, WebhookUrl, is_loopback_url, parse_retry_after, redact_webhook_url,
    sanitize_peer_message, sanitize_transport_message,
};
use serde_json::json;

const PATH_SECRET: &str = "synthetic-webhook-path";
const QUERY_SECRET: &str = "synthetic-workflow-signature";
const WORKFLOW: &str = "https://tenant.api.powerplatform.com/workflows/synthetic-webhook-path/triggers/manual/paths/invoke?api-version=1&sp=%2Ftriggers%2Fmanual%2Frun&sig=synthetic-workflow-signature";

#[test]
fn webhook_preserves_workflows_query_and_validates_scheme() {
    let webhook = WebhookUrl::parse(WORKFLOW).unwrap();
    assert_eq!(webhook.expose_secret(), WORKFLOW);
    assert_eq!(webhook.host(), "tenant.api.powerplatform.com");
    assert!(!webhook.is_loopback());
    assert_eq!(webhook, webhook.clone());
    assert_ne!(
        webhook,
        WebhookUrl::parse(WORKFLOW.replace("signature", "different")).unwrap()
    );

    for literal in [
        "http://127.0.0.1:8080/hooks",
        "http://127.255.42.7/hooks",
        "http://[::1]:8080/",
    ] {
        assert!(is_loopback_url(literal), "{literal}");
    }
    assert!(is_loopback_url("https://127.1.2.3/"));
    assert!(!is_loopback_url("https://localhost/"));
}

#[test]
fn webhook_rejects_malformed_and_ambiguous_destinations() {
    for blank in ["", " ", "\t\n", "\u{a0}"] {
        assert_eq!(WebhookUrl::parse(blank).unwrap_err(), Error::WebhookUrlMissing);
    }

    for invalid in [
        "https://",
        "https:///example.test",
        "//example.test/path",
        "ftp://example.test/path",
        "https://@example.test/",
        "https://user:pass@example.test/",
        "https://example.test/#",
        " https://example.test/",
        "https://example.test/with space",
        "https://example.test/with\u{7f}control",
        "https://example.test\\other.test/path",
        "https://example.test/./path",
        "https://example.test/../path",
        "https://example.test/%2E/path",
        "https://example.test/.%2e/path",
        "https://example.test/%2e./path",
        "https://example.test/%2E%2e?sig=synthetic",
        "https://example.test/path?sig=%XY",
        "http://localhost/",
        "http://example.test/",
        "http://128.0.0.1/",
        "http://127.1/",
        "http://0177.0.0.1/",
        "http://2130706433/",
        "http://[::2]/",
        "http://[::ffff:127.0.0.1]/",
        "http://127.0.0.1.example.test/",
    ] {
        assert!(
            matches!(WebhookUrl::parse(invalid), Err(Error::InvalidWebhookUrl(_))),
            "{invalid}"
        );
    }
    let base = "https://example.test/";
    let boundary = format!("{base}{}", "x".repeat(4096 - base.len()));
    assert!(WebhookUrl::parse(&boundary).is_ok());
    assert!(WebhookUrl::parse(format!("{boundary}x")).is_err());
    assert!(WebhookUrl::parse("https://example.test/a%2eb?sig=..").is_ok());
    assert!(matches!(
        Card::create().to("not-a-url"),
        Err(Error::InvalidWebhookUrl(_))
    ));
}

#[test]
fn host_patterns_match_only_the_intended_hosts() {
    for host in [
        "tenant.webhook.office.com",
        "sub.tenant.webhook.office.com",
        "outlook.office.com",
        "OUTLOOK.OFFICE365.COM.",
        "region.logic.azure.com",
        "region.api.powerplatform.com",
    ] {
        let url = WebhookUrl::parse(format!("https://{host}/hook")).unwrap();
        assert!(url.matches_allowed_hosts(DEFAULT_TEAMS_ALLOWED_HOSTS), "{host}");
    }
    for host in [
        "webhook.office.com",
        "wrongwebhook.office.com",
        "tenant.webhook.office.com.example.test",
        "outlook.office.com.example.test",
        "sub.outlook.office.com",
        "tenant..webhook.office.com",
    ] {
        let url = WebhookUrl::parse(format!("https://{host}/hook")).unwrap();
        assert!(!url.matches_allowed_hosts(DEFAULT_TEAMS_ALLOWED_HOSTS), "{host}");
    }

    for invalid in [
        "",
        "*",
        "*.com",
        "*.127.0.0.1",
        "https://example.test",
        ".example.test",
        "*..example.test",
        "some*.example.test",
        "bad-.example.test",
        "example.test:443",
        "example.test/path",
        "example.test?query",
        "example.test@other.test",
        "%65xample.test",
    ] {
        assert!(HostPattern::parse(invalid).is_err(), "{invalid}");
    }
    let ipv6 = WebhookUrl::parse("http://[::1]:8080/").unwrap();
    assert!(ipv6.matches_allowed_hosts(&[HostPattern::parse("[::1]").unwrap()]));
    let url = WebhookUrl::parse("https://custom.example.test:8443/hook").unwrap();
    assert!(url.matches_allowed_hosts(&[HostPattern::parse("CUSTOM.example.test").unwrap()]));
    assert!(!url.matches_allowed_hosts(&[]));
}

#[test]
fn debug_and_serialization_exclude_webhook_credentials() {
    let webhook = WebhookUrl::parse(WORKFLOW).unwrap();
    let card = Card::create().title("Status").to_webhook(webhook.clone());
    assert_eq!(format!("{webhook:?}"), "WebhookUrl([redacted])");
    assert_eq!(
        serde_json::to_value(&card).unwrap(),
        Card::create().title("Status").to_value()
    );

    let request = HttpRequest {
        method: HttpMethod::Post,
        url: webhook,
        headers: vec![("secret-header-name".into(), QUERY_SECRET.into())],
        body: PATH_SECRET.as_bytes().to_vec(),
    };
    let response = HttpResponse {
        status: 200,
        headers: request.headers.clone(),
        body: request.body.clone(),
    };
    let error = TransportError::Connect(WORKFLOW.to_owned());
    for formatted in [
        format!("{card:?}"),
        format!("{request:?}"),
        format!("{response:?}"),
        format!("{error:?}"),
        error.to_string(),
        serde_json::to_string(&card).unwrap(),
    ] {
        for forbidden in [
            PATH_SECRET,
            QUERY_SECRET,
            "secret-header-name",
            "tenant.api.powerplatform.com",
        ] {
            assert!(!formatted.contains(forbidden), "{formatted}");
        }
    }

    let invalid = format!("{WORKFLOW}#fragment");
    let error = WebhookUrl::parse(invalid).unwrap_err();
    assert!(!format!("{error:?} {error}").contains(QUERY_SECRET));
}

#[test]
fn diagnostics_fail_closed() {
    let webhook = WebhookUrl::parse(WORKFLOW).unwrap();
    for raw in [
        WORKFLOW,
        PATH_SECRET,
        QUERY_SECRET,
        "bad request\n",
        "bad request\u{1b}",
        "Bad%20Request",
        "Not Found sig=synthetic",
        r#"{"error":{"message":"Not Found","location":"https://example.test"}}"#,
        r#"{"error":{"message":"Not Found","detail":"synthetic-workflow-signature"}}"#,
        r#"{"error":{"message":"Not Found","message":"Unauthorized"}}"#,
        "unknown peer diagnostic",
        &"x".repeat(257),
    ] {
        assert_eq!(
            sanitize_peer_message(raw, Some(&webhook)),
            WITHHELD_DESCRIPTION,
            "{raw}"
        );
        assert_eq!(sanitize_transport_message(raw), WITHHELD_DESCRIPTION, "{raw}");
        assert_eq!(redact_webhook_url(raw, &webhook), REDACTED, "{raw}");
    }

    assert_eq!(
        sanitize_peer_message("sERVICE uNAVAILABle", Some(&webhook)),
        "Service Unavailable"
    );
    assert_eq!(
        sanitize_transport_message("Connection refused"),
        "Connection refused"
    );
    assert_eq!(redact_webhook_url("Bad Request", &webhook), "Bad Request");

    for raw in [
        "https://example.test/Not%20Found",
        "https://example.test/?sig=Not%20Found",
        "https://example.test/?sig=Not+Found",
        "https://example.test/?sig=Found",
    ] {
        let overlapping = WebhookUrl::parse(raw).unwrap();
        assert_eq!(
            sanitize_peer_message("Not Found", Some(&overlapping)),
            WITHHELD_DESCRIPTION
        );
    }
}

struct MockTransport {
    requests: AtomicUsize,
    last_request: Mutex<Option<HttpRequest>>,
    reply: Result<HttpResponse, TransportError>,
}

impl MockTransport {
    fn new(reply: Result<HttpResponse, TransportError>) -> Self {
        Self {
            requests: AtomicUsize::new(0),
            last_request: Mutex::new(None),
            reply,
        }
    }
}

impl Transport for &MockTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.requests.fetch_add(1, Ordering::Relaxed);
        *self.last_request.lock().unwrap() = Some(request);
        self.reply.clone()
    }
}

fn response(status: u16, body: Vec<u8>) -> HttpResponse {
    HttpResponse {
        status,
        headers: Vec::new(),
        body,
    }
}

#[tokio::test]
async fn client_blocks_denied_hosts_before_transport_and_sends_card_to_validated_url() {
    let webhook = WebhookUrl::parse(WORKFLOW).unwrap();
    let card = Card::create().title("Status").to_webhook(webhook);
    let transport = MockTransport::new(Ok(response(202, vec![])));

    let denied = Client::new(&transport).with_allowed_hosts(vec![]);
    assert_eq!(denied.send_card(&card).await.unwrap_err(), Error::DisallowedHost);
    assert_eq!(transport.requests.load(Ordering::Relaxed), 0);

    let allowed = Client::new(&transport).with_allowed_hosts(DEFAULT_TEAMS_ALLOWED_HOSTS.to_vec());
    assert_eq!(allowed.send_card(&card).await.unwrap().status, 202);
    let request = transport.last_request.lock().unwrap().take().unwrap();
    assert_eq!(request.url.expose_secret(), WORKFLOW);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&request.body).unwrap(),
        card.to_value()
    );

    let custom = Card::create().to("https://custom.example.test/webhook").unwrap();
    let default = Client::new(&transport);
    assert_eq!(default.send_card(&custom).await.unwrap().status, 202);
    assert_eq!(transport.requests.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn client_rejects_redirects_and_oversize_responses() {
    let card = Card::create().to(WORKFLOW).unwrap();
    for status in [300, 301, 302, 307, 308, 399] {
        let mut reply = response(status, QUERY_SECRET.as_bytes().to_vec());
        reply.headers.push(("Location".into(), WORKFLOW.into()));
        let transport = MockTransport::new(Ok(reply));
        let failure = Client::new(&transport).send_card(&card).await.unwrap_err();
        assert_eq!(failure, Error::Communication("HTTP redirect refused".to_owned()));
        assert_eq!(transport.requests.load(Ordering::Relaxed), 1);
    }

    for status in [200, 500] {
        let transport = MockTransport::new(Ok(response(status, vec![0; MAX_RESPONSE_BYTES + 1])));
        assert_eq!(
            Client::new(&transport).send_card(&card).await.unwrap_err(),
            Error::ResponseTooLarge
        );
    }

    let transport = MockTransport::new(Ok(response(200, vec![0; MAX_RESPONSE_BYTES])));
    assert_eq!(
        Client::new(&transport).send_card(&card).await.unwrap().body.len(),
        MAX_RESPONSE_BYTES
    );

    let transport = MockTransport::new(Err(TransportError::ResponseTooLarge {
        limit: MAX_RESPONSE_BYTES,
    }));
    assert_eq!(
        Client::new(&transport).send_card(&card).await.unwrap_err(),
        Error::ResponseTooLarge
    );
}

#[tokio::test]
async fn client_filters_diagnostics_and_ambiguous_retry_headers() {
    let card = Card::create().to(WORKFLOW).unwrap();
    let mut reply = response(429, WORKFLOW.as_bytes().to_vec());
    reply.headers = vec![
        ("Retry-After".into(), "5".into()),
        ("retry-after".into(), "8".into()),
    ];
    let transport = MockTransport::new(Ok(reply));
    let failure = Client::new(&transport).send_card(&card).await.unwrap_err();
    assert_eq!(
        failure,
        Error::Http {
            status: 429,
            description: WITHHELD_DESCRIPTION.to_owned(),
            retry_after: None,
        }
    );

    let transport = MockTransport::new(Err(TransportError::Timeout(format!("failed for {WORKFLOW}"))));
    let failure = Client::new(&transport).send_card(&card).await.unwrap_err();
    assert_eq!(failure, Error::Communication(WITHHELD_DESCRIPTION.to_owned()));

    let overlapping = WebhookUrl::parse("https://example.test/?sig=Connection+refused").unwrap();
    let transport = MockTransport::new(Err(TransportError::Connect("Connection refused".to_owned())));
    let failure = Client::new(&transport)
        .send_payload(&overlapping, &json!({}))
        .await
        .unwrap_err();
    assert_eq!(failure, Error::Communication(WITHHELD_DESCRIPTION.to_owned()));
}

#[test]
fn retry_after_accepts_only_bounded_delta_seconds() {
    for (raw, seconds) in [("0", 0), ("5", 5), (" 5 ", 5), ("00005", 5), ("86400", 86_400)] {
        assert_eq!(parse_retry_after(raw), Some(Duration::from_secs(seconds)));
    }
    for invalid in [
        "",
        " ",
        "86401",
        "18446744073709551616",
        "1.5",
        "-1",
        "+1",
        "1, 2",
        "๕",
        "5\r\n",
        "\t5",
        "Sun, 06 Nov 1994 08:49:37 GMT",
    ] {
        assert_eq!(parse_retry_after(invalid), None, "{invalid:?}");
    }
}
