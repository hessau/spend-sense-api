CREATE TABLE transaction_type (code VARCHAR(16) PRIMARY KEY);
INSERT INTO transaction_type VALUES ('adjustment');
CREATE TABLE adjustment_direction (code VARCHAR(8) PRIMARY KEY);
INSERT INTO adjustment_direction VALUES ('increase'), ('decrease');
CREATE TABLE financial_transaction (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    account_id BIGINT NOT NULL,
    currency_id BIGINT NOT NULL,
    type VARCHAR(16) NOT NULL REFERENCES transaction_type(code) CHECK (type='adjustment'),
    adjustment_direction VARCHAR(8) NOT NULL REFERENCES adjustment_direction(code),
    amount NUMERIC(19,4) NOT NULL CHECK (amount>0 AND amount<1000000000000000),
    transaction_date TIMESTAMPTZ NOT NULL DEFAULT now(),
    description VARCHAR(300) NOT NULL CHECK (length(btrim(description))>0),
    notes TEXT,
    is_opening_balance BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    FOREIGN KEY(account_id,currency_id) REFERENCES account_currency(account_id,currency_id)
);
-- Deliberately includes deleted entries: reactivation cannot create a new opening.
CREATE UNIQUE INDEX financial_transaction_one_opening ON financial_transaction(account_id,currency_id)
    WHERE is_opening_balance;
CREATE INDEX financial_transaction_account_currency_date_idx
    ON financial_transaction(account_id,currency_id,transaction_date);

CREATE FUNCTION guard_transaction_insert() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE account_state TEXT; pair_state TEXT; places SMALLINT;
BEGIN
    SELECT status INTO account_state FROM account WHERE id=NEW.account_id AND deleted_at IS NULL FOR UPDATE;
    SELECT ac.status,c.decimal_places INTO pair_state,places
        FROM account_currency ac JOIN currency c ON c.id=ac.currency_id
        WHERE ac.account_id=NEW.account_id AND ac.currency_id=NEW.currency_id AND ac.deleted_at IS NULL;
    IF account_state IS NULL OR account_state='closed' OR pair_state IS DISTINCT FROM 'active' THEN
        RAISE EXCEPTION 'New transactions require a nonclosed account and active currency' USING ERRCODE='23514';
    END IF;
    IF NEW.amount<>trunc(NEW.amount,places) THEN
        RAISE EXCEPTION 'Amount exceeds currency decimal places' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER financial_transaction_insert_guard BEFORE INSERT ON financial_transaction
    FOR EACH ROW EXECUTE FUNCTION guard_transaction_insert();
