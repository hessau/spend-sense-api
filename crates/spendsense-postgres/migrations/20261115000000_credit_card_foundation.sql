-- Forward-only card foundation. Existing financial history is preserved.
INSERT INTO account_category(code) VALUES ('credit');
INSERT INTO account_type(name,category) VALUES ('Credit Card','credit');

CREATE TABLE credit_card_settings (
    account_id BIGINT PRIMARY KEY REFERENCES account(id),
    credit_limit NUMERIC(19,4),
    closing_day SMALLINT NOT NULL CHECK(closing_day BETWEEN 1 AND 31),
    due_days_after_close SMALLINT NOT NULL CHECK(due_days_after_close BETWEEN 1 AND 90),
    billing_timezone TEXT NOT NULL,
    version BIGINT NOT NULL DEFAULT 1 CHECK(version>0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK(credit_limit IS NULL OR (credit_limit>0 AND credit_limit<1000000000000000))
);

CREATE TABLE account_create_receipt (
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    key VARCHAR(128) NOT NULL CHECK(key ~ '^[A-Za-z0-9_.:-]+$'),
    request JSONB NOT NULL,
    account_id BIGINT REFERENCES account(id),
    snapshot JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY(user_id,key),
    CHECK((account_id IS NULL)=(snapshot IS NULL))
);
CREATE FUNCTION guard_card_account_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT 1 FROM account_create_receipt WHERE user_id=NEW.user_id AND key=NEW.key
        AND (account_id IS NULL OR snapshot IS NULL)) THEN
        RAISE EXCEPTION 'Incomplete account receipt' USING ERRCODE='23514',CONSTRAINT='account_receipt_incomplete';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER card_account_receipt_complete
    AFTER INSERT OR UPDATE ON account_create_receipt DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION guard_card_account_receipt();

-- Check the final configuration, allowing atomic account/position/settings creation.
CREATE FUNCTION guard_credit_card_configuration() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE aid BIGINT; kind TEXT; config credit_card_settings%ROWTYPE; places SMALLINT; positions BIGINT;
BEGIN
    IF TG_TABLE_NAME='account' THEN aid:=COALESCE(NEW.id,OLD.id);
    ELSE aid:=COALESCE(NEW.account_id,OLD.account_id); END IF;
    SELECT t.category INTO kind FROM account a JOIN account_type t ON t.id=a.account_type_id
        WHERE a.id=aid FOR UPDATE OF a;
    IF NOT FOUND THEN RETURN NULL; END IF;
    SELECT * INTO config FROM credit_card_settings WHERE account_id=aid;
    IF kind<>'credit' THEN
        IF FOUND THEN
            RAISE EXCEPTION 'Card settings require a credit account' USING ERRCODE='23514',CONSTRAINT='card_configuration';
        END IF;
        RETURN NULL;
    END IF;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'Credit accounts require settings' USING ERRCODE='23514',CONSTRAINT='card_configuration';
    END IF;
    SELECT count(*) INTO positions FROM account_currency WHERE account_id=aid;
    IF positions<>1 THEN
        RAISE EXCEPTION 'Credit accounts require exactly one currency' USING ERRCODE='23514',CONSTRAINT='card_single_currency';
    END IF;
    SELECT c.decimal_places INTO places FROM account_currency ac JOIN currency c ON c.id=ac.currency_id
        WHERE ac.account_id=aid AND ac.status='active' AND ac.deleted_at IS NULL;
    IF places IS NULL OR (config.credit_limit IS NOT NULL AND config.credit_limit<>trunc(config.credit_limit,places)) THEN
        RAISE EXCEPTION 'Invalid card currency or limit precision' USING ERRCODE='23514',CONSTRAINT='card_currency_precision';
    END IF;
    IF NOT EXISTS(SELECT 1 FROM pg_timezone_names WHERE name=config.billing_timezone) THEN
        RAISE EXCEPTION 'Invalid billing timezone' USING ERRCODE='23514',CONSTRAINT='card_timezone';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER card_account_configuration AFTER INSERT OR UPDATE ON account
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_credit_card_configuration();
CREATE CONSTRAINT TRIGGER card_settings_configuration AFTER INSERT OR UPDATE OR DELETE ON credit_card_settings
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_credit_card_configuration();
CREATE CONSTRAINT TRIGGER card_currency_configuration AFTER INSERT OR UPDATE OR DELETE ON account_currency
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_credit_card_configuration();

CREATE FUNCTION guard_credit_card_settings_write() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE state TEXT;
BEGIN
    SELECT status INTO state FROM account WHERE id=COALESCE(NEW.account_id,OLD.account_id) FOR UPDATE;
    IF TG_OP='DELETE' OR state='closed' THEN
        RAISE EXCEPTION 'Card settings are preserved and closed accounts are read only' USING ERRCODE='23514',CONSTRAINT='card_settings_immutable';
    END IF;
    IF TG_OP='UPDATE' THEN
        IF NEW.account_id<>OLD.account_id OR NEW.closing_day<>OLD.closing_day
            OR NEW.due_days_after_close<>OLD.due_days_after_close OR NEW.billing_timezone<>OLD.billing_timezone THEN
            RAISE EXCEPTION 'Billing calendar changes require an effective date design' USING ERRCODE='23514',CONSTRAINT='card_calendar_immutable';
        END IF;
        IF NEW.credit_limit IS DISTINCT FROM OLD.credit_limit THEN
            NEW.version:=OLD.version+1;
            NEW.updated_at:=now();
        ELSE
            NEW.version:=OLD.version;
            NEW.updated_at:=OLD.updated_at;
        END IF;
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER credit_card_settings_write BEFORE INSERT OR UPDATE OR DELETE ON credit_card_settings
    FOR EACH ROW EXECUTE FUNCTION guard_credit_card_settings_write();

CREATE FUNCTION guard_credit_card_currency_identity() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE aid BIGINT; kind TEXT;
BEGIN
    aid:=COALESCE(NEW.account_id,OLD.account_id);
    SELECT t.category INTO kind FROM account a JOIN account_type t ON t.id=a.account_type_id
        WHERE a.id=aid FOR UPDATE OF a;
    IF kind='credit' THEN
        IF TG_OP='DELETE' OR (TG_OP='UPDATE' AND (NEW.account_id<>OLD.account_id OR NEW.currency_id<>OLD.currency_id))
            OR (TG_OP='INSERT' AND EXISTS(SELECT 1 FROM account_currency WHERE account_id=aid)) THEN
            RAISE EXCEPTION 'Credit card currency is immutable' USING ERRCODE='23514',CONSTRAINT='card_single_currency';
        END IF;
    END IF;
    IF TG_OP='UPDATE' AND NEW.account_id<>OLD.account_id AND EXISTS(
        SELECT 1 FROM account a JOIN account_type t ON t.id=a.account_type_id WHERE a.id=OLD.account_id AND t.category='credit') THEN
        RAISE EXCEPTION 'Credit card currency is immutable' USING ERRCODE='23514',CONSTRAINT='card_single_currency';
    END IF;
    IF TG_OP='DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER zz_credit_card_currency_identity BEFORE INSERT OR UPDATE OR DELETE ON account_currency
    FOR EACH ROW EXECUTE FUNCTION guard_credit_card_currency_identity();

CREATE FUNCTION guard_credit_card_account_type() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.account_type_id<>OLD.account_type_id AND EXISTS(
        SELECT 1 FROM account_type WHERE id IN (NEW.account_type_id,OLD.account_type_id) AND category='credit') THEN
        RAISE EXCEPTION 'Converting account types requires reconciliation' USING ERRCODE='23514',CONSTRAINT='card_account_type_immutable';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER credit_card_account_type BEFORE UPDATE OF account_type_id ON account
    FOR EACH ROW EXECUTE FUNCTION guard_credit_card_account_type();
CREATE FUNCTION guard_credit_type_category() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.category<>OLD.category AND (NEW.category='credit' OR OLD.category='credit')
        AND EXISTS(SELECT 1 FROM account WHERE account_type_id=OLD.id) THEN
        RAISE EXCEPTION 'Referenced account type cannot change credit semantics' USING ERRCODE='23514',CONSTRAINT='card_account_type_immutable';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER credit_type_category BEFORE UPDATE OF category ON account_type
    FOR EACH ROW EXECUTE FUNCTION guard_credit_type_category();

CREATE FUNCTION guard_credit_card_movement_type() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT 1 FROM account a JOIN account_type t ON t.id=a.account_type_id
        WHERE a.id=NEW.account_id AND t.category='credit')
        AND (NEW.type NOT IN ('expense','transfer_in') OR NEW.is_opening_balance) THEN
        RAISE EXCEPTION 'Only purchases and incoming payments are supported on cards'
            USING ERRCODE='23514',CONSTRAINT='card_movement_type';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER zz_credit_card_movement_type BEFORE INSERT OR UPDATE ON financial_transaction
    FOR EACH ROW EXECUTE FUNCTION guard_credit_card_movement_type();
