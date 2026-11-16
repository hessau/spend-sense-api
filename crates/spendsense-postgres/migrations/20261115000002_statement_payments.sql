CREATE TABLE statement_payment_allocation (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    statement_id BIGINT NOT NULL REFERENCES credit_card_statement(id),
    transfer_id BIGINT NOT NULL REFERENCES transfer(id),
    amount NUMERIC(19,4) NOT NULL CHECK(amount>0 AND amount<1000000000000000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(statement_id,transfer_id)
);
CREATE INDEX statement_payment_transfer_idx ON statement_payment_allocation(transfer_id);
CREATE TABLE card_operation_receipt (
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    operation TEXT NOT NULL CHECK(operation IN ('pay_statement','allocate_payment')),
    key VARCHAR(128) NOT NULL CHECK(length(key)>0 AND key ~ '^[A-Za-z0-9_.:-]+$'),
    request JSONB NOT NULL,
    allocation_id BIGINT REFERENCES statement_payment_allocation(id),
    snapshot JSONB,
    PRIMARY KEY(user_id,operation,key),
    CHECK((allocation_id IS NULL)=(snapshot IS NULL))
);
CREATE FUNCTION guard_completed_card_operation() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT 1 FROM card_operation_receipt WHERE user_id=NEW.user_id AND operation=NEW.operation AND key=NEW.key
        AND (allocation_id IS NULL OR snapshot IS NULL)) THEN
        RAISE EXCEPTION 'Incomplete card operation' USING ERRCODE='23514',CONSTRAINT='card_operation_incomplete';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER card_operation_complete AFTER INSERT OR UPDATE ON card_operation_receipt
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_completed_card_operation();

CREATE FUNCTION guard_statement_allocation() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE t transfer%ROWTYPE; s credit_card_statement%ROWTYPE; places SMALLINT; paid NUMERIC; billed NUMERIC;
BEGIN
    IF TG_OP<>'INSERT' THEN
        RAISE EXCEPTION 'Allocations are immutable' USING ERRCODE='23514',CONSTRAINT='card_allocation_conflict';
    END IF;
    -- Follow existing-transfer mutation order, including for direct SQL callers.
    SELECT * INTO t FROM transfer WHERE id=NEW.transfer_id FOR UPDATE;
    IF NOT FOUND THEN RAISE EXCEPTION 'Missing payment' USING ERRCODE='23514',CONSTRAINT='card_allocation_conflict'; END IF;
    PERFORM 1 FROM account WHERE id IN (t.source_account_id,t.destination_account_id) ORDER BY id FOR UPDATE;
    SELECT * INTO s FROM credit_card_statement WHERE id=NEW.statement_id FOR UPDATE;
    IF NOT FOUND OR s.status<>'closed' OR t.deleted_at IS NOT NULL OR t.destination_account_id<>s.account_id
        OR t.destination_currency_id<>s.currency_id OR t.source_transaction_id IS NULL OR t.destination_transaction_id IS NULL
        OR NOT EXISTS(SELECT 1 FROM account a JOIN person p ON p.id=a.person_id JOIN credit_card_settings cc ON cc.account_id=a.id
            WHERE a.id=s.account_id AND a.status='active' AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND p.user_id=t.user_id)
        OR NOT EXISTS(SELECT 1 FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=t.source_account_id
            AND a.status='active' AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND p.user_id=t.user_id)
        OR NOT EXISTS(SELECT 1 FROM account_currency WHERE account_id=s.account_id AND currency_id=s.currency_id AND status='active' AND deleted_at IS NULL)
        OR NOT EXISTS(SELECT 1 FROM account_currency WHERE account_id=t.source_account_id AND currency_id=t.source_currency_id AND status='active' AND deleted_at IS NULL) THEN
        RAISE EXCEPTION 'Payment cannot fund this bill' USING ERRCODE='23514',CONSTRAINT='card_allocation_conflict';
    END IF;
    SELECT decimal_places INTO places FROM currency WHERE id=s.currency_id;
    SELECT COALESCE(sum(amount),0) INTO paid FROM statement_payment_allocation WHERE transfer_id=t.id;
    IF NEW.amount<>trunc(NEW.amount,places) OR NEW.amount+paid>t.destination_amount THEN
        RAISE EXCEPTION 'Payment availability exceeded' USING ERRCODE='23514',CONSTRAINT='card_allocation_conflict';
    END IF;
    SELECT COALESCE(sum(amount),0) INTO paid FROM statement_payment_allocation WHERE statement_id=s.id;
    SELECT COALESCE(sum(billed_amount),0) INTO billed FROM credit_card_statement_item WHERE statement_id=s.id;
    IF NEW.amount+paid>billed THEN
        RAISE EXCEPTION 'Bill availability exceeded' USING ERRCODE='23514',CONSTRAINT='card_allocation_conflict';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER statement_allocation_write BEFORE INSERT OR UPDATE OR DELETE ON statement_payment_allocation
    FOR EACH ROW EXECUTE FUNCTION guard_statement_allocation();

CREATE FUNCTION guard_allocated_transfer() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE tid BIGINT;
BEGIN
    IF TG_TABLE_NAME='transfer' THEN tid:=OLD.id;
    ELSE tid:=OLD.transfer_id; END IF;
    IF tid IS NOT NULL AND EXISTS(SELECT 1 FROM statement_payment_allocation WHERE transfer_id=tid) THEN
        RAISE EXCEPTION 'Allocated payments cannot be changed' USING ERRCODE='23514',CONSTRAINT='card_allocated_transfer_immutable';
    END IF;
    IF TG_OP='DELETE' THEN RETURN OLD; ELSE RETURN NEW; END IF;
END $$;
CREATE TRIGGER zzzz_allocated_transfer BEFORE UPDATE OR DELETE ON transfer FOR EACH ROW EXECUTE FUNCTION guard_allocated_transfer();
CREATE TRIGGER zzzz_allocated_movement BEFORE UPDATE OR DELETE ON financial_transaction FOR EACH ROW EXECUTE FUNCTION guard_allocated_transfer();

CREATE OR REPLACE FUNCTION card_has_obligations(aid BIGINT) RETURNS BOOLEAN LANGUAGE SQL STABLE AS $$
    SELECT EXISTS(SELECT 1 FROM account_currency ac WHERE ac.account_id=aid AND
        COALESCE((SELECT SUM(CASE WHEN ft.type='transfer_in' THEN ft.amount ELSE -ft.amount END)
            FROM financial_transaction ft WHERE ft.account_id=aid AND ft.currency_id=ac.currency_id AND ft.deleted_at IS NULL),0)<>0)
    OR EXISTS(SELECT 1 FROM installment i JOIN installment_plan p ON p.id=i.installment_plan_id
        JOIN financial_transaction ft ON ft.id=p.purchase_transaction_id WHERE ft.account_id=aid
        AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi JOIN credit_card_statement s ON s.id=bi.statement_id AND s.status='closed' WHERE bi.installment_id=i.id))
    OR EXISTS(SELECT 1 FROM financial_transaction ft WHERE ft.account_id=aid AND ft.type='expense' AND ft.deleted_at IS NULL
        AND NOT EXISTS(SELECT 1 FROM installment_plan p WHERE p.purchase_transaction_id=ft.id)
        AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi JOIN credit_card_statement s ON s.id=bi.statement_id AND s.status='closed' WHERE bi.transaction_id=ft.id))
    OR EXISTS(SELECT 1 FROM credit_card_statement s WHERE s.account_id=aid AND s.status='closed'
        AND COALESCE((SELECT SUM(billed_amount) FROM credit_card_statement_item WHERE statement_id=s.id),0)
            >COALESCE((SELECT SUM(amount) FROM statement_payment_allocation WHERE statement_id=s.id),0));
$$;
