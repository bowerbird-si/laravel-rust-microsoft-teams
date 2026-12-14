# Security

Understand how `laravel-rust-microsoft-teams` protects Microsoft Teams bearer webhook URLs, bounds outbound HTTP calls, and what your application remains responsible for.

## Trust boundaries

- **Webhook URLs are bearer credentials:** Both legacy Teams webhooks and Power Automate workflow URLs (with `sig=...` query signatures) grant posting rights to anyone who holds the URL.
- **Webhook responses are untrusted:** HTTP status codes, headers (`Retry-After`), and response bodies come from network peers and are treated as untrusted bytes.
- **Card content and button links:** Card text and `ActionOpenUrl` targets originate from your application and may incorporate user-controlled fields.

## Controls enforced by the package

- **Zeroizing secret storage and redaction:** `WebhookUrl` wraps the raw URL in `zeroize::Zeroizing<String>` (including rejected inputs), compares equal-length URLs in constant time via `subtle::ConstantTimeEq`, omits `Display` and `serde::Serialize`, and formats `Debug` as `WebhookUrl([redacted])`. `MicrosoftTeamsConfig`, `MicrosoftTeams`, `MicrosoftTeamsTransport`, `HttpRequest`, `HttpResponse`, `MicrosoftTeamsDelivery`, and `RecordedSend` redact webhook URLs in `Debug`.
- **No webhook credentials in queues:** `MicrosoftTeamsRoute::Webhook` and `MicrosoftTeamsDelivery` with an attached `WebhookUrl` refuse serialization so bearer URLs are not persisted to queue backends or notification fake logs.
- **URL validation and opt-in host allowlisting:** `WebhookUrl::parse` enforces `https://` (or `http://` strictly on numeric loopback IPs `127.0.0.0/8` or `::1`, rejecting `http://localhost`), rejects userinfo, fragments, whitespace, control characters, backslashes, and raw or percent-encoded dot path segments, and caps length at 4096 bytes. Configure `TEAMS_ALLOWED_HOSTS` (or `DEFAULT_TEAMS_ALLOWED_HOSTS`) to restrict outbound destinations to approved hosts.
- **No redirects and no proxy interception on loopback:** `MicrosoftTeamsTransport` disables HTTP redirects (`Policy::none()`) and retries (`retry::never()`), rejects 3xx responses with `Error::Communication`, and routes numeric loopback `http://` traffic through a dedicated `no_proxy()` client.
- **Bounded responses and fail-closed diagnostics:** Responses are capped at `MAX_RESPONSE_BYTES` (1 MiB) during streaming. Peer error text and transport errors pass through explicit allowlists (`sanitize_peer_message`, `sanitize_transport_message`) and fall back to `WITHHELD_DESCRIPTION` whenever unrecognized text, control characters, URLs, `sig=`, `%`, or webhook overlap is present. `parse_retry_after` accepts only non-negative delta seconds up to 24 hours.

## Application responsibilities

- **Enable `TEAMS_ALLOWED_HOSTS` for dynamic destinations:** If webhook URLs can be supplied by users or tenants rather than static operator configuration, enable `TEAMS_ALLOWED_HOSTS` (for example with `DEFAULT_TEAMS_ALLOWED_HOSTS`) to prevent server-side request forgery (SSRF) against internal services.
- **Validate `ActionOpenUrl` targets:** `ActionOpenUrl::url` preserves arbitrary strings to match PHP parity. If a button URL comes from untrusted input, validate that it uses an allowed scheme (such as `https://`) and expected domain before adding it to a card.
- **Keep webhook URLs out of logs and environment dumps:** Store webhook URLs in secret managers and pass them through `TEAMS_WEBHOOK_URL` or named webhook configuration rather than logging them in application code.

For vulnerability reports and supported versions, see [SECURITY.md](../SECURITY.md). The internal threat model lives in [design/threat-model.md](../design/threat-model.md).
