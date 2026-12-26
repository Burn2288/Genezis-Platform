-- F-28.05, disposable DEV19 TLS PostgreSQL only. Pass as the last --schema
-- to docs/development/DEV-19/run_functional.py after DEV10 and DEV11.
-- dev19_functional criteria 04/06 read the three persisted links and replay
-- E2. This deferred assertion also sees the exact OLD/NEW store::write pair
-- after the mandatory audit INSERT, before PostgreSQL accepts the commit.
BEGIN;
DO $$
BEGIN
    IF EXISTS (SELECT FROM dev11_mfa.state) OR EXISTS (SELECT FROM dev11_mfa.audit) THEN
        RAISE EXCEPTION 'FT2805_REQUIRES_EMPTY_ISOLATED_FIXTURE';
    END IF;
END $$;

CREATE TABLE dev11_mfa.ft2805_observed (units integer NOT NULL CHECK (units > 0));

CREATE FUNCTION dev11_mfa.ft2805_check_e2() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    prior jsonb := OLD.payload->'causal';
    ledger jsonb := NEW.payload->'causal';
    previous_box jsonb := OLD.payload->'effect_outbox';
    box jsonb := NEW.payload->'effect_outbox';
    receipt jsonb;
    plan jsonb;
    item jsonb;
    link jsonb;
    effect jsonb;
    operation jsonb;
    local_action jsonb;
    item_key text;
    plan_key text;
    reservation_key text;
    root_key text;
    units integer;
BEGIN
    IF jsonb_typeof(ledger->'commits') IS DISTINCT FROM 'object'
        OR jsonb_typeof(prior->'commits') IS DISTINCT FROM 'object' THEN
        RAISE EXCEPTION 'FT2805_MISSING_CAUSAL_LEDGER';
    END IF;
    FOR receipt IN
        SELECT value FROM jsonb_each(ledger->'commits')
        WHERE NOT ((prior->'commits') ? key)
    LOOP
        IF NOT EXISTS (
            SELECT FROM dev11_mfa.state s JOIN dev11_mfa.audit a ON a.state_version = s.version
            WHERE s.id = NEW.id AND s.version = NEW.version AND s.xmin = a.xmin
              AND a.operation = 'AUTOMATION_FUNCTIONAL'
        ) THEN
            RAISE EXCEPTION 'FT2805_MISSING_SAME_TRANSACTION_AUDIT';
        END IF;

        IF receipt->>'status' IN ('STOPPED', 'NO_MATCH') THEN
            IF (receipt->>'plan_id' IS NULL AND receipt->>'committed_intents' = '0'
                AND receipt->>'committed_events' = '0' AND box = previous_box
                AND ledger->'plans' = prior->'plans' AND ledger->'items' = prior->'items'
                AND ledger->'generated_events' = prior->'generated_events') IS NOT TRUE THEN
                RAISE EXCEPTION 'FT2805_NON_MATCH_PUBLISHED_WORK';
            END IF;
            CONTINUE;
        END IF;

        plan_key := receipt->>'plan_id';
        root_key := receipt->>'root_id';
        reservation_key := receipt->>'reservation_id';
        plan := ledger->'plans'->plan_key;
        units := (receipt->>'committed_intents')::integer;
        IF (receipt->>'status' = 'MATCH' AND NOT ((prior->'plans') ? plan_key)
            AND prior->'reservations'->reservation_key->>'state' = 'RESERVED'
            AND ledger->'reservations'->reservation_key->>'state' = 'COMMITTED'
            AND ledger->'evaluations'->(receipt->>'evaluation_id')->>'commit_id' = receipt->>'id'
            AND plan->>'commit_id' = receipt->>'id' AND plan->>'id' = plan_key
            AND plan->>'evaluation_id' = receipt->>'evaluation_id' AND plan->>'root_id' = root_key
            AND units > 0 AND jsonb_array_length(plan->'item_ids') = units
            AND (SELECT count(DISTINCT value) FROM jsonb_array_elements_text(plan->'item_ids')) = units
            AND (ledger->'roots'->root_key->>'intents_committed')::integer
                - (prior->'roots'->root_key->>'intents_committed')::integer = units
            AND receipt->>'committed_events' = '1'
            AND ledger->'generated_events'->(receipt->'generated_event_ids'->>0)
                ->>'producer_commit_id' = receipt->>'id') IS NOT TRUE THEN
            RAISE EXCEPTION 'FT2805_INCOMPLETE_PLAN_COMMIT';
        END IF;

        FOR item_key IN SELECT jsonb_array_elements_text(plan->'item_ids') LOOP
            item := ledger->'items'->item_key;
            link := item->'outbox';
            effect := box->'effects'->(link->>'effect_id');
            operation := box->'operations'->(link->>'operation_id');
            local_action := box->'actions'->(link->>'action_id');
            IF (NOT ((prior->'items') ? item_key)
                AND NOT ((previous_box->'effects') ? (link->>'effect_id'))
                AND NOT ((previous_box->'operations') ? (link->>'operation_id'))
                AND NOT ((previous_box->'actions') ? (link->>'action_id'))
                AND item->>'state' = 'ADMITTED' AND item->>'plan_id' = plan_key
                AND effect->'automation'->>'item_id' = item_key
                AND effect->'automation'->>'plan_id' = plan_key
                AND effect->>'id' = link->>'effect_id'
                AND effect->>'normalized_digest' = link->>'normalized_digest'
                AND effect->>'operation_id' = operation->>'id'
                AND operation->>'id' = link->>'operation_id' AND operation->>'status' = 'QUEUED'
                AND operation->>'effect_id' = effect->>'id'
                AND operation->>'action_id' = local_action->>'id'
                AND local_action->>'normalized_digest' = effect->>'normalized_digest'
                AND EXISTS (SELECT FROM jsonb_each_text(box->'creation_keys') k
                            WHERE k.value = operation->>'id'
                              AND NOT ((previous_box->'creation_keys') ? k.key))
                AND local_action->>'id' = link->>'action_id'
                AND local_action->>'id' = effect->>'action_id'
                AND local_action->>'operation_id' = operation->>'id'
                AND local_action->>'effect_id' = effect->>'id') IS NOT TRUE THEN
                RAISE EXCEPTION 'FT2805_PARTIAL_OUTBOX';
            END IF;
        END LOOP;
        INSERT INTO dev11_mfa.ft2805_observed VALUES (units);
    END LOOP;
    RETURN NULL;
END $$;

CREATE CONSTRAINT TRIGGER ft2805_plan_uow
AFTER UPDATE ON dev11_mfa.state DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION dev11_mfa.ft2805_check_e2();
COMMIT;
