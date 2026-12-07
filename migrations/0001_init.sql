CREATE TABLE templates (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name         TEXT NOT NULL CHECK (btrim(name) <> ''),
    participants TEXT[] NOT NULL DEFAULT '{}',
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- One row per run of a template. Name and participants are copied from the
-- template at run time, so editing the template later doesn't rewrite history.
CREATE TABLE events (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    template_id  UUID NOT NULL REFERENCES templates (id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    randomed_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    participants TEXT[] NOT NULL,
    winner       TEXT NOT NULL
);

CREATE INDEX events_template_randomed_at_idx ON events (template_id, randomed_at DESC);
CREATE INDEX events_randomed_at_idx ON events (randomed_at DESC);
