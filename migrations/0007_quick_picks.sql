-- No foreign keys in this schema: ids are plain indexed columns, and ownership
-- and existence are checked in queries. Nothing in the app deletes users;
-- deleting a template now keeps its events.
ALTER TABLE events    DROP CONSTRAINT IF EXISTS events_template_id_fkey;
ALTER TABLE templates DROP CONSTRAINT IF EXISTS templates_user_id_fkey;
ALTER TABLE sessions  DROP CONSTRAINT IF EXISTS sessions_user_id_fkey;

-- Quick picks are events without a template (template_id NULL). An event whose
-- template_id no longer matches a template belongs to a deleted template.
ALTER TABLE events ALTER COLUMN template_id DROP NOT NULL;

-- Events carry their owner themselves, since quick picks have no template.
-- NULL only for events of unclaimed templates (taken over at the first sign-up).
ALTER TABLE events ADD COLUMN user_id UUID;
UPDATE events e SET user_id = t.user_id FROM templates t WHERE t.id = e.template_id;

-- The event lists: one user's active or archived events, newest first.
CREATE INDEX events_user_archived_randomed_idx
    ON events (user_id, (archived_at IS NOT NULL), randomed_at DESC);
