-- Passkeys are replaced by email + 6-digit PIN.
-- Passkey-only accounts can't sign in any more. Their templates go back to
-- "unclaimed" (the first new account takes them over) and the accounts are removed.
UPDATE templates SET user_id = NULL WHERE user_id IN (SELECT id FROM users);
DELETE FROM users;                     -- sessions and passkeys go with them
DROP TABLE passkeys;
DROP INDEX users_username_lower_idx;

ALTER TABLE users
    DROP COLUMN username,
    ADD COLUMN email         TEXT NOT NULL CHECK (char_length(email) BETWEEN 3 AND 254 AND email LIKE '%_@_%'),
    ADD COLUMN pin_hash      TEXT NOT NULL,      -- Argon2id PHC string
    ADD COLUMN failed_logins INT  NOT NULL DEFAULT 0,
    ADD COLUMN locked_until  TIMESTAMPTZ;
ALTER TABLE users ALTER COLUMN id SET DEFAULT gen_random_uuid();
CREATE UNIQUE INDEX users_email_lower_idx ON users (lower(email));
