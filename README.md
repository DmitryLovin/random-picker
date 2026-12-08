# whosnext

Small axum + Postgres service for random draws: pick who's next from a list of people.

The frontend, the GIF font and the web fonts are compiled into the binary. Fonts: DejaVu Sans
(`assets/fonts`), Bricolage Grotesque and JetBrains Mono (`assets/fonts/web`, SIL Open Font License).

- **Template**: `id`, `name`, `participants` (a set of strings, stored sorted, no duplicates), `created_at`. Editable.
- **Event**: one run of a template: `id`, `template_id`, `template_name`, `name`, `label`,
  `randomed_at`, `participants`, `winner`, `archived_at`.
  `label` is optional free text (up to 200 characters) written when the event is run.
  Name and participants are copied from the template at run time, so editing the template later
  doesn't change past events. The winner is one participant picked at random.
- **Quick pick**: a one-shot event without a template (`template_id: null`, name "Quick pick"),
  made from a list of at least two participants.

Events aren't deleted: they're **archived** (a soft delete). Archiving is one-way: an archived
event leaves the history for good but still opens by its link. **Deleting a template keeps its
events**: they keep the old `template_id`, get `template_name: null`, and show as "Deleted
template" in All events.

The schema has **no foreign keys**: ids are plain indexed columns, and ownership and existence
are checked in the queries (`LEFT JOIN templates` tells a deleted template from a live one).

## Accounts

- Sign up with an **email and a 6-digit PIN**; sign in with the same. Emails are not verified
  (the app sends no mail) and are matched without regard to case.
- PINs are stored as Argon2id hashes. Trivial PINs (`000000`, `123456`, `987654`, ...) are refused.
- **Guessing is limited**: every 5th wrong PIN locks the account, for 15 minutes the first time and
  twice as long each time after (up to 24 hours). The lock is set in the same database statement
  that counts the attempt, so parallel guesses can't get past it. A correct PIN resets the count.
  Unknown emails get the same "wrong email or PIN" answer.
- Each user sees only their own templates and events.
- **An event page is public**: anyone with its link can watch the spin (`GET /api/events/{id}`).
  Only the event's owner gets "Archive", "Pick new" and the back link there.
- Session: `sid` cookie (HttpOnly, SameSite=Lax, `Secure` with `COOKIE_SECURE=true`), valid 7 days.
  Using the app extends it to 7 days from now, but at most once an hour. Only a SHA-256 hash of
  the token is stored; expired sessions are deleted hourly.
- Templates and events that belong to nobody (made before accounts existed, or by the removed
  passkey accounts) are given to the first user who signs up.

## Run

```sh
createdb whosnext
export DATABASE_URL=postgres://postgres:postgres@localhost:5432/whosnext
cargo run            # migrations run on startup; listens on BIND_ADDR (default 0.0.0.0:3000)
```

| Env var | Default | |
|---|---|---|
| `DATABASE_URL` | (required) | Postgres connection string |
| `BIND_ADDR` | `0.0.0.0:3000` | |
| `COOKIE_SECURE` | `false` | set `true` when served over https |

## Link previews

Share an event as `/e/{id}`. The server returns the app page with Open Graph / Twitter tags
(title, "Winner: …", and `card.png` as the image), so chat apps show a preview; the frontend
then shows the event as usual. `og:url` and `og:image` are built from the `Host` and
`X-Forwarded-Proto` headers.

## API

All endpoints are under `/api`. Everything except `/health`, `/auth/*` and `GET /events/{id}`
needs a session cookie and only sees the signed-in user's data (other users' ids give 404).

| Method | Path | |
|---|---|---|
| POST | `/api/auth/register` `{"email", "pin"}` | create an account and sign in (sets the cookie); 409 if the email is taken |
| POST | `/api/auth/login` `{"email", "pin"}` | sign in (sets the cookie); 400 wrong email or PIN, 429 while locked |
| POST | `/api/auth/logout` | ends the session |
| GET | `/api/auth/me` | current user, or 401 |

| Method | Path | Body | |
|---|---|---|---|
| GET | `/api/health` | | DB check |
| GET | `/api/templates` | | list templates |
| POST | `/api/templates` | `{"name", "participants"?}` | create → 201 |
| GET | `/api/templates/{id}` | | get one |
| PATCH | `/api/templates/{id}` | `name` and/or `participants` | update only given fields |
| DELETE | `/api/templates/{id}` | | delete the template; its events stay → 204 |
| POST | `/api/templates/{id}/participants` | `{"name"}` | add one participant |
| DELETE | `/api/templates/{id}/participants/{name}` | | remove one (URL-encode `@` as `%40`) |
| **POST** | **`/api/templates/{id}/events`** | `{"label"?}` or no body | **run the template**: new event with a random winner → 201 |
| GET | `/api/templates/{id}/events?archived=&page=` | | this template's history, a page of events (below) |
| POST | `/api/events` | `{"label"?, "participants"}` | **quick pick**: a one-shot event, no template; at least 2 participants → 201 |
| GET | `/api/events?template_id=&participant=&winner=&archived=&page=` | | all events (templates, quick picks, deleted templates), a page of events; filters optional |
| GET | `/api/events/{id}` | | get one event, **public**; `mine: true` for the owner |
| GET | `/api/events/{id}/spin.gif` | | **public** animated GIF of the event: spin, then the winner (480×330, loops) |
| GET | `/api/events/{id}/card.png` | | **public** 1200×630 result card, used as the link-preview image |
| POST | `/api/events/{id}/archive` | | archive (one-way soft delete) → the event, with `archived_at` set |

The two event lists are newest first, 10 per page (`page` starts at 1; past the end gives the
last page), active events unless `archived=true`. They return
`{"events": [...], "total", "active", "archived", "page", "page_size"}`: `total` counts the shown
tab, `active` and `archived` count both tabs.

Example (with a session cookie copied from the browser):

```sh
C='Cookie: sid=...'
T=$(curl -H "$C" -s -X POST localhost:3000/api/templates -H 'content-type: application/json' \
  -d '{"name":"Lucky spin","participants":["@Alice Smith","@Bob Jones","@Carol White"]}' | jq -r .id)
curl -H "$C" -s -X POST localhost:3000/api/templates/$T/events -H 'content-type: application/json' \
  -d '{"label":"Who brings cake"}'                     # → {..., "winner": "@Carol White"}
curl -H "$C" -s localhost:3000/api/templates/$T/events           # history
curl -H "$C" -s -X POST localhost:3000/api/events -H 'content-type: application/json' \
  -d '{"participants":["@Nina Cole","@Omar Haddad"]}'         # quick pick
```
