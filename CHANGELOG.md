# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.4.0] - 2026-12-08

### Added
- Archived events: events are archived instead of deleted. Archiving is one-way. Archived
  events leave the lists but still open by their link, where they show an "Archived" badge.
- Active / Archived tabs with counts on a template's events page and on All events.
- Quick pick: a one-shot spin from a list of names, no template (header button, All events).
  Its event page says "One-shot", and "Pick new" reopens Quick pick with the same people.
- All events page (`#/all`): every event with its template, a "One-shot" tag or
  "Deleted template".
- Pagination on both event lists (10 per page), kept in the URL (`?page=N`).
- Participant chips in the template and Quick pick dialogs: Enter, a comma or a paste adds,
  Backspace or × removes.
- Header: Templates, All events and Quick pick, with the current page in bold. The logo dot
  pulses on hover.
- API: `POST /api/events` (quick pick), `POST /api/events/{id}/archive`; events carry
  `archived_at` and `template_name`; `?archived=` and `?page=` on the event lists.

### Changed
- Deleting a template keeps its events; they show as "Deleted template" in All events.
- **Breaking:** both event lists return a page object
  (`{"events", "total", "active", "archived", "page", "page_size"}`) instead of an array.
- `template_id` of an event can be `null` (quick picks).
- The event page's back link goes to All events or to the template's events, depending on where
  you came from. The sign-up page's title is "whosnext — Create account".
- The schema has no foreign keys any more; events carry their owner (`user_id`).

### Removed
- `DELETE /api/events/{id}`: events can't be deleted any more, only archived.

## [1.3.0] - 2026-12-07

### Added
- Link previews: event pages have shareable URLs (`/e/{id}`) whose HTML carries Open Graph
  and Twitter tags, so Telegram, Slack, Discord and others show the title, the winner and a
  result card.
- `GET /api/events/{id}/card.png`: the result as a 1200×630 image (the preview picture).
- "Copy link" on the event page copies the shareable URL.

### Changed
- Event links in the app now use `/e/{id}`; old `#/events/{id}` links still open and switch
  the address bar to the new form.

### Fixed
- `app.js` is requested as `/app.js?v=<version>`, so a new release is never paired with an old
  script from a cache (Cloudflare kept the 1.0.0 script after later releases). The page itself
  is sent with `Cache-Control: no-cache`.

## [1.2.1] - 2026-12-07

### Added
- Favicon: the orange whosnext dot on a dark rounded square (`/favicon.svg`).

## [1.2.0] - 2026-12-07

### Changed
- All signed-in pages follow the new whosnext app design: flat paper background with a dot
  grid at the top, bigger page titles, borderless chips, a footer row of actions on template
  cards ("Events" instead of "History").
- Event history is a grid with a Participants column and winner chips with an orange dot.
- Event page: larger reel (84px rows) on warm grey with dimmed neighbours, orange pointers and
  an inset payline; the winner fades in at 48px; the template name sits above the title.
- Dialogs are plain white cards that pop in; "Pick a winner" shows the template name.
- Toasts are dark pills with an orange dot; dates use the "7 Dec 2026, 22:25:04" format.
- The spin GIF reel uses the same warm grey.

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

[Unreleased]: https://github.com/DmitryLovin/random-picker/compare/v1.4.0...HEAD
[1.4.0]: https://github.com/DmitryLovin/random-picker/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/DmitryLovin/random-picker/compare/v1.2.1...v1.3.0
[1.2.1]: https://github.com/DmitryLovin/random-picker/compare/v1.2.0...v1.2.1
[1.2.0]: https://github.com/DmitryLovin/random-picker/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/DmitryLovin/random-picker/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/DmitryLovin/random-picker/releases/tag/v1.0.0
