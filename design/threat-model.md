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
