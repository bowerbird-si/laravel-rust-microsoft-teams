# Security

Understand how `laravel-rust-microsoft-teams` protects Microsoft Teams bearer webhook URLs, bounds outbound HTTP calls, and what your application remains responsible for.

## Trust boundaries

- **Webhook URLs are bearer credentials:** Both legacy Teams webhooks and Power Automate workflow URLs (with `sig=...` query signatures) grant posting rights to anyone who holds the URL.
- **Webhook responses are untrusted:** HTTP status codes, headers (`Retry-After`), and response bodies come from network peers and are treated as untrusted bytes.
- **Card content, profile names, and button links:** Card text, `MicrosoftTeamsRoute::Named(String)` profile keys, and `ActionOpenUrl` targets originate from your application and may incorporate user-controlled fields.

## Controls enforced by the package

- **Zeroizing secret storage and redaction:** `WebhookUrl` wraps the raw URL in `zeroize::Zeroizing<String>` (including rejected inputs), compares equal-length URLs in constant time via `subtle::ConstantTimeEq`, omits `Display` and `serde::Serialize`, and formats `Debug` as `WebhookUrl([redacted])`. `MicrosoftTeamsConfig`, `MicrosoftTeams`, `MicrosoftTeamsTransport`, `HttpRequest`, `HttpResponse`, `MicrosoftTeamsDelivery`, and `RecordedSend` redact webhook URLs in `Debug`. Note that `MicrosoftTeamsConfig` holds raw `String` values in `webhook_url` and `webhooks` before parsing into `WebhookUrl`, outside `WebhookUrl`'s zeroization guarantee.
- **No typed webhook credentials in queues:** `MicrosoftTeamsRoute::Webhook` and `MicrosoftTeamsDelivery` with an attached `WebhookUrl` refuse serialization so typed bearer URLs are not persisted to queue backends or notification fake summaries. Core `MicrosoftTeamsAdaptiveCard::serialize` omits any attached `WebhookUrl` and serializes only the card envelope. `MicrosoftTeamsRoute::Named(String)` profile names, configuration `Debug` profile keys, and card payloads serialize verbatim, so callers must never place bearer URLs in profile names or card fields.
- **URL validation and opt-in hostname allowlisting:** `WebhookUrl::parse` enforces `https://` (or `http://` strictly on numeric loopback IPs `127.0.0.0/8` or `::1`, rejecting `http://localhost`), rejects userinfo, fragments, whitespace, control characters, backslashes, and raw or percent-encoded dot path segments, and caps length at 4096 bytes. When `TEAMS_ALLOWED_HOSTS` (or `Client::with_allowed_hosts`) is non-empty, `Client` checks the parsed hostname against exact hosts or `*.suffix` patterns before calling the transport; an empty adapter allowlist disables this check.
- **No redirects and no proxy interception on loopback:** `MicrosoftTeamsTransport` disables HTTP redirect following (`Policy::none()`) and client retries (`retry::never()`), and routes numeric loopback `http://` traffic through a dedicated `no_proxy()` client. `Client` turns 3xx responses into `Error::Communication` (direct callers of `Transport::send` receive the 3xx `HttpResponse` with an empty body and peer headers).
- **Bounded responses and fail-closed diagnostics:** Responses are capped at `MAX_RESPONSE_BYTES` (1 MiB) during streaming and checked again in `Client`. Peer error text and transport errors pass through explicit allowlists (`sanitize_peer_message`, `sanitize_transport_message`) and fall back to `WITHHELD_DESCRIPTION` whenever unrecognized text, control characters, URLs, `sig=`, `%`, or webhook overlap is present. `MicrosoftTeamsTransport` preserves non-UTF-8 `Retry-After` header occurrences so `Client` suppresses ambiguous or multi-header retry hints, and `parse_retry_after` accepts only non-negative delta seconds up to 24 hours.

## Application responsibilities

- **Combine host allowlists with egress controls for dynamic destinations:** `TEAMS_ALLOWED_HOSTS` checks only the parsed hostname; it allows any valid port on a matching host, does not inspect resolved DNS IP addresses, and does not prove that a workflow belongs to a specific tenant. If your application accepts webhook URLs from users or tenants, pair `TEAMS_ALLOWED_HOSTS` (such as `DEFAULT_TEAMS_ALLOWED_HOSTS`) with network-level egress filtering or a DNS-aware egress proxy that blocks private, link-local, and metadata IP ranges, and verify tenant ownership at the application layer.
- **Validate `ActionOpenUrl` targets:** `ActionOpenUrl::url` preserves arbitrary strings to match PHP parity. If a button URL comes from untrusted input, validate that it uses an allowed scheme (such as `https://`) and expected domain before adding it to a card.
- **Keep webhook URLs out of logs, profile names, and card bodies:** Store webhook URLs in secret managers and pass them through `TEAMS_WEBHOOK_URL` or named webhook configuration rather than placing them in profile names, card fields, or application logs.

For vulnerability reports and supported versions, see [SECURITY.md](../SECURITY.md). The internal threat model lives in [design/threat-model.md](../design/threat-model.md).
