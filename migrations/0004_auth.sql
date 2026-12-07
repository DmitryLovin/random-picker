CREATE TABLE users (
    id         UUID PRIMARY KEY,               -- also the WebAuthn user handle
    username   TEXT NOT NULL CHECK (char_length(btrim(username)) BETWEEN 1 AND 40),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX users_username_lower_idx ON users (lower(username));

CREATE TABLE passkeys (
    cred_id      BYTEA PRIMARY KEY,            -- WebAuthn credential id
    user_id      UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    passkey      JSONB NOT NULL,               -- webauthn-rs Passkey (public key, counter, ...)
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at TIMESTAMPTZ
);
CREATE INDEX passkeys_user_id_idx ON passkeys (user_id);

-- Only a SHA-256 hash of the cookie token is stored.
CREATE TABLE sessions (
    token_hash   BYTEA PRIMARY KEY,
    user_id      UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    refreshed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at   TIMESTAMPTZ NOT NULL
);
CREATE INDEX sessions_user_id_idx ON sessions (user_id);
CREATE INDEX sessions_expires_at_idx ON sessions (expires_at);

-- Templates belong to a user. Nullable only for templates made before accounts
-- existed: the first user to sign up takes those over.
ALTER TABLE templates ADD COLUMN user_id UUID REFERENCES users (id) ON DELETE CASCADE;
DROP INDEX templates_name_idx;
CREATE INDEX templates_user_name_idx ON templates (user_id, name);
