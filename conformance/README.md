# Conformance

PHP is the oracle. The pinned PHP project in `php/` runs every case through
`laravel-notification-channels/microsoft-teams` 2.2.2 and writes deterministic JSON fixtures to `fixtures/`.
The Rust tests compare the package's output against these fixtures and name the case `id` on any mismatch.

```text
conformance/
├── php/           Composer project pinning laravel-notification-channels/microsoft-teams 2.2.2
│   └── generate.php  generates all fixtures with a Guzzle MockHandler and synthetic webhook URLs
├── fixtures/      PHP's generated output, committed with manifest.json provenance
└── generate.sh    regeneration command named in parity.toml
```

## Nothing reaches Microsoft Teams

- Every case uses synthetic RFC 2606 `example.test` URLs (`https://webhook.example.test/...` and `https://example.test/...`).
- Every HTTP request is intercepted by Guzzle's `MockHandler`; no network socket is opened.

## Counting rule

A case is one object with an `"id"` inside `cases[]` in any fixture file except `manifest.json`.
`parity.toml` records the total under `[fixtures] count` and `manifest.json` repeats it as `cases`.
The Go port (`laravel-go-microsoft-teams`) syncs these fixtures via `scripts/kit parity sync`.

## Regenerate

```sh
scripts/kit parity regenerate
scripts/kit parity check
```

Never edit fixture files by hand.
