//! Conformance and transport tests for the Laravel Teams adapter.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use laravel::notification::{self, Channel, Notification, ToChannel};
use laravel::{Application, config::Env, foundation::ApplicationBuilder};
use laravel_rust_microsoft_teams::{
    ConfigError, DEFAULT_TEAMS_ALLOWED_HOSTS, Error, MAX_RESPONSE_BYTES, MicrosoftTeams,
    MicrosoftTeamsAdaptiveCard as Card, MicrosoftTeamsChannel, MicrosoftTeamsConfig, MicrosoftTeamsDelivery,
    MicrosoftTeamsRoute, MicrosoftTeamsServiceProvider, MicrosoftTeamsTarget, MicrosoftTeamsTransport,
    TextBlock, WITHHELD_DESCRIPTION, WebhookUrl, testing,
};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

const SECRET: &str = "synthetic-webhook-credential";
const PRIMARY: &str = "https://primary.example.test/synthetic-webhook-credential?sig=synthetic";
const FALLBACK: &str = "https://fallback.example.test/synthetic-webhook-credential";

fn app(env: &'static str, settings: &[(&str, &str)]) -> ApplicationBuilder {
    Application::configure()
        .replace_env(Env::from_iter(
            [("APP_ENV", env)].into_iter().chain(settings.iter().copied()),
        ))
        .with_providers(|providers| {
            providers.add(MicrosoftTeamsServiceProvider::new());
        })
}

#[derive(Debug)]
struct TeamsNotification(Option<Card>);

impl Notification<MicrosoftTeamsTarget> for TeamsNotification {
    type Channels = MicrosoftTeamsChannel;
}

impl ToChannel<MicrosoftTeamsChannel, MicrosoftTeamsTarget> for TeamsNotification {
    fn message(&self, _: &MicrosoftTeamsTarget) -> laravel::Result<impl Into<MicrosoftTeamsDelivery>> {
        Ok(self.0.clone())
    }
}

#[tokio::test]
async fn channel_matches_php_fixtures() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../conformance/fixtures/channel.json")).unwrap();
    let app = app("testing", &[]).try_create().unwrap();

    for case in fixture["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let input = &case["input"];
        let expected = &case["expected"];
        let fake = testing::fake(&app).await.unwrap();
        let target = match input["notifiable_route"].as_str() {
            Some(url) => MicrosoftTeamsTarget::webhook(url).unwrap(),
            None => MicrosoftTeamsTarget::from_card(),
        };
        let card = input["title"].as_str().map(|title| {
            let card = Card::create()
                .title(title)
                .push_content(TextBlock::create().text(input["text"].as_str().unwrap()));
            match input["card_to"].as_str() {
                Some(url) => card.to(url).unwrap(),
                None => card,
            }
        });
        let result = app
            .scope(async || notification::to(&target).send(TeamsNotification(card)).await)
            .await;

        assert_eq!(
            result.is_ok(),
            expected["outcome"]["ok"].as_bool().unwrap(),
            "{id}"
        );
        if let Err(error) = result {
            assert_eq!(id, "channel:error:missing-route-and-card-to");
            assert_eq!(error.downcast_ref::<Error>(), Some(&Error::WebhookUrlMissing));
        }
        let requests = expected["requests"].as_array().unwrap();
        fake.assert_sent_count(requests.len());
        for (send, request) in fake.recorded().iter().zip(requests) {
            assert!(
                send.sent_to(&WebhookUrl::parse(request["url"].as_str().unwrap()).unwrap()),
                "{id}"
            );
            assert_eq!(send.payload, request["json"], "{id}");
            assert!(send.name.is_none());
        }
    }
}

#[tokio::test]
async fn provider_registers_service_and_allows_missing_default_in_production() {
    let app = app("production", &[]).try_create().unwrap();
    app.boot().await.unwrap();

    let first = app.resolve::<MicrosoftTeams>().await;
    let second = app.resolve::<MicrosoftTeams>().await;
    assert!(std::ptr::eq(&*first, &*second));
    assert!(first.config_error().is_none());
    assert!(first.default_webhook().unwrap().is_none());
    assert_eq!(MicrosoftTeamsChannel::NAME, "microsoftTeams");
    assert!(testing::fake(&app).await.is_err());
}

#[tokio::test]
async fn boot_rejects_bad_config_with_redacted_errors() {
    for (key, value, expected) in [
        (
            "TEAMS_WEBHOOK_URL",
            "http://example.test/synthetic-webhook-credential",
            ConfigError::DefaultWebhook,
        ),
        (
            "MICROSOFT_TEAMS_WEBHOOK_URL",
            "https://example.test/synthetic-webhook-credential#fragment",
            ConfigError::DefaultWebhook,
        ),
        (
            "TEAMS_ALLOWED_HOSTS",
            "https://example.test/synthetic-webhook-credential",
            ConfigError::AllowedHosts,
        ),
        (
            "TEAMS_ALLOWED_HOSTS",
            "example.test,,other.test",
            ConfigError::AllowedHosts,
        ),
        ("TEAMS_TIMEOUT", "0", ConfigError::Timeout),
        ("TEAMS_CONNECT_TIMEOUT", "0", ConfigError::Timeout),
    ] {
        let app = app("production", &[(key, value)]).try_create().unwrap();
        let err = app.boot().await.unwrap_err();
        assert!(format!("{err:#}").contains(&expected.to_string()));
        assert!(!format!("{err:?}").contains(SECRET));
    }

    let app = app("testing", &[])
        .with_config(|config, _| {
            config.section_mut::<MicrosoftTeamsConfig>().webhooks.insert(
                "bad".to_owned(),
                "invalid-synthetic-webhook-credential".to_owned(),
            );
        })
        .try_create()
        .unwrap();
    let err = app.boot().await.unwrap_err();
    assert!(format!("{err:#}").contains(&ConfigError::NamedWebhook.to_string()));
    assert!(!format!("{err:?}").contains(SECRET));
}

#[tokio::test]
async fn env_fallback_and_named_and_default_routes() {
    for (primary, fallback, expected) in [(PRIMARY, FALLBACK, PRIMARY), ("", FALLBACK, FALLBACK)] {
        let app = app(
            "testing",
            &[
                ("TEAMS_WEBHOOK_URL", primary),
                ("MICROSOFT_TEAMS_WEBHOOK_URL", fallback),
            ],
        )
        .with_config(|config, _| {
            config
                .section_mut::<MicrosoftTeamsConfig>()
                .webhooks
                .insert("alerts".to_owned(), PRIMARY.to_owned());
        })
        .try_create()
        .unwrap();
        let service = app.resolve::<MicrosoftTeams>().await;
        let fake = testing::fake(&app).await.unwrap();
        let default = WebhookUrl::parse(expected).unwrap();
        let named = WebhookUrl::parse(PRIMARY).unwrap();
        assert_eq!(service.default_webhook().unwrap(), Some(default.clone()));
        assert_eq!(service.named_webhook("alerts").unwrap(), named);
        assert_eq!(
            service.named_webhook("unknown").unwrap_err(),
            ConfigError::UnknownWebhook
        );

        let card = Card::create().title("Status");
        assert_eq!(
            service.send(&card).await.unwrap_err().downcast_ref::<Error>(),
            Some(&Error::WebhookUrlMissing)
        );
        app.scope(async || {
            notification::to(&MicrosoftTeamsTarget::default_webhook())
                .send(TeamsNotification(Some(card.clone())))
                .await
                .unwrap();
            notification::to(&MicrosoftTeamsTarget::named("alerts"))
                .send(TeamsNotification(Some(card.clone())))
                .await
                .unwrap();
            notification::to(&MicrosoftTeamsTarget::named("unknown"))
                .send(TeamsNotification(Some(card.clone().to_webhook(default.clone()))))
                .await
                .unwrap();
        })
        .await;
        service.send_named("alerts", &card).await.unwrap();
        let records = fake.recorded();
        fake.assert_sent_count(4);
        assert!(records[0].sent_to(&default));
        assert!(records[0].name.is_none());
        assert!(records[1].sent_to(&named));
        assert_eq!(records[1].name.as_deref(), Some("alerts"));
        assert!(records[2].sent_to(&default));
        assert!(records[2].name.is_none());
        fake.assert_sent(|record| record.sent_to(&named) && record.name.as_deref() == Some("alerts"));
    }
}

struct Request {
    line: String,
    content_type: String,
    payload: Value,
}

async fn mock(response: Vec<u8>) -> (WebhookUrl, JoinHandle<Request>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = WebhookUrl::parse(format!(
        "http://{}/{SECRET}?sig=synthetic",
        listener.local_addr().unwrap()
    ))
    .unwrap();
    let task = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut connection = BufReader::new(stream);
        let mut line = String::new();
        connection.read_line(&mut line).await.unwrap();
        let mut length = 0;
        let mut content_type = String::new();
        loop {
            let mut header = String::new();
            assert_ne!(
                connection.read_line(&mut header).await.unwrap(),
                0,
                "incomplete HTTP headers"
            );
            if header == "\r\n" {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    length = value.trim().parse().unwrap();
                }
                if name.eq_ignore_ascii_case("content-type") {
                    content_type = value.trim().to_owned();
                }
            }
        }
        let mut body = vec![0; length];
        connection.read_exact(&mut body).await.unwrap();
        connection.get_mut().write_all(&response).await.unwrap();
        Request {
            line,
            content_type,
            payload: serde_json::from_slice(&body).unwrap(),
        }
    });
    (url, task)
}

fn response(status: u16, headers: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}",
        body.len()
    )
    .into_bytes()
}

#[tokio::test]
async fn transport_posts_card_and_accepts_success_statuses() {
    let app = app("testing", &[("TEAMS_ALLOWED_HOSTS", "example.test, 127.0.0.1")])
        .try_create()
        .unwrap();
    let service = app.resolve::<MicrosoftTeams>().await;
    let card = Card::create().title("Loopback");
    for status in [200, 202] {
        let (url, server) = mock(response(status, "", "1")).await;
        let result = service.send(&card.clone().to_webhook(url)).await.unwrap();
        assert_eq!(result.status, status);
        assert_eq!(result.body, b"1");
        let request = server.await.unwrap();
        assert_eq!(request.line, format!("POST /{SECRET}?sig=synthetic HTTP/1.1\r\n"));
        assert_eq!(request.content_type, "application/json");
        assert_eq!(request.payload, card.to_value());
    }
}

#[tokio::test]
async fn transport_rejects_redirect_without_following() {
    let app = app("testing", &[]).try_create().unwrap();
    let service = app.resolve::<MicrosoftTeams>().await;
    let redirect = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let location = format!("Location: http://{}/{SECRET}\r\n", redirect.local_addr().unwrap());
    let (url, server) = mock(response(302, &location, "")).await;
    let error = service.send_to(&url, &Card::create()).await.unwrap_err();
    assert_eq!(
        error.downcast_ref::<Error>(),
        Some(&Error::Communication("HTTP redirect refused".to_owned()))
    );
    server.await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(50), redirect.accept())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn transport_sanitizes_peer_errors_and_preserves_retry_hint() {
    let app = app("testing", &[]).try_create().unwrap();
    let service = app.resolve::<MicrosoftTeams>().await;
    for status in [400, 401, 429, 500] {
        let retry = if status == 429 { "Retry-After: 6\r\n" } else { "" };
        let (url, server) = mock(response(status, retry, &format!("Unauthorized: {SECRET}"))).await;
        let error = service.send_to(&url, &Card::create()).await.unwrap_err();
        assert_eq!(
            error.downcast_ref::<Error>(),
            Some(&Error::Http {
                status,
                description: WITHHELD_DESCRIPTION.to_owned(),
                retry_after: (status == 429).then_some(Duration::from_secs(6)),
            })
        );
        assert!(!format!("{error:?} {error}").contains(SECRET));
        server.await.unwrap();
    }
}

#[tokio::test]
async fn transport_rejects_streamed_body_over_one_mib() {
    let app = app("testing", &[]).try_create().unwrap();
    let service = app.resolve::<MicrosoftTeams>().await;
    let mut reply =
        b"HTTP/1.1 202 Accepted\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".to_vec();
    reply.extend_from_slice(format!("{MAX_RESPONSE_BYTES:x}\r\n").as_bytes());
    reply.resize(reply.len() + MAX_RESPONSE_BYTES, b'x');
    reply.extend_from_slice(b"\r\n1\r\ny\r\n0\r\n\r\n");
    let (url, server) = mock(reply).await;
    let error = service.send_to(&url, &Card::create()).await.unwrap_err();
    assert_eq!(error.downcast_ref::<Error>(), Some(&Error::ResponseTooLarge));
    server.await.unwrap();
}

#[tokio::test]
async fn allowlist_blocks_live_requests_and_fake_records() {
    let app = app("testing", &[("TEAMS_ALLOWED_HOSTS", "allowed.example.test")])
        .try_create()
        .unwrap();
    let service = app.resolve::<MicrosoftTeams>().await;
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = WebhookUrl::parse(format!("http://{}/{SECRET}", server.local_addr().unwrap())).unwrap();
    let error = service.send_to(&url, &Card::create()).await.unwrap_err();
    assert_eq!(error.downcast_ref::<Error>(), Some(&Error::DisallowedHost));
    let fake = testing::fake_for(&service);
    let error = service.send_to(&url, &Card::create()).await.unwrap_err();
    assert_eq!(error.downcast_ref::<Error>(), Some(&Error::DisallowedHost));
    fake.assert_nothing_sent();
    assert!(
        tokio::time::timeout(Duration::from_millis(50), server.accept())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn fake_guard_records_attempts_and_restores_transport() {
    let app = app("testing", &[("TEAMS_WEBHOOK_URL", PRIMARY)])
        .try_create()
        .unwrap();
    let (webhook, server) = mock(response(202, "", "accepted")).await;
    let service = app.resolve::<MicrosoftTeams>().await;
    let card = Card::create().title(SECRET).to_webhook(webhook.clone());

    let previous = testing::fake_for(&service);
    let fake = testing::fake(&app).await.unwrap();
    drop(previous);
    fake.assert_nothing_sent();
    fake.fail_next_with(Error::ResponseTooLarge);
    let error = service.send(&card).await.unwrap_err();
    assert_eq!(error.downcast_ref::<Error>(), Some(&Error::ResponseTooLarge));
    let result = service.send(&card).await.unwrap();
    assert_eq!((result.status, result.body.as_slice()), (200, b"1".as_slice()));
    fake.assert_sent_count(2);
    fake.assert_sent(|send| send.sent_to(&webhook) && send.payload == card.to_value());

    app.scope(async || {
        let config = laravel::config().section::<MicrosoftTeamsConfig>().clone();
        let transport = MicrosoftTeamsTransport::new(&config).unwrap();
        for output in [
            format!("{config:?}"),
            format!("{service:?}"),
            format!("{transport:?}"),
            format!("{fake:?}"),
            format!("{:?}", fake.recorded()),
        ] {
            assert!(!output.contains(SECRET));
        }
    })
    .await;
    drop(fake);
    assert_eq!(service.send(&card).await.unwrap().status, 202);
    server.await.unwrap();
}

#[test]
fn explicit_destinations_cannot_be_serialized_for_framework_delivery() {
    let webhook = WebhookUrl::parse(PRIMARY).unwrap();
    let route = MicrosoftTeamsRoute::Webhook(webhook.clone());
    let message = MicrosoftTeamsDelivery::from(Card::create().to_webhook(webhook));
    assert!(!format!("{route:?} {message:?}").contains(SECRET));
    assert!(
        !serde_json::to_string(&route)
            .unwrap_err()
            .to_string()
            .contains(SECRET)
    );
    assert!(
        !serde_json::to_string(&message)
            .unwrap_err()
            .to_string()
            .contains(SECRET)
    );

    let route = MicrosoftTeamsRoute::Named("alerts".to_owned());
    assert_eq!(
        serde_json::from_str::<MicrosoftTeamsRoute>(&serde_json::to_string(&route).unwrap()).unwrap(),
        route
    );
    let card = Card::create().title("Queued");
    let message = MicrosoftTeamsDelivery::from(card.clone());
    let wire = serde_json::to_string(&message).unwrap();
    let restored: MicrosoftTeamsDelivery = serde_json::from_str(&wire).unwrap();
    assert_eq!(serde_json::to_value(restored).unwrap(), card.to_value());
}

#[tokio::test]
async fn framework_notification_fake_omits_explicit_credentials_from_summaries() {
    let app = app("testing", &[]).try_create().unwrap();
    app.scope(async || {
        let fake = notification::fake();
        let card = Card::create().title("Framework fake").to(PRIMARY).unwrap();
        let target = MicrosoftTeamsTarget::webhook(FALLBACK).unwrap();
        notification::to(&target)
            .send(TeamsNotification(Some(card)))
            .await
            .unwrap();

        fake.assert_sent_times::<TeamsNotification>(1);
        let recorded = fake.sent::<TeamsNotification>();
        assert!(!format!("{:?}", recorded).contains(SECRET));
        let message = recorded[0].message::<MicrosoftTeamsChannel>().unwrap();
        assert!(!format!("{message:?}").contains(SECRET));
    })
    .await;
}

#[tokio::test]
async fn transport_suppresses_retry_after_when_mixed_with_non_utf8_header() {
    let mut raw = b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 5\r\nRetry-After: ".to_vec();
    raw.push(0xff);
    raw.extend_from_slice(b"\r\nContent-Length: 17\r\nConnection: close\r\n\r\nToo Many Requests");

    let (webhook, server) = mock(raw).await;
    let app = app("testing", &[]).try_create().unwrap();
    let error = app
        .resolve::<MicrosoftTeams>()
        .await
        .send_to(&webhook, &Card::create())
        .await
        .unwrap_err();
    assert_eq!(
        error.downcast_ref::<Error>(),
        Some(&Error::Http {
            status: 429,
            description: "Too Many Requests".to_owned(),
            retry_after: None,
        })
    );
    server.await.unwrap();
}

#[tokio::test]
async fn default_allowed_hosts_round_trip_through_config() {
    let app = app("testing", &[])
        .with_config(|config, _| {
            config.section_mut::<MicrosoftTeamsConfig>().allowed_hosts = DEFAULT_TEAMS_ALLOWED_HOSTS
                .iter()
                .map(ToString::to_string)
                .collect();
        })
        .try_create()
        .unwrap();
    app.boot().await.unwrap();
    app.scope(async || {
        let parsed = laravel::config()
            .section::<MicrosoftTeamsConfig>()
            .allowed_host_patterns()
            .unwrap();
        assert_eq!(parsed, DEFAULT_TEAMS_ALLOWED_HOSTS.to_vec());
    })
    .await;
}

#[tokio::test]
async fn queued_routes_resolve_in_the_delivery_job() {
    // The sync queue runs the framework's encrypted delivery job inline.
    let key = "x".repeat(32);
    let app = app(
        "testing",
        &[
            ("APP_KEY", &key),
            ("QUEUE_CONNECTION", "sync"),
            ("TEAMS_WEBHOOK_URL", FALLBACK),
        ],
    )
    .with_config(|config, _| {
        config
            .section_mut::<MicrosoftTeamsConfig>()
            .webhooks
            .insert("alerts".to_owned(), PRIMARY.to_owned());
    })
    .try_create()
    .unwrap();
    let fake = testing::fake(&app).await.unwrap();
    app.scope(async || {
        for target in [
            MicrosoftTeamsTarget::named("alerts"),
            MicrosoftTeamsTarget::default_webhook(),
        ] {
            notification::to(&target)
                .queue(TeamsNotification(Some(Card::create().title("Status"))))
                .await
                .unwrap();
        }
    })
    .await;
    fake.assert_sent_count(2);
    let records = fake.recorded();
    assert!(records[0].sent_to(&WebhookUrl::parse(PRIMARY).unwrap()));
    assert_eq!(records[0].name.as_deref(), Some("alerts"));
    assert!(records[1].sent_to(&WebhookUrl::parse(FALLBACK).unwrap()));
    assert!(records[1].name.is_none());
}
