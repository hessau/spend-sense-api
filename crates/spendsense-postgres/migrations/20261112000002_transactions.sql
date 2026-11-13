INSERT INTO transaction_type(code) VALUES ('income'), ('expense');
ALTER TABLE financial_transaction
    DROP CONSTRAINT financial_transaction_type_check,
    ALTER COLUMN adjustment_direction DROP NOT NULL,
    ADD COLUMN category_id BIGINT REFERENCES category(id),
    ADD CONSTRAINT transaction_direction_shape CHECK (
        (type='adjustment' AND adjustment_direction IS NOT NULL)
        OR (type IN ('income','expense') AND adjustment_direction IS NULL)),
    ADD CONSTRAINT transaction_category_shape CHECK (
        (type IN ('income','expense') AND category_id IS NOT NULL)
        OR (type='adjustment' AND category_id IS NULL)),
    ADD CONSTRAINT transaction_opening_shape CHECK (NOT is_opening_balance OR type='adjustment');
CREATE INDEX financial_transaction_live_date_idx ON financial_transaction(transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_live_account_date_idx ON financial_transaction(account_id,transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_live_currency_date_idx ON financial_transaction(currency_id,transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_live_type_date_idx ON financial_transaction(type,transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_category_idx ON financial_transaction(category_id);

CREATE TABLE transaction_create_receipt (
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    key VARCHAR(128) NOT NULL CHECK (key ~ '^[A-Za-z0-9_.:-]+$'),
    request JSONB NOT NULL,
    transaction_id BIGINT REFERENCES financial_transaction(id),
    snapshot JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY(user_id,key),
    CHECK ((transaction_id IS NULL) = (snapshot IS NULL))
);
CREATE FUNCTION guard_completed_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM transaction_create_receipt
        WHERE user_id=NEW.user_id AND key=NEW.key AND (transaction_id IS NULL OR snapshot IS NULL)) THEN
        RAISE EXCEPTION 'Incomplete transaction receipt' USING ERRCODE='23514', CONSTRAINT='receipt_incomplete';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER transaction_receipt_complete
    AFTER INSERT OR UPDATE ON transaction_create_receipt DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION guard_completed_receipt();

DROP TRIGGER financial_transaction_insert_guard ON financial_transaction;
DROP FUNCTION guard_transaction_insert();
CREATE FUNCTION guard_transaction_write() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    parent BIGINT; old_parent BIGINT; owner BIGINT; state TEXT;
    pair_state TEXT; places SMALLINT; category_kind TEXT; category_state TEXT;
    retained_category BOOLEAN := false;
BEGIN
    IF TG_OP='UPDATE' THEN
        IF OLD.is_opening_balance OR OLD.is_opening_balance IS DISTINCT FROM NEW.is_opening_balance THEN
            RAISE EXCEPTION 'Opening entries are immutable' USING ERRCODE='23514',CONSTRAINT='transaction_opening_immutable';
        END IF;
        IF OLD.deleted_at IS NOT NULL THEN
            RAISE EXCEPTION 'Deleted entries are immutable' USING ERRCODE='23514',CONSTRAINT='transaction_deleted';
        END IF;
        old_parent := OLD.account_id;
        retained_category := OLD.category_id IS NOT DISTINCT FROM NEW.category_id AND OLD.type=NEW.type;
    END IF;
    FOR parent IN SELECT DISTINCT v FROM unnest(ARRAY[old_parent,NEW.account_id]) AS x(v)
        WHERE v IS NOT NULL ORDER BY v LOOP
        SELECT status INTO state FROM account WHERE id=parent AND deleted_at IS NULL FOR UPDATE;
        IF state IS NULL OR state='closed' OR (state<>'active' AND NOT (TG_OP='INSERT' AND NEW.is_opening_balance)) THEN
            RAISE EXCEPTION 'Account is not writable' USING ERRCODE='23514',CONSTRAINT='transaction_account_state';
        END IF;
    END LOOP;
    IF TG_OP='UPDATE' THEN
        PERFORM 1 FROM account_currency WHERE account_id=OLD.account_id AND currency_id=OLD.currency_id
            AND status='active' AND deleted_at IS NULL;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'Old position is inactive' USING ERRCODE='23514',CONSTRAINT='transaction_currency_state';
        END IF;
    END IF;
    SELECT ac.status,c.decimal_places INTO pair_state,places
        FROM account_currency ac JOIN currency c ON c.id=ac.currency_id
        WHERE ac.account_id=NEW.account_id AND ac.currency_id=NEW.currency_id AND ac.deleted_at IS NULL
        FOR SHARE OF c;
    IF pair_state IS DISTINCT FROM 'active' THEN
        RAISE EXCEPTION 'Position is inactive' USING ERRCODE='23514',CONSTRAINT='transaction_currency_state';
    END IF;
    IF NEW.amount<>trunc(NEW.amount,places) THEN
        RAISE EXCEPTION 'Currency precision exceeded' USING ERRCODE='23514',CONSTRAINT='transaction_precision';
    END IF;
    IF NEW.category_id IS NOT NULL THEN
        SELECT p.user_id INTO owner FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=NEW.account_id;
        SELECT type,status INTO category_kind,category_state FROM category
            WHERE id=NEW.category_id AND deleted_at IS NULL AND (is_system OR user_id=owner) FOR SHARE;
        IF category_kind IS DISTINCT FROM NEW.type OR (NOT retained_category AND category_state IS DISTINCT FROM 'active') THEN
            RAISE EXCEPTION 'Category is unavailable' USING ERRCODE='23514',CONSTRAINT='transaction_category_unavailable';
        END IF;
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER financial_transaction_write_guard BEFORE INSERT OR UPDATE ON financial_transaction
    FOR EACH ROW EXECUTE FUNCTION guard_transaction_write();

-- VOLATILE PL/pgSQL queries take fresh READ COMMITTED snapshots. The adapter also
-- explicitly locks first, then checks in a separate statement after any lock wait.
CREATE FUNCTION guard_category_transaction_type() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.type IS DISTINCT FROM OLD.type AND EXISTS (
        SELECT 1 FROM financial_transaction WHERE category_id=OLD.id) THEN
        RAISE EXCEPTION 'Historically referenced category cannot change type'
            USING ERRCODE='23514',CONSTRAINT='category_type_referenced';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER category_transaction_type_guard BEFORE UPDATE OF type ON category
    FOR EACH ROW EXECUTE FUNCTION guard_category_transaction_type();
