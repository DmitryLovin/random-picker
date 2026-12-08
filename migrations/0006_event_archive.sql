-- Events are archived instead of deleted. Archived events drop out of the
-- history lists for good (there is no restore) but keep working by link.
ALTER TABLE events ADD COLUMN archived_at TIMESTAMPTZ;
