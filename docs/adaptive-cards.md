# Adaptive Cards

Build Microsoft Teams Adaptive Card 1.5 JSON envelopes with `MicrosoftTeamsAdaptiveCard`, content blocks (`TextBlock`, `Icon`, `FactSet`, `Fact`), and actions (`ActionOpenUrl`).

## Envelope shape

`MicrosoftTeamsAdaptiveCard::create()` initializes the exact Teams attachment envelope emitted by `laravel-notification-channels/microsoft-teams` v2.2.2:

```json
{
  "type": "message",
  "attachments": [
    {
      "contentType": "application/vnd.microsoft.card.adaptive",
      "contentUrl": null,
      "content": {
        "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
        "type": "AdaptiveCard",
        "version": "1.5",
        "body": [],
        "actions": []
      }
    }
  ]
}
```

Every optional property on `TextBlock`, `Icon`, `FactSet`, `Fact`, and `ActionOpenUrl` serializes as an explicit JSON `null` when unset, matching PHP's `toArray()` output.

## Card methods

| Method | Behaviour |
| --- | --- |
| `create()` / `new()` | Creates an empty Adaptive Card 1.5 message envelope with no destination. |
| `title(text)` | Sets `body[0]` to a heading `TextBlock` (`wrap: true`, `style: "heading"`, `weight: "bolder"`, `size: "large"`). Calling `title()` after `content()` overwrites `body[0]`, matching PHP. |
| `full_width()` | Sets `content.msteams.width = "Full"`. Omitted when not called. |
| `content(blocks)` / `push_content(block)` | Appends `ContentBlock` items to `content.body`. Repeated calls append. |
| `actions(actions)` / `push_action(action)` | Appends `Action` items to `content.actions`. Repeated calls append. |
| `to(url)` / `to_webhook(webhook)` | Validates and attaches a `WebhookUrl` destination. `to("")` returns `Error::WebhookUrlMissing`; invalid URLs return `Error::InvalidWebhookUrl`. |
| `webhook_url()` / `to_not_given()` | Inspects whether a destination is attached. |
| `to_value()` | Returns the complete `serde_json::Value` payload without including the webhook URL. |

## Content blocks

### TextBlock

`TextBlock::create()` defaults `wrap` to `true` and all other optional fields to `null`. Supported setters:

- `text(str)` — Markdown-enabled text content.
- `color(str)` — e.g. `"Default"`, `"Dark"`, `"Light"`, `"Accent"`, `"Good"`, `"Warning"`, `"Attention"`.
- `wrap(bool)` — defaults to `true`.
- `spacing(str)` — e.g. `"None"`, `"Small"`, `"Default"`, `"Medium"`, `"Large"`, `"ExtraLarge"`, `"Padding"`.
- `separator(bool)` — draws a divider line above the block when `true`.
- `font_type(str)` — e.g. `"Default"`, `"Monospace"`.
- `size(str)` — e.g. `"Small"`, `"Default"`, `"Medium"`, `"Large"`, `"ExtraLarge"`.
- `weight(str)` — e.g. `"Lighter"`, `"Default"`, `"Bolder"`.
- `is_subtle(bool)` — dims text styling when `true`.
- `style(str)` — e.g. `"Default"`, `"ColumnHeader"`, `"Heading"`.
- `horizontal_alignment(str)` — e.g. `"Left"`, `"Center"`, `"Right"`.
- `maximum_lines(i64)` — maximum rendered line count (`maxLines` in JSON).

```rust
use laravel_rust_microsoft_teams::TextBlock;

let block = TextBlock::create()
    .text("Deployment **v0.1.0** completed.")
    .font_type("Monospace")
    .weight("Bolder")
    .size("ExtraLarge")
    .spacing("ExtraLarge")
    .style("Heading")
    .horizontal_alignment("Center")
    .separator(true);
```

### Icon

`Icon::create()` sets `type: "Icon"` with setters `name`, `color`, `spacing`, `separator`, `size`, `style`, and `horizontal_alignment`.

```rust
use laravel_rust_microsoft_teams::Icon;

let icon = Icon::create()
    .name("CheckmarkCircle")
    .color("Good")
    .style("Filled")
    .size("Large");
```

### FactSet and Fact

`FactSet::create()` holds a list of `Fact` key-value pairs plus optional `spacing` and `separator`.

```rust
use laravel_rust_microsoft_teams::{Fact, FactSet};

let facts = FactSet::create()
    .spacing("Medium")
    .separator(true)
    .facts([
        Fact::create().title("Service").value("Billing API"),
        Fact::create().title("Region").value("eu-west-1"),
    ]);
```

## Actions

### ActionOpenUrl

`ActionOpenUrl::create()` sets `type: "Action.OpenUrl"` with setters `title`, `url`, `mode` (e.g. `"Primary"`, `"Secondary"`), and `style` (e.g. `"Default"`, `"Positive"`, `"Destructive"`).

```rust
use laravel_rust_microsoft_teams::ActionOpenUrl;

let action = ActionOpenUrl::create()
    .title("Open Build Log")
    .mode("Primary")
    .style("Positive")
    .url("https://example.test/builds/42");
```

See [Security](security.md) for guidance on validating untrusted button URLs before placing them in `ActionOpenUrl`.
