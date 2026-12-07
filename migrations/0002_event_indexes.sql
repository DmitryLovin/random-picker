-- GET /api/events?participant=...  ($1 = ANY(participants))
CREATE INDEX events_participants_gin_idx ON events USING GIN (participants);
-- GET /api/events?winner=...
CREATE INDEX events_winner_idx ON events (winner);
-- GET /api/templates is ordered by name
CREATE INDEX templates_name_idx ON templates (name);
