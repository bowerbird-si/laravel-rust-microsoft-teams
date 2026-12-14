//! Conformance tests against the pinned PHP card and client fixtures.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::Duration;

use laravel_rust_microsoft_teams_core::{
    ActionOpenUrl, Client, Error, Fact, FactSet, HttpRequest, HttpResponse, Icon,
    MicrosoftTeamsAdaptiveCard as Card, TextBlock, Transport, TransportError, WebhookUrl,
};
use serde_json::{Value, json};

const PHP_EXCEPTION: &str = "NotificationChannels\\MicrosoftTeams\\Exceptions\\CouldNotSendNotification";

fn fixtures(source: &str) -> Vec<Value> {
    let fixtures: Value = serde_json::from_str(source).unwrap();
    let cases = fixtures["cases"].as_array().unwrap();
    let mut ids = BTreeSet::new();
    assert!(!cases.is_empty());
    for case in cases {
        assert!(ids.insert(text(case, "id")), "duplicate fixture ID");
    }
    cases.clone()
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("missing string fixture field {key}"))
}

fn items<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key]
        .as_array()
        .unwrap_or_else(|| panic!("missing array fixture field {key}"))
}

fn assert_json(actual: &Value, expected: &Value, id: &str) {
    // Comparing the encoded strings checks insertion order as well as keys and values.
    assert_eq!(actual.to_string(), expected.to_string(), "{id}");
}

fn text_blocks(values: &[Value]) -> impl Iterator<Item = laravel_rust_microsoft_teams_core::ContentBlock> {
    values
        .iter()
        .map(|value| TextBlock::create().text(value.as_str().unwrap()).into())
}

fn action(value: &Value) -> ActionOpenUrl {
    ActionOpenUrl::create()
        .title(text(value, "title"))
        .url(text(value, "url"))
}

fn fact(value: &Value) -> Fact {
    Fact::create()
        .title(text(value, "title"))
        .value(text(value, "value"))
}

fn combined_card() -> Card {
    Card::create()
        .title("Subscription Created")
        .full_width()
        .content([
            TextBlock::create()
                .text("You received a **new subscription**.")
                .font_type("Monospace")
                .weight("Bolder")
                .size("ExtraLarge")
                .spacing("ExtraLarge")
                .style("Heading")
                .horizontal_alignment("Center")
                .separator(true)
                .into(),
            Icon::create()
                .name("Alert")
                .color("Accent")
                .style("Filled")
                .into(),
            FactSet::create()
                .spacing("ExtraLarge")
                .separator(true)
                .facts([
                    Fact::create().title("Plan").value("Starter"),
                    Fact::create().title("Created").value("Today"),
                ])
                .into(),
        ])
        .push_action(
            ActionOpenUrl::create()
                .mode("Primary")
                .style("Positive")
                .title("View Account")
                .url("https://example.test/accounts/100"),
        )
}

#[test]
fn cards_match_php() {
    for case in fixtures(include_str!("../../../conformance/fixtures/card.json")) {
        let id = text(&case, "id");
        let input = &case["input"];
        let expected = &case["expected"];

        let card = match id {
            "card:create:default" => {
                let card = Card::create();
                assert_eq!(json!(card.to_not_given()), expected["to_not_given"], "{id}");
                assert_json(&Card::default().to_value(), &expected["payload"], id);
                assert_json(&Card::new().to_value(), &expected["payload"], id);
                card
            }
            "card:title:basic" => Card::create().title(text(input, "title")),
            "card:title:overwrite" => items(input, "titles")
                .iter()
                .fold(Card::create(), |card, title| card.title(title.as_str().unwrap())),
            "card:title:after-content-overwrites-index-zero" => Card::create()
                .content(text_blocks(items(input, "content_first")))
                .title(text(input, "title_after")),
            "card:full-width" => {
                assert_eq!(input["full_width"], true, "{id}");
                Card::create().full_width()
            }
            "card:to:valid" => {
                let card = Card::create().to(text(input, "webhook_url")).unwrap();
                assert_eq!(expected["ok"], true, "{id}");
                assert_eq!(json!(card.to_not_given()), expected["to_not_given"], "{id}");
                assert_eq!(
                    json!(card.webhook_url().unwrap().expose_secret()),
                    expected["webhook_url"],
                    "{id}"
                );
                continue;
            }
            "card:to:not-given-default" => {
                assert_eq!(input["call_to"], false, "{id}");
                assert_eq!(
                    json!(Card::create().to_not_given()),
                    expected["to_not_given"],
                    "{id}"
                );
                continue;
            }
            "card:to:empty-throws" | "card:to:null-throws" => {
                // A missing PHP nullable string is represented by an empty Rust string.
                let result = Card::create().to(input["webhook_url"].as_str().unwrap_or_default());
                assert_eq!(result.unwrap_err(), Error::WebhookUrlMissing, "{id}");
                assert_eq!(expected["ok"], false, "{id}");
                assert_eq!(expected["exception"], PHP_EXCEPTION, "{id}");
                assert_eq!(
                    expected["message"],
                    "Webhook url is required. Tried to send a teams notification without a webhook url.",
                    "{id}"
                );
                continue;
            }
            "card:content:text-block-empty-defaults" => {
                let block = TextBlock::create();
                assert_json(&block.to_value(), &expected["block"], id);
                Card::create().push_content(block)
            }
            "card:content:text-blocks-defaults" => Card::create().content(text_blocks(items(input, "texts"))),
            "card:content:text-block-all-options" => {
                let block = TextBlock::create()
                    .text(text(input, "text"))
                    .color(text(input, "color"))
                    .wrap(input["wrap"].as_bool().unwrap())
                    .spacing(text(input, "spacing"))
                    .separator(input["separator"].as_bool().unwrap())
                    .font_type(text(input, "fontType"))
                    .size(text(input, "size"))
                    .weight(text(input, "weight"))
                    .is_subtle(input["isSubtle"].as_bool().unwrap())
                    .style(text(input, "style"))
                    .horizontal_alignment(text(input, "horizontalAlignment"))
                    .maximum_lines(input["maxLines"].as_i64().unwrap());
                assert_json(&block.to_value(), &expected["block"], id);
                Card::create().push_content(block)
            }
            "card:content:icon-minimal" => {
                let block = Icon::create().name(text(input, "name"));
                assert_json(&block.to_value(), &expected["block"], id);
                Card::create().content([block.clone().into(), block.into()])
            }
            "card:content:icon-all-options" => {
                let block = Icon::create()
                    .name(text(input, "name"))
                    .color(text(input, "color"))
                    .spacing(text(input, "spacing"))
                    .separator(input["separator"].as_bool().unwrap())
                    .size(text(input, "size"))
                    .style(text(input, "style"))
                    .horizontal_alignment(text(input, "horizontalAlignment"));
                assert_json(&block.to_value(), &expected["block"], id);
                Card::create().push_content(block)
            }
            "card:content:fact-minimal" => {
                assert_json(&fact(input).to_value(), &expected["fact"], id);
                assert_json(&Fact::create().to_value(), &expected["empty_fact"], id);
                continue;
            }
            "card:content:fact-set-empty" => {
                let block = FactSet::create();
                assert_json(&block.to_value(), &expected["block"], id);
                Card::create().push_content(block.facts(items(input, "facts").iter().map(fact)))
            }
            "card:content:fact-set-all-options" => {
                let block = FactSet::create()
                    .spacing(text(input, "spacing"))
                    .separator(input["separator"].as_bool().unwrap())
                    .facts([Fact::create().title("Replaced")])
                    .facts(items(input, "facts").iter().map(fact));
                assert_json(&block.to_value(), &expected["block"], id);
                Card::create().push_content(block)
            }
            "card:content:append-multiple-calls" => items(input, "batches")
                .iter()
                .fold(Card::create(), |card, batch| {
                    card.content(text_blocks(batch.as_array().unwrap()))
                }),
            "card:actions:open-url-minimal" => {
                let action = action(input);
                assert_json(&action.to_value(), &expected["action"], id);
                assert_json(&ActionOpenUrl::create().to_value(), &expected["empty_action"], id);
                Card::create().push_action(action)
            }
            "card:actions:open-url-all-options" => {
                let action = action(input)
                    .mode(text(input, "mode"))
                    .style(text(input, "style"));
                assert_json(&action.to_value(), &expected["action"], id);
                Card::create().push_action(action)
            }
            "card:actions:append-multiple-calls" => {
                items(input, "batches")
                    .iter()
                    .fold(Card::create(), |card, batch| {
                        card.actions(batch.as_array().unwrap().iter().map(|value| action(value).into()))
                    })
            }
            "card:full:combined-card" => combined_card(),
            _ => panic!("unhandled PHP fixture {id}"),
        };
        assert_json(&card.to_value(), &expected["payload"], id);
        assert_eq!(
            serde_json::to_string(&card).unwrap(),
            expected["payload"].to_string(),
            "{id}"
        );
    }
}

struct RecordingTransport<'a> {
    requests: &'a Mutex<Vec<HttpRequest>>,
    response: Option<Result<HttpResponse, TransportError>>,
}

impl Transport for RecordingTransport<'_> {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.requests.lock().unwrap().push(request);
        self.response.clone().expect("fixture did not expect a request")
    }
}

fn mock_response(mock: &Value) -> Option<Result<HttpResponse, TransportError>> {
    if mock.is_null() {
        return None;
    }
    if let Some(kind) = mock["transport_error"].as_str() {
        return Some(Err(TransportError::Connect(
            match kind {
                "connect" => "Connection refused",
                "unexpected" => "Unexpected transport failure",
                _ => panic!("unknown mock transport error: {kind}"),
            }
            .to_owned(),
        )));
    }

    let headers = mock["retry_after"]
        .as_str()
        .map(|value| ("Retry-After".to_owned(), value.to_owned()))
        .into_iter()
        .collect();
    Some(Ok(HttpResponse {
        status: mock["status"].as_u64().unwrap().try_into().unwrap(),
        headers,
        body: text(mock, "body").as_bytes().to_vec(),
    }))
}

#[tokio::test]
async fn client_matches_php() {
    for case in fixtures(include_str!("../../../conformance/fixtures/client.json")) {
        let id = text(&case, "id");
        let input = &case["input"];
        let mock = &case["mock_response"];
        let expected = &case["expected"]["outcome"];
        let requests = Mutex::new(Vec::new());
        let client = Client::new(RecordingTransport {
            requests: &requests,
            response: mock_response(mock),
        });

        let result = match WebhookUrl::parse(text(input, "url")) {
            Ok(url) => client.send_payload(&url, &input["payload"]).await,
            Err(error) => Err(error),
        };
        assert_eq!(json!(result.is_ok()), expected["ok"], "{id}");
        if result.is_err() {
            assert_eq!(expected["exception"], PHP_EXCEPTION, "{id}");
        }

        match id {
            "client:send:basic-200" | "client:send:accepted-202" => {
                let response = result.unwrap();
                assert_eq!(json!(response.status), expected["status"], "{id}");
                assert_eq!(response.body, text(expected, "body").as_bytes(), "{id}");
            }
            "client:error:missing-webhook-url" => {
                assert_eq!(result.unwrap_err(), Error::WebhookUrlMissing, "{id}");
                assert!(
                    text(expected, "message").starts_with("Microsoft Teams webhook url is missing."),
                    "{id}"
                );
                assert_eq!(
                    client.send_card(&Card::create()).await.unwrap_err(),
                    Error::WebhookUrlMissing,
                    "{id}"
                );
            }
            "client:error:http-400-bad-request"
            | "client:error:http-401-unauthorized"
            | "client:error:http-404-not-found"
            | "client:error:http-429-rate-limited"
            | "client:error:http-500-server-error" => {
                let status: u16 = mock["status"].as_u64().unwrap().try_into().unwrap();
                let body = text(mock, "body");
                assert_eq!(
                    text(expected, "message"),
                    format!(
                        "Microsoft Teams responded with an error `{status} - HTTP request returned status code {status}:\n{body}\n`"
                    ),
                    "{id}"
                );
                let description = if id == "client:error:http-401-unauthorized" {
                    "The authentication credentials are not valid."
                } else {
                    body
                };
                assert_eq!(
                    result.unwrap_err(),
                    Error::Http {
                        status,
                        description: description.to_owned(),
                        retry_after: (id == "client:error:http-429-rate-limited")
                            .then_some(Duration::from_secs(5)),
                    },
                    "{id}"
                );
            }
            "client:error:communication-connect" | "client:error:communication-unexpected" => {
                let description = if id == "client:error:communication-connect" {
                    "Connection refused"
                } else {
                    "Unexpected transport failure"
                };
                assert_eq!(
                    text(expected, "message"),
                    format!("The communication with Microsoft Teams failed. `{description}`"),
                    "{id}"
                );
                assert_eq!(
                    result.unwrap_err(),
                    Error::Communication(description.to_owned()),
                    "{id}"
                );
            }
            _ => panic!("unhandled PHP fixture {id}"),
        }

        let requests = requests.into_inner().unwrap();
        let expected_requests = items(&case["expected"], "requests");
        assert_eq!(requests.len(), expected_requests.len(), "{id}");
        for (request, expected) in requests.iter().zip(expected_requests) {
            assert_eq!(json!(request.method.as_str()), expected["method"], "{id}");
            assert_eq!(json!(request.url.expose_secret()), expected["url"], "{id}");
            assert_eq!(
                json!(
                    request
                        .headers
                        .iter()
                        .map(|(name, value)| (name.clone(), json!(value)))
                        .collect::<serde_json::Map<String, Value>>()
                ),
                expected["headers"],
                "{id}"
            );
            assert_json(
                &serde_json::from_slice(&request.body).unwrap(),
                &expected["json"],
                id,
            );
        }
    }
}
