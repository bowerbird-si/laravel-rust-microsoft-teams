# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.4.0] - 2026-12-27

Requires `laravel-rust` 0.7 (was 0.5).

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5).

### Migration from 0.3
Update your dependencies in `Cargo.toml`.
Before:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-microsoft-teams = "0.3"
```

After:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-microsoft-teams = "0.4"
```

If you use only `laravel-rust-microsoft-teams-core`, update it to `"0.4"`. The core crate remains independent of Laravel.

## [0.3.0] - 2026-12-23

Requires `laravel-rust` 0.5 (was 0.4).

### Changed

- **Breaking:** requires `laravel-rust` 0.5 (was 0.4).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The install commands and requirement lines in the README and the guides name the current versions.

### Migration from 0.2

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-microsoft-teams = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-microsoft-teams = "0.3"
```

If you use only `laravel-rust-microsoft-teams-core`, update it to `"0.3"`. The core crate remains independent of Laravel.

## [0.2.0] - 2026-12-17

Requires `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `laravel-rust` 0.4 (was 0.3).

### Migration from 0.1

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-microsoft-teams = "0.1"
```

After:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-microsoft-teams = "0.2"
```

If you use only `laravel-rust-microsoft-teams-core`, update it to `"0.2"`. The core crate remains independent of Laravel.

## [0.1.0] - 2026-12-14

Requires `laravel-rust` 0.3.

### Added

- Framework-free `laravel-rust-microsoft-teams-core` crate porting `laravel-notification-channels/microsoft-teams` 2.2.2: `MicrosoftTeamsAdaptiveCard`, `TextBlock`, `Icon`, `FactSet`, `Fact`, `ActionOpenUrl`, zeroizing `WebhookUrl`, opt-in `HostPattern` hostname allowlisting (`DEFAULT_TEAMS_ALLOWED_HOSTS`), fail-closed diagnostic filtering, and pluggable async `Transport` + `Client`.
- Laravel for Rust 0.3 `laravel-rust-microsoft-teams` adapter crate: `MicrosoftTeamsServiceProvider`, `MicrosoftTeamsConfig` (`TEAMS_WEBHOOK_URL` / `MICROSOFT_TEAMS_WEBHOOK_URL`, named webhooks, `TEAMS_ALLOWED_HOSTS`, timeouts), dedicated no-redirect `MicrosoftTeamsTransport`, `MicrosoftTeams` container singleton, `MicrosoftTeamsChannel`, `MicrosoftTeamsRoute`, `MicrosoftTeamsDelivery`, `MicrosoftTeamsTarget`, `testing::fake()`, and `examples/quickstart.rs`.
- PHP 8.5 conformance oracle with 37 deterministic fixtures (`conformance/fixtures/`) covering 21 abilities (with 3 documented divergences) at `full` parity level.
- Security threat model (`design/threat-model.md`), two seeded fuzz targets (`fuzz/`), and user documentation (`docs/`).
