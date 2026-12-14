# Troubleshooting

Diagnose common errors from `MicrosoftTeamsConfig`, `WebhookUrl`, `MicrosoftTeamsChannel`, and `Client`, and match each variant to recover or fix configuration.

## Common symptoms

### `Error::WebhookUrlMissing`

- **Cause:** Neither the Adaptive Card (`.to(...)`) nor the notifiable route provided a webhook URL, or the supplied string was empty or whitespace-only.
- **Fix:** Attach a destination with `card.to(url)?`, return `MicrosoftTeamsRoute::Named(...)` or `MicrosoftTeamsRoute::Default` (with `TEAMS_WEBHOOK_URL` set) from `Receives::route()`, or use `MicrosoftTeamsTarget::webhook(url)?`.

### `Error::InvalidWebhookUrl`

- **Cause:** The URL failed validation (for example non-HTTPS scheme on a non-loopback host, `http://localhost` instead of `http://127.0.0.1`, embedded `user:pass@` credentials, `#fragment`, dot path segment, whitespace, control character, or length over 4096 bytes).
- **Fix:** Use the full `https://` webhook URL copied from Teams or Power Automate Workflows. For local mock servers in tests, bind and address `127.0.0.1` or `[::1]` explicitly.

### `Error::DisallowedHost`

- **Cause:** `TEAMS_ALLOWED_HOSTS` (or `Client::with_allowed_hosts`) is active and the webhook URL's host did not match any configured exact host or `*.suffix` pattern.
- **Fix:** Add the legitimate Teams or Power Automate domain to `TEAMS_ALLOWED_HOSTS` (or include `DEFAULT_TEAMS_ALLOWED_HOSTS`), or verify the webhook URL was not tampered with.

### `Error::Http { status, description, retry_after }`

- **Cause:** Microsoft Teams or Power Automate returned a 4xx or 5xx status code. Unrecognized peer error bodies are replaced with `WITHHELD_DESCRIPTION` (`"details withheld"`) to prevent secret reflection.
- **Fix:** Inspect `status` (`400` indicates an invalid Adaptive Card payload; `401`/`404` indicate an expired or revoked webhook; `429` indicates rate limiting—respect `retry_after` if `Some(duration)`).

### `Error::Communication` on 3xx or network errors

- **Cause:** The endpoint responded with a 3xx redirect (rejected to avoid forwarding webhook credentials to another host), timed out, or failed TCP/TLS connection.
- **Fix:** Point directly at the final `https://` webhook URL without redirectors, and adjust `TEAMS_TIMEOUT` / `TEAMS_CONNECT_TIMEOUT` if needed.

### `Error::ResponseTooLarge`

- **Cause:** The webhook endpoint returned more than `MAX_RESPONSE_BYTES` (1 MiB).
- **Fix:** Verify the webhook URL points to Microsoft Teams rather than an HTML error page or proxy returning a large body.

### Queue serialization fails with "Use a named or default Microsoft Teams route for queued delivery."

- **Cause:** A queued notification carried an inline `WebhookUrl` via `card.to(...)` or `MicrosoftTeamsRoute::Webhook(...)`.
- **Fix:** Store webhook URLs in `MicrosoftTeamsConfig::webhooks` or `TEAMS_WEBHOOK_URL` and route queued notifications via `MicrosoftTeamsRoute::Named(...)` or `MicrosoftTeamsRoute::Default`.

### Boot fails with `ConfigError`

- **Cause:** One of `TEAMS_WEBHOOK_URL`, `MICROSOFT_TEAMS_WEBHOOK_URL`, a named entry in `MicrosoftTeamsConfig::webhooks`, `TEAMS_ALLOWED_HOSTS`, `TEAMS_TIMEOUT`, or `TEAMS_CONNECT_TIMEOUT` is invalid.
- **Fix:** Check the named setting from the `ConfigError` variant (`DefaultWebhook`, `NamedWebhook`, `UnknownWebhook`, `AllowedHosts`, `Timeout`, `Transport`). Error messages intentionally omit URL values.

### `testing::fake(&app)` returns an error

- **Cause:** `APP_ENV` is not `"testing"`.
- **Fix:** Set `APP_ENV=testing` in your test environment, or call `testing::fake_for(&service)` when testing a standalone `MicrosoftTeams` instance.

## FAQ

**Does `title()` keep earlier blocks if called after `content()`?**
No. Matching PHP's `MicrosoftTeamsAdaptiveCard::title()`, calling `title()` writes to `body[0]`, overwriting the first block if `content()` was already called. Call `title()` before `content()`.

**Why does a Power Automate Workflow return HTTP 202 with an empty body?**
Power Automate Workflows acknowledge incoming cards asynchronously with `202 Accepted` and an empty body. `Client` treats all 2xx responses as success.
