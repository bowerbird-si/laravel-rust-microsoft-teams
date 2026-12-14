# Microsoft Teams webhook threat model

## Assets and trust boundaries

- A webhook URL is a bearer credential. Classic connectors can carry credentials in path
  segments. Power Automate Workflows can carry a signature in the query string alongside
  parameters such as `api-version` and `sp`. Anyone who obtains a working URL may be able
  to post to the corresponding workflow or channel.
- Application configuration supplies the webhook URL. Keep it in a secret store and restrict
  who can configure destinations. Card content crosses from the application through the transport
  to Teams, where it is visible to the destination's recipients.
- The transport receives the full destination, headers, and request body. Response status,
  headers, and body come from the peer and must be treated as untrusted.

## Controls

- The core stores webhook URLs in zeroizing strings, including input that fails validation.
  Secret exposure is explicit. Debug output for URLs, cards, requests, responses, and send
  results omits credentials and body content. Card serialization includes only the Adaptive
  Card message envelope. Caller copies and buffers inside the HTTP implementation are outside
  the core's zeroization guarantee.
- URLs require HTTPS, with plain HTTP allowed only for numeric loopback test endpoints. The
  parser rejects userinfo, fragments, whitespace, controls, backslashes, and raw or encoded
  dot segments before a transport can normalize the path.
- Custom HTTPS destinations are allowed by default. Configure a host allowlist when destinations
  come from mutable configuration. Exact patterns match a single host. A wildcard requires a
  subdomain at a label boundary. The bundled Microsoft patterns are opt-in. The core compares
  names before sending. It does not resolve or pin addresses. Use network egress controls when
  destination IPs, DNS changes, proxies, or private networks are part of the threat model.
- Transports must disable redirects, verify TLS certificates for HTTPS, enforce connection and
  request deadlines, and apply the 1 MiB cap while streaming the response. The core rejects 3xx
  responses and checks the cap again on every returned response. Following a redirect or
  allocating an oversized response inside a transport can cross the boundary before the core
  sees the result.
- Error descriptions preserve a small set of fixed diagnostics. Unrecognized or suspicious
  response and transport text is withheld. `Retry-After` accepts bounded delta seconds as
  advisory metadata. The core sends once per call. Applications decide whether a retry is
  appropriate because a timeout can occur after Teams accepted a post.
- Successful responses return raw bytes to the caller. Avoid logging them or assuming they
  contain safe text.

## Card content and links

`ActionOpenUrl` preserves the supplied URL for PHP parity. Teams recipients can follow that
link. When link targets come from users, validate the scheme and destination against application
policy and avoid putting credentials into links. The webhook client sends the card as data and
does not fetch action URLs.

## Verification

The PHP fixtures cover the wire payload and HTTP outcomes. Security tests exercise URL validation,
host matching, diagnostic redaction, redirects, response bounds, and retry hints. The
`webhook_url_and_hosts` and `reply_and_redact` fuzz targets exercise URL and host parsing,
diagnostic classification, and retry parsing without network calls.

## Laravel adapter

- The adapter owns dedicated HTTP clients with TLS verification, redirects and automatic
  retries disabled, and connection and total request timeouts. Numeric loopback HTTP uses a
  separate client with proxies disabled. The transport stops reading when the response crosses
  1 MiB and discards redirect bodies. Transport errors map to fixed local diagnostics before
  reaching the core.
- The provider checks configured default and named URLs, allowlist syntax, and nonzero timeouts
  during boot. A default URL is optional in every environment. The primary environment key is
  `TEAMS_WEBHOOK_URL`, with `MICROSOFT_TEAMS_WEBHOOK_URL` as fallback. Both are read as strings
  so typed environment parsing cannot echo the URL. Configuration debug output exposes only
  the presence of a default URL, named profile keys, the host-pattern count, and timeouts.
  Keep profile names free of credentials. The service and its client enforce a nonempty
  `TEAMS_ALLOWED_HOSTS` at send time, including on card overrides.
- The channel uses the card destination first, then the notifiable route. A route may supply a
  validated URL or refer to a named or default configuration entry. A message without a card
  returns before resolving the service. Immediate delivery can carry an explicit URL in memory.
  Route and message serialization refuse to encode explicit bearer URLs. Use a named or
  default route and omit the card URL when queueing. The framework notification fake cannot
  distinguish explicit routes by serialized URL. Use the adapter fake for destination assertions.
- The adapter fake for an application requires `APP_ENV=testing`. The explicit service-level
  fake is available for tests that construct their own service. The guard restores delivery
  when dropped, and the live client accessor always uses the transport. Fake records contain
  the card payload and a private, zeroizing destination that is comparable through
  `WebhookUrl` equality. Debug output omits URLs, payloads, and scripted errors. Treat
  caller-provided payload content and scripted errors as test data.
