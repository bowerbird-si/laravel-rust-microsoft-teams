# Getting started

Install `laravel-rust-microsoft-teams`, register `MicrosoftTeamsServiceProvider`, build an Adaptive Card, and deliver it to a Microsoft Teams incoming webhook or Power Automate workflow.

## Prerequisites

- Rust 1.99 or newer (edition 2024).
- A Laravel for Rust 0.3 application (or use `laravel-rust-microsoft-teams-core` standalone without the framework).
- A Microsoft Teams incoming webhook or Power Automate workflow URL for live delivery.

## Installation

Add the crate to `Cargo.toml`:

```toml
[dependencies]
laravel-rust-microsoft-teams = { git = "https://github.com/bowerbird-si/laravel-rust-microsoft-teams" }
```

For framework-free Adaptive Card building and webhook transport:

```toml
[dependencies]
laravel-rust-microsoft-teams-core = { git = "https://github.com/bowerbird-si/laravel-rust-microsoft-teams" }
```

## Register the service provider

Add `MicrosoftTeamsServiceProvider` when configuring your Laravel for Rust application:

```rust
use laravel::Application;
use laravel_rust_microsoft_teams::MicrosoftTeamsServiceProvider;

let _builder = Application::configure().with_providers(|providers| {
    providers.add(MicrosoftTeamsServiceProvider::new());
});
```

Set a default webhook URL in the environment if your notifications use `MicrosoftTeamsRoute::Default`:

```shellscript
TEAMS_WEBHOOK_URL=https://webhook.example.test/workflows/synthetic/triggers/manual/paths/invoke
```

`MICROSOFT_TEAMS_WEBHOOK_URL` is read as a fallback when `TEAMS_WEBHOOK_URL` is unset or blank. Both are optional at boot because cards and notifiables can also supply destinations per notification.

## Send your first card

This runnable example builds an Adaptive Card with a heading, body text, facts, and a URL button, and verifies delivery using `testing::fake()` with no network calls:

```rust
use laravel::{Application, config::Env};
use laravel_rust_microsoft_teams::{
    ActionOpenUrl, Fact, FactSet, MicrosoftTeams, MicrosoftTeamsAdaptiveCard,
    MicrosoftTeamsServiceProvider, TextBlock, testing,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = Application::configure()
        .replace_env(Env::from_iter([("APP_ENV", "testing")]))
        .with_providers(|providers| {
            providers.add(MicrosoftTeamsServiceProvider::new());
        })
        .try_create()?;
    let fake = testing::fake(&app).await.map_err(|error| error.to_string())?;

    let card = MicrosoftTeamsAdaptiveCard::create()
        .title("Deployment complete")
        .full_width()
        .push_content(TextBlock::create().text("All checks passed."))
        .push_content(FactSet::create().facts([Fact::create().title("Environment").value("Staging")]))
        .push_action(
            ActionOpenUrl::create()
                .title("View report")
                .url("https://example.test/report"),
        )
        .to("https://example.test/webhook/synthetic")?;

    app.resolve::<MicrosoftTeams>()
        .await
        .send(&card)
        .await
        .map_err(|error| error.to_string())?;
    fake.assert_sent_count(1);
    fake.assert_sent(|send| send.payload == card.to_value());

    Ok(())
}
```

Run it directly from the repository with `cargo run --example quickstart`.

## Next

- Learn every card element in [Adaptive Cards](adaptive-cards.md).
- Set up named webhooks and host allowlists in [Configuration](configuration.md).
- Wire `MicrosoftTeamsChannel` into your notifications in the [Cookbook](cookbook.md).
