INSERT INTO transaction_type VALUES ('transfer_in'),('transfer_out');
CREATE TABLE transfer (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    source_account_id BIGINT NOT NULL,
    source_currency_id BIGINT NOT NULL,
    source_amount NUMERIC(19,4) NOT NULL CHECK(source_amount>0 AND source_amount<1000000000000000),
    destination_account_id BIGINT NOT NULL,
    destination_currency_id BIGINT NOT NULL,
    destination_amount NUMERIC(19,4) NOT NULL CHECK(destination_amount>0 AND destination_amount<1000000000000000),
    exchange_rate NUMERIC(20,10) NOT NULL CHECK(exchange_rate>0),
    transfer_date TIMESTAMPTZ NOT NULL,
    description VARCHAR(300),
    notes TEXT,
    source_transaction_id BIGINT REFERENCES financial_transaction(id) DEFERRABLE INITIALLY DEFERRED,
    destination_transaction_id BIGINT REFERENCES financial_transaction(id) DEFERRABLE INITIALLY DEFERRED,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    FOREIGN KEY(source_account_id,source_currency_id) REFERENCES account_currency(account_id,currency_id),
    FOREIGN KEY(destination_account_id,destination_currency_id) REFERENCES account_currency(account_id,currency_id),
    CONSTRAINT transfer_shape CHECK(source_account_id<>destination_account_id),
    CHECK(description IS NULL OR length(btrim(description))>0),
    CHECK(notes IS NULL OR length(notes)<=4000)
);
CREATE INDEX transfer_owner_idx ON transfer(user_id,id);
ALTER TABLE financial_transaction
    ADD COLUMN transfer_id BIGINT REFERENCES transfer(id),
    DROP CONSTRAINT transaction_direction_shape,
    DROP CONSTRAINT transaction_category_shape,
    ADD CONSTRAINT transaction_direction_shape CHECK (
        (type='adjustment' AND adjustment_direction IS NOT NULL)
        OR (type<>'adjustment' AND adjustment_direction IS NULL)),
    ADD CONSTRAINT transaction_category_shape CHECK (
        (type IN ('income','expense') AND category_id IS NOT NULL)
        OR (type IN ('adjustment','transfer_in','transfer_out') AND category_id IS NULL)),
    ADD CONSTRAINT transaction_transfer_shape CHECK ((type IN ('transfer_in','transfer_out')) = (transfer_id IS NOT NULL));
CREATE UNIQUE INDEX transfer_one_movement ON financial_transaction(transfer_id,type) WHERE transfer_id IS NOT NULL;

-- Deferred validation sees the complete final state, including both movements.
-- This protects raw SQL callers as well as the adapter's atomic operations.
CREATE FUNCTION guard_transfer_integrity() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE tid BIGINT; t transfer%ROWTYPE; outbound financial_transaction%ROWTYPE; inbound financial_transaction%ROWTYPE; places SMALLINT;
BEGIN
    IF TG_TABLE_NAME='transfer' THEN tid:=COALESCE(NEW.id,OLD.id);
    ELSE tid:=COALESCE(NEW.transfer_id,OLD.transfer_id); END IF;
    IF tid IS NULL THEN RETURN NULL; END IF;
    SELECT * INTO t FROM transfer WHERE id=tid;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'Missing transfer' USING ERRCODE='23514',CONSTRAINT='transfer_integrity';
    END IF;
    SELECT * INTO outbound FROM financial_transaction WHERE transfer_id=tid AND type='transfer_out';
    SELECT * INTO inbound FROM financial_transaction WHERE transfer_id=tid AND type='transfer_in';
    IF outbound.id IS NULL OR inbound.id IS NULL
        OR t.source_transaction_id IS DISTINCT FROM outbound.id OR t.destination_transaction_id IS DISTINCT FROM inbound.id
        OR outbound.account_id<>t.source_account_id OR outbound.currency_id<>t.source_currency_id OR outbound.amount<>t.source_amount
        OR inbound.account_id<>t.destination_account_id OR inbound.currency_id<>t.destination_currency_id OR inbound.amount<>t.destination_amount
        OR outbound.transaction_date<>t.transfer_date OR inbound.transaction_date<>t.transfer_date
        OR outbound.description IS DISTINCT FROM COALESCE(t.description,'Transfer') OR inbound.description IS DISTINCT FROM COALESCE(t.description,'Transfer')
        OR outbound.notes IS DISTINCT FROM t.notes OR inbound.notes IS DISTINCT FROM t.notes
        OR outbound.deleted_at IS DISTINCT FROM t.deleted_at OR inbound.deleted_at IS DISTINCT FROM t.deleted_at
        OR (SELECT count(*) FROM financial_transaction WHERE transfer_id=tid)<>2
        OR NOT EXISTS (SELECT 1 FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=t.source_account_id AND p.user_id=t.user_id)
        OR NOT EXISTS (SELECT 1 FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=t.destination_account_id AND p.user_id=t.user_id) THEN
        RAISE EXCEPTION 'Transfer must have two matching owned movements' USING ERRCODE='23514',CONSTRAINT='transfer_integrity';
    END IF;
    SELECT decimal_places INTO places FROM currency WHERE id=t.destination_currency_id;
    IF (t.source_currency_id=t.destination_currency_id AND (t.exchange_rate<>1 OR t.source_amount<>t.destination_amount))
        OR round(t.source_amount*t.exchange_rate,places)<>t.destination_amount THEN
        RAISE EXCEPTION 'Transfer rate does not reconcile' USING ERRCODE='23514',CONSTRAINT='transfer_rate';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER transfer_integrity AFTER INSERT OR UPDATE OR DELETE ON transfer
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_transfer_integrity();
CREATE CONSTRAINT TRIGGER transfer_movement_insert_integrity AFTER INSERT ON financial_transaction
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.transfer_id IS NOT NULL) EXECUTE FUNCTION guard_transfer_integrity();
CREATE CONSTRAINT TRIGGER transfer_movement_update_integrity AFTER UPDATE ON financial_transaction
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.transfer_id IS NOT NULL OR OLD.transfer_id IS NOT NULL) EXECUTE FUNCTION guard_transfer_integrity();
CREATE CONSTRAINT TRIGGER transfer_movement_delete_integrity AFTER DELETE ON financial_transaction
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (OLD.transfer_id IS NOT NULL) EXECUTE FUNCTION guard_transfer_integrity();
CREATE FUNCTION guard_transfer_link() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.transfer_id IS DISTINCT FROM NEW.transfer_id THEN
        RAISE EXCEPTION 'Transfer link is immutable' USING ERRCODE='23514',CONSTRAINT='transfer_immutable';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER transfer_link_immutable BEFORE UPDATE ON financial_transaction FOR EACH ROW EXECUTE FUNCTION guard_transfer_link();
CREATE TABLE transfer_create_receipt (
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    key VARCHAR(128) NOT NULL CHECK(key ~ '^[A-Za-z0-9_.:-]+$'),
    request JSONB NOT NULL,
    snapshot JSONB,
    PRIMARY KEY(user_id,key)
);
CREATE FUNCTION guard_transfer_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT 1 FROM transfer_create_receipt WHERE user_id=NEW.user_id AND key=NEW.key AND snapshot IS NULL) THEN
        RAISE EXCEPTION 'Incomplete transfer receipt' USING ERRCODE='23514',CONSTRAINT='receipt_incomplete';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER transfer_receipt_complete AFTER INSERT OR UPDATE ON transfer_create_receipt
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_transfer_receipt();
