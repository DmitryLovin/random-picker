# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.1.0] - 2026-12-07

### Changed
- The app is now called **whosnext** (was "Random Events"); the binary and crate are `whosnext`.
- New look across every page: warm light theme, orange accent, Bricolage Grotesque and
  JetBrains Mono, cards with a gradient border. The slot-machine "777" styling is gone.
- Sign-up and sign-in: larger PIN boxes with animated dots, a live `n/6` counter, and a
  "✓ match / ✕ no match" check on the repeated PIN.
- The spin GIF uses the new colours and no longer adds "7 7 7" around the title.

### Added
- Web fonts are served by the app itself (`/fonts/…`), so pages make no request to Google Fonts.

## [1.0.0] - 2026-12-07

### Added
- Templates: named lists of participants (sorted, no duplicates) that can be edited.
- Events: running a template picks a random winner, with an optional label. Name and
  participants are copied at run time, so later template edits don't change past events.
- Event history per template, and a filterable list of all events.
- Public event pages with a spin animation, plus an animated GIF of the spin (`/api/events/{id}/spin.gif`).
- Accounts with email and a 6-digit PIN (Argon2id hashes, trivial PINs refused).
- Lockout after repeated wrong PINs, growing from 15 minutes up to 24 hours.
- Cookie sessions valid for 7 days, stored as SHA-256 hashes, expired ones cleaned up hourly.
- Database migrations run on startup.

[Unreleased]: https://github.com/DmitryLovin/random-picker/compare/v1.1.0...HEAD
[1.1.0]: https://github.com/DmitryLovin/random-picker/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/DmitryLovin/random-picker/releases/tag/v1.0.0
