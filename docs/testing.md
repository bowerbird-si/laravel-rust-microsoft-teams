# Testing

Intercept Microsoft Teams webhook calls in tests with `testing::fake()`, inspect recorded Adaptive Card payloads, and script delivery failures without contacting the network.

## Intercept sends in a Laravel test

`testing::fake(&app)` attaches a scoped test double to the `MicrosoftTeams` container singleton and removes it automatically when the returned `MicrosoftTeamsFake` guard drops.

```rust
use laravel::{Application, config::Env};
use laravel_rust_microsoft_teams::{
    MicrosoftTeams, MicrosoftTeamsAdaptiveCard, MicrosoftTeamsServiceProvider, TextBlock,
    WebhookUrl, testing,
};

async fn assert_card_sent() -> Result<(), Box<dyn std::error::Error>> {
    let app = Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "testing")]))
        .with_providers(|providers| {
            providers.add(MicrosoftTeamsServiceProvider::new());
        })
        .try_create()?;

    let fake = testing::fake(&app).await.map_err(|error| error.to_string())?;
    let webhook = WebhookUrl::parse("https://webhook.example.test/workflows/synthetic")?;
    let card = MicrosoftTeamsAdaptiveCard::create()
        .title("Release Ready")
        .push_content(TextBlock::create().text("v0.1.0 is queued."));

    app.resolve::<MicrosoftTeams>()
        .await
        .send_to(&webhook, &card)
        .await
        .map_err(|error| error.to_string())?;

    fake.assert_sent_count(1);
    fake.assert_sent(|send| send.sent_to(&webhook) && send.payload == card.to_value());
    Ok(())
}
```

`testing::fake(&app)` requires `APP_ENV=testing` and returns an error in other environments so test doubles cannot be accidentally installed in production. Use `testing::fake_for(&service)` when unit-testing a standalone `MicrosoftTeams` instance.

## Assertions and failure scripting

`MicrosoftTeamsFake` provides:

- `assert_sent_count(n)` — verifies the exact number of sends recorded.
- `assert_nothing_sent()` — verifies zero sends were recorded.
- `assert_sent(predicate)` — verifies at least one `RecordedSend` matches.
- `recorded()` — returns `Vec<RecordedSend>` in call order.
- `fail_next_with(error)` — scripts an `Error` for the next send attempt in FIFO order.

Each `RecordedSend` exposes `payload: serde_json::Value`, `name: Option<String>` (the named webhook profile, if used), and `sent_to(&WebhookUrl) -> bool` (constant-time destination check). Its `Debug` output redacts the webhook URL.

## Testing HTTP transport against a loopback server

To test live HTTP transport behaviour (timeouts, 202 Accepted, 3xx redirect rejection, 1 MiB response limits, or `Retry-After` parsing), bind a local `tokio::net::TcpListener` on `127.0.0.1:0` and pass `http://127.0.0.1:<port>/...` to `WebhookUrl::parse`. Loopback `http://` requests bypass ambient proxy variables automatically. Never send tests to real Microsoft Teams endpoints.
