-- Install as schema owner before enabling Telegram ingress. Existing bindings are retained.
CREATE TABLE IF NOT EXISTS dev10_identity.telegram_application (id varchar(128) PRIMARY KEY,
    bot_id text NOT NULL,
    public_origin text NOT NULL,
    configured_owner_id text NOT NULL,
    version bigint NOT NULL CHECK(version>0),
    enabled boolean NOT NULL,
    claimed_owner_subject_id varchar(128),
    claimed_session_id varchar(128),
    owner_receipt_id varchar(128),
    CHECK ((claimed_owner_subject_id IS NULL AND claimed_session_id IS NULL AND owner_receipt_id IS NULL) OR (claimed_owner_subject_id IS NOT NULL AND claimed_session_id IS NOT NULL AND owner_receipt_id IS NOT NULL)));
