-- SYNTHETIC / NO REAL DATA. Apply only to the isolated DEV11 database.
CREATE SCHEMA dev11_mfa;
CREATE TABLE dev11_mfa.state (
 id text PRIMARY KEY CHECK (id = 'isolated-functional'),
 version bigint NOT NULL CHECK (version > 0),
 payload jsonb NOT NULL
);
CREATE TABLE dev11_mfa.audit (
 receipt_id text PRIMARY KEY,
 state_version bigint NOT NULL UNIQUE,
 operation text NOT NULL,
 actor_session text NOT NULL,
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
