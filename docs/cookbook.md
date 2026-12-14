# Cookbook

Complete recipes for sending Adaptive Cards through `MicrosoftTeamsChannel`, routing by named webhook, skipping conditional notifications, and using the core crate directly.

## Recipe 1: Send a notification through `MicrosoftTeamsChannel`

**Goal:** Implement a notification for `MicrosoftTeamsChannel` and send it to an anonymous target or model.

**Setup:** Register `MicrosoftTeamsServiceProvider` in your Laravel for Rust application.

```rust
use laravel::notification::{self, Notification, Receives, ToChannel};
use laravel_rust_microsoft_teams::{
    ActionOpenUrl, Fact, FactSet, MicrosoftTeamsAdaptiveCard, MicrosoftTeamsChannel,
    MicrosoftTeamsDelivery, MicrosoftTeamsRoute, MicrosoftTeamsTarget, TextBlock,
};

#[derive(Debug)]
struct SubscriptionCreated {
    plan: String,
    account_url: String,
}

struct BillingTeam;

impl Receives<MicrosoftTeamsChannel> for BillingTeam {
    fn route(&self) -> Option<MicrosoftTeamsRoute> {
        Some(MicrosoftTeamsRoute::Named("billing".into()))
    }
}

impl Notification<BillingTeam> for SubscriptionCreated {
    type Channels = MicrosoftTeamsChannel;
}

impl ToChannel<MicrosoftTeamsChannel, BillingTeam> for SubscriptionCreated {
    fn message(&self, _notifiable: &BillingTeam) -> laravel::Result<impl Into<MicrosoftTeamsDelivery>> {
        Ok(MicrosoftTeamsAdaptiveCard::create()
            .title("Subscription Created")
            .full_width()
            .push_content(TextBlock::create().text("A customer upgraded their plan."))
            .push_content(
                FactSet::create()
                    .separator(true)
                    .facts([Fact::create().title("Plan").value(&self.plan)]),
            )
            .push_action(
                ActionOpenUrl::create()
                    .title("View Account")
                    .mode("Primary")
                    .style("Positive")
                    .url(&self.account_url),
            ))
    }
}

impl Notification<MicrosoftTeamsTarget> for SubscriptionCreated {
    type Channels = MicrosoftTeamsChannel;
}

impl ToChannel<MicrosoftTeamsChannel, MicrosoftTeamsTarget> for SubscriptionCreated {
    fn message(
        &self,
        _notifiable: &MicrosoftTeamsTarget,
    ) -> laravel::Result<impl Into<MicrosoftTeamsDelivery>> {
        Ok(MicrosoftTeamsAdaptiveCard::create()
            .title("Subscription Created")
            .push_content(TextBlock::create().text("A customer upgraded their plan.")))
    }
}

async fn notify_billing() -> laravel::Result<()> {
    notification::to(&BillingTeam)
        .send(SubscriptionCreated {
            plan: "Team".into(),
            account_url: "https://example.test/accounts/42".into(),
        })
        .await?;

    // Or send on-demand to a named webhook without a model:
    let target = MicrosoftTeamsTarget::named("billing");
    notification::to(&target)
        .send(SubscriptionCreated {
            plan: "Team".into(),
            account_url: "https://example.test/accounts/42".into(),
        })
        .await?;
    Ok(())
}
```

**How it works and pitfalls:** Returning `MicrosoftTeamsRoute::Named("billing".into())` keeps the webhook credential out of serialized job payloads, so the notification is safe to queue. If `"billing"` is missing from `MicrosoftTeamsConfig::webhooks`, delivery fails with `ConfigError::UnknownWebhook`.

## Recipe 2: Card-level destination precedence and on-demand delivery

**Goal:** Override a notifiable's route from the card itself, or send when the notifiable provides no route.

```rust
use laravel_rust_microsoft_teams::{
    MicrosoftTeamsAdaptiveCard, MicrosoftTeamsDelivery, MicrosoftTeamsTarget, TextBlock,
};

fn build_direct_card(webhook_url: &str) -> Result<MicrosoftTeamsDelivery, laravel_rust_microsoft_teams::Error> {
    let card = MicrosoftTeamsAdaptiveCard::create()
        .title("Incident Escalation")
        .push_content(TextBlock::create().text("On-call response required."))
        .to(webhook_url)?;
    Ok(card.into())
}

// Pair with MicrosoftTeamsTarget::from_card() for immediate on-demand sends:
let _target = MicrosoftTeamsTarget::from_card();
```

**How it works and pitfalls:** Matching PHP's `MicrosoftTeamsChannel::send()`, a webhook attached via `card.to(...)` always takes precedence over the notifiable's route. Because `MicrosoftTeamsDelivery` refuses to serialize an attached `WebhookUrl`, use `MicrosoftTeamsRoute::Named` or `MicrosoftTeamsRoute::Default` whenever a notification is queued.

## Recipe 3: Skip delivery conditionally

**Goal:** Decide inside the notification or on the notifiable not to send a Teams message.

```rust
use laravel_rust_microsoft_teams::{
    MicrosoftTeamsAdaptiveCard, MicrosoftTeamsDelivery, TextBlock,
};

fn build_optional_card(should_notify: bool) -> MicrosoftTeamsDelivery {
    let card = should_notify.then(|| {
        MicrosoftTeamsAdaptiveCard::create()
            .title("Threshold Reached")
            .push_content(TextBlock::create().text("Queue depth exceeded limit."))
    });
    MicrosoftTeamsDelivery::from(card)
}
```

**How it works and pitfalls:** Converting `Option<MicrosoftTeamsAdaptiveCard>::None` into `MicrosoftTeamsDelivery` mirrors PHP returning `null` from `toMicrosoftTeams()`: the channel returns `Ok(())` without resolving a webhook URL or making an HTTP call. Returning `None` from `Receives::route()` skips message construction altogether.

## Recipe 4: Use `laravel-rust-microsoft-teams-core` without Laravel

**Goal:** Build Adaptive Cards and send them over a custom async `Transport` in a standalone Rust service or CLI.

```rust
use laravel_rust_microsoft_teams_core::{
    Client, DEFAULT_TEAMS_ALLOWED_HOSTS, HttpRequest, HttpResponse,
    MicrosoftTeamsAdaptiveCard, TextBlock, Transport, TransportError, WebhookUrl,
};

struct NoopTransport;

impl Transport for NoopTransport {
    async fn send(&self, _request: HttpRequest) -> Result<HttpResponse, TransportError> {
        Ok(HttpResponse {
            status: 202,
            headers: Vec::new(),
            body: Vec::new(),
        })
    }
}

async fn send_standalone() -> Result<(), laravel_rust_microsoft_teams_core::Error> {
    let client = Client::new(NoopTransport).with_allowed_hosts(DEFAULT_TEAMS_ALLOWED_HOSTS.to_vec());
    let webhook = WebhookUrl::parse(
        "https://prod.logic.azure.com/workflows/synthetic/triggers/manual/paths/invoke?sig=synthetic",
    )?;
    let card = MicrosoftTeamsAdaptiveCard::create()
        .title("Standalone Alert")
        .push_content(TextBlock::create().text("Sent from core."));
    let response = client.send(&webhook, &card).await?;
    assert_eq!(response.status, 202);
    Ok(())
}
```

**How it works and pitfalls:** `Client::send()` accepts any 2xx response (including `200 OK` from legacy connectors and `202 Accepted` from Power Automate Workflows), turns 3xx responses into `Error::Communication`, enforces `MAX_RESPONSE_BYTES` (1 MiB), and maps 4xx/5xx responses to `Error::Http` with allowlisted peer diagnostics. Custom `Transport` implementations remain responsible for disabling HTTP redirect following and streaming caps on the wire.
