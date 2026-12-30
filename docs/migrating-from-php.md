# Migrating from PHP

Map classes, methods, configuration, and channel routing from `laravel-notification-channels/microsoft-teams` 2.2.2 in PHP to `laravel-rust-microsoft-teams`.

## API mapping

| PHP (`NotificationChannels\MicrosoftTeams`) | Rust (`laravel_rust_microsoft_teams`) |
| --- | --- |
| `MicrosoftTeamsAdaptiveCard::create()` | `MicrosoftTeamsAdaptiveCard::create()` |
| `$card->title($text)` | `card.title(text)` |
| `$card->fullWidth()` | `card.full_width()` |
| `$card->content([...])` | `card.content([...])` or `card.push_content(block)` |
| `$card->actions([...])` | `card.actions([...])` or `card.push_action(action)` |
| `$card->to($url)` | `card.to(url)?` or `card.to_webhook(webhook)` |
| `$card->getWebhookUrl()` | `card.webhook_url()` (returns `Option<&WebhookUrl>`) |
| `$card->toNotGiven()` | `card.to_not_given()` |
| `$card->toArray()` | `card.to_value()` |
| `TextBlock::create()->setText(...)` | `TextBlock::create().text(...)` |
| `TextBlock::setMaximumLines($n)` | `TextBlock::maximum_lines(n)` |
| `Icon::create()->setName(...)` | `Icon::create().name(...)` |
| `FactSet::create()->setFacts([...])` | `FactSet::create().facts([...])` |
| `Fact::create()->setTitle(...)->setValue(...)` | `Fact::create().title(...).value(...)` |
| `ActionOpenUrl::create()->setTitle(...)->setUrl(...)` | `ActionOpenUrl::create().title(...).url(...)` |
| `MicrosoftTeams::send($url, $data)` | `teams.send_to(&webhook, &card).await?` |
| `MicrosoftTeamsChannel::class` / `'microsoftTeams'` | `MicrosoftTeamsChannel` (`name = "microsoftTeams"`) |
| `MicrosoftTeamsServiceProvider` | `MicrosoftTeamsServiceProvider::new()` |
| `Notification::route(MicrosoftTeamsChannel::class, $url)` | `MicrosoftTeamsTarget::webhook(url)?` or `MicrosoftTeamsTarget::named(name)` |
| `config('services.microsoft_teams.webhook_url')` | `TEAMS_WEBHOOK_URL` / `MicrosoftTeamsConfig::webhook_url` |
| `CouldNotSendNotification` | `Error` (`WebhookUrlMissing`, `InvalidWebhookUrl`, `Http`, `Communication`, ...) |

## Before and after

In PHP:

```php
return MicrosoftTeamsAdaptiveCard::create()
    ->to(config('services.microsoft_teams.webhook_url'))
    ->title('Subscription Created')
    ->fullWidth()
    ->content([
        TextBlock::create()
            ->setText('You received a **new subscription**.')
            ->setWeight('Bolder'),
        FactSet::create()->setFacts([
            Fact::create()->setTitle('Plan')->setValue('Starter'),
        ]),
    ])
    ->actions([
        ActionOpenUrl::create()
            ->setTitle('View Account')
            ->setStyle('Positive')
            ->setUrl('https://example.test/accounts/100'),
    ]);
```

In Rust:

```rust
use laravel_rust_microsoft_teams::{
    ActionOpenUrl, Fact, FactSet, MicrosoftTeamsAdaptiveCard, TextBlock,
};

let card = MicrosoftTeamsAdaptiveCard::create()
    .title("Subscription Created")
    .full_width()
    .push_content(
        TextBlock::create()
            .text("You received a **new subscription**.")
            .weight("Bolder"),
    )
    .push_content(
        FactSet::create().facts([Fact::create().title("Plan").value("Starter")]),
    )
    .push_action(
        ActionOpenUrl::create()
            .title("View Account")
            .style("Positive")
            .url("https://example.test/accounts/100"),
    )
    .to("https://webhook.example.test/workflows/synthetic")
    .expect("valid example webhook");
```

## Wire parity and migration notes

- **Exact Adaptive Card JSON:** `to_value()` emits the same Adaptive Card 1.5 structure as PHP, including explicit `null` for unset properties on `TextBlock`, `Icon`, `FactSet`, `Fact`, and `ActionOpenUrl`, `wrap: true` default on `TextBlock`, and `title()` writing to `body[0]`.
- **Typed card elements instead of duck-typed `toArray()`:** PHP's `content()`, `actions()`, and `FactSet::setFacts()` accept any object with `toArray()`; Rust accepts typed `ContentBlock`, `Action`, and `Fact` values.
- **Setter names drop the `set` prefix:** PHP's `setFontType`, `setHorizontalAlignment`, `setIsSubtle`, and `setMaximumLines` become `font_type`, `horizontal_alignment`, `is_subtle`, and `maximum_lines` in Rust.
- **Framework routing and return type:** PHP builds the card first, calls `routeNotificationFor('microsoftTeams', $notification)` lazily when `toNotGiven()`, and returns `ResponseInterface|null`. Laravel for Rust resolves `Receives<MicrosoftTeamsChannel>::route()` before building the card without a notification argument (use `Some(MicrosoftTeamsRoute::FromCard)` for card-only delivery) and `MicrosoftTeamsChannel::send()` returns `laravel::Result<()>`.
- **Strict webhook URL validation:** `card.to(url)` and `WebhookUrl::parse(url)` require `https://` (or `http://` on a numeric loopback IP `127.0.0.0/8` or `::1`) and reject whitespace, control characters, userinfo, fragments, and dot path segments.
- **Queued notifications keep typed secrets out of queues:** `MicrosoftTeamsRoute::Webhook` and `MicrosoftTeamsDelivery` with an attached `WebhookUrl` refuse serialization so bearer webhook URLs are never written into queue storage (core `MicrosoftTeamsAdaptiveCard::serialize` omits the destination and serializes only the card payload). Use `MicrosoftTeamsRoute::Named("alerts".into())` or `MicrosoftTeamsRoute::Default` for queued notifications.
- **No redirects and bounded responses:** `MicrosoftTeamsTransport` disables redirect following and caps responses at 1 MiB (`MAX_RESPONSE_BYTES`), and `Client` rejects 3xx responses with `Error::Communication` (PHP's default HTTP client can follow or return 3xx responses).
- **Redacted error messages:** HTTP and transport errors return typed `Error` variants, filter peer text through a fixed allowlist (`WITHHELD_DESCRIPTION`), and never echo webhook URLs or query parameters (`sig=...`).
