# Configuration

Configure default and named Microsoft Teams webhook URLs, optional outbound host allowlists, and HTTP timeouts using `MicrosoftTeamsConfig` and environment variables.

## Environment variables

| Variable | Config field | Default | Purpose |
| --- | --- | --- | --- |
| `TEAMS_WEBHOOK_URL` | `webhook_url` | `None` | Default webhook URL for `MicrosoftTeamsRoute::Default`. |
| `MICROSOFT_TEAMS_WEBHOOK_URL` | `webhook_url` | `None` | Fallback when `TEAMS_WEBHOOK_URL` is unset or blank. |
| `TEAMS_ALLOWED_HOSTS` | `allowed_hosts` | `[]` (disabled) | Comma-separated host allowlist (exact hosts or `*.suffix` patterns). |
| `TEAMS_TIMEOUT` | `timeout` | `30` seconds | Total per-request HTTP timeout. Must be greater than zero. |
| `TEAMS_CONNECT_TIMEOUT` | `connect_timeout` | `10` seconds | TCP and TLS connect timeout. Must be greater than zero. |

`MicrosoftTeamsConfig` reads `TEAMS_WEBHOOK_URL` and `MICROSOFT_TEAMS_WEBHOOK_URL` as raw strings so environment parse errors never echo bearer webhook URLs.

## Programmatic configuration and named webhooks

Register named webhooks and host policies in `Application::configure().with_config(...)`:

```rust
use std::time::Duration;

use laravel::Application;
use laravel_rust_microsoft_teams::{
    DEFAULT_TEAMS_ALLOWED_HOSTS, MicrosoftTeamsConfig, MicrosoftTeamsServiceProvider,
};

let _builder = Application::configure()
    .with_providers(|providers| {
        providers.add(MicrosoftTeamsServiceProvider::new());
    })
    .with_config(|config, _env| {
        let teams = config.section_mut::<MicrosoftTeamsConfig>();
        teams.webhooks.insert(
            "deployments".into(),
            "https://webhook.example.test/workflows/deployments?sig=synthetic".into(),
        );
        teams.webhooks.insert(
            "alerts".into(),
            "https://webhook.example.test/workflows/alerts?sig=synthetic".into(),
        );
        // Restrict destinations to your allowlisted hosts (for live Teams/Power Automate
        // webhooks, use `DEFAULT_TEAMS_ALLOWED_HOSTS.iter().map(ToString::to_string).collect()`).
        let mut allowed: Vec<String> = DEFAULT_TEAMS_ALLOWED_HOSTS
            .iter()
            .map(ToString::to_string)
            .collect();
        allowed.push("webhook.example.test".into());
        teams.allowed_hosts = allowed;
        teams.timeout = Duration::from_secs(15).into();
        teams.connect_timeout = Duration::from_secs(5).into();
    });
```

## Host allowlists

`DEFAULT_TEAMS_ALLOWED_HOSTS` lists the standard Microsoft Teams and Power Automate webhook domains:

- `*.webhook.office.com`
- `outlook.office.com`
- `outlook.office365.com`
- `*.logic.azure.com`
- `*.api.powerplatform.com`

When `allowed_hosts` is non-empty, every outbound send checks the parsed host before contacting the network and returns `Error::DisallowedHost` if it does not match.

## Boot validation

`MicrosoftTeamsServiceProvider::boot()` resolves `MicrosoftTeams` (which parses and validates the configured webhooks, host patterns, and timeouts during service construction) and calls `MicrosoftTeams::check()`.

- An absent `TEAMS_WEBHOOK_URL` is allowed at boot because notifications may route via named webhooks, notifiable routes, or `card.to(...)`.
- Invalid configured URLs (`ConfigError::DefaultWebhook`, `ConfigError::NamedWebhook`), invalid host patterns (`ConfigError::AllowedHosts`), or zero timeouts (`ConfigError::Timeout`) fail application boot with fixed error messages that never print URL values.
