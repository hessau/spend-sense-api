DO $$ BEGIN
    IF EXISTS (SELECT 1 FROM account) THEN
        RAISE EXCEPTION 'BE-08 requires a clean database: existing metadata-only accounts must be removed through an explicit development reset before migration';
    END IF;
END $$;

CREATE TABLE account_currency_status (code VARCHAR(8) PRIMARY KEY);
INSERT INTO account_currency_status VALUES ('active'), ('inactive');
CREATE TABLE account_currency (
    account_id BIGINT NOT NULL REFERENCES account(id),
    currency_id BIGINT NOT NULL REFERENCES currency(id),
    is_primary BOOLEAN NOT NULL DEFAULT false,
    status VARCHAR(8) NOT NULL DEFAULT 'active' REFERENCES account_currency_status(code),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    PRIMARY KEY (account_id, currency_id),
    CHECK (NOT is_primary OR (status='active' AND deleted_at IS NULL))
);
CREATE UNIQUE INDEX account_currency_one_primary ON account_currency(account_id)
    WHERE status='active' AND is_primary AND deleted_at IS NULL;
CREATE INDEX account_currency_currency_idx ON account_currency(currency_id, account_id);

-- All writers, including direct SQL, serialize on the same parent. Ordered locks
-- also cover moving a pair between accounts without introducing lock inversion.
CREATE FUNCTION lock_account_currency_parent() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP='INSERT' THEN
        PERFORM id FROM account WHERE id=NEW.account_id FOR UPDATE;
    ELSIF TG_OP='DELETE' THEN
        PERFORM id FROM account WHERE id=OLD.account_id FOR UPDATE;
    ELSE
        PERFORM id FROM account WHERE id IN (OLD.account_id,NEW.account_id) ORDER BY id FOR UPDATE;
    END IF;
    IF TG_OP='DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER account_currency_parent_lock BEFORE INSERT OR UPDATE OR DELETE
    ON account_currency FOR EACH ROW EXECUTE FUNCTION lock_account_currency_parent();

CREATE FUNCTION check_account_currencies() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE parent_id BIGINT; parent_ids BIGINT[]; active_count BIGINT; primary_count BIGINT;
BEGIN
    IF TG_TABLE_NAME='account' THEN
        parent_ids := ARRAY[NEW.id];
    ELSIF TG_OP='INSERT' THEN
        parent_ids := ARRAY[NEW.account_id];
    ELSIF TG_OP='DELETE' THEN
        parent_ids := ARRAY[OLD.account_id];
    ELSE
        parent_ids := ARRAY[OLD.account_id,NEW.account_id];
    END IF;
    FOREACH parent_id IN ARRAY parent_ids LOOP
        IF EXISTS (SELECT 1 FROM account WHERE id=parent_id) THEN
            SELECT count(*), count(*) FILTER (WHERE is_primary)
            INTO active_count,primary_count FROM account_currency
            WHERE account_id=parent_id AND status='active' AND deleted_at IS NULL;
            IF active_count=0 OR primary_count<>1 THEN
                RAISE EXCEPTION 'An account requires active currencies and exactly one active primary'
                    USING ERRCODE='23514', CONSTRAINT='account_currency_required_primary';
            END IF;
        END IF;
    END LOOP;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER account_requires_currencies AFTER INSERT ON account
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION check_account_currencies();
CREATE CONSTRAINT TRIGGER account_currency_invariant AFTER INSERT OR UPDATE OR DELETE ON account_currency
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION check_account_currencies();
