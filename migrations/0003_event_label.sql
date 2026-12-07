-- Optional free-text label written when an event is run.
ALTER TABLE events ADD COLUMN label TEXT CHECK (char_length(label) <= 200);
