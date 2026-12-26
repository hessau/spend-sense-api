-- The rule for closing and due dates now lives only in the application (spendsense-domain).
-- The database keeps checks that do not repeat it. Existing cards and statements do not change.

-- New statements must still follow each other without gaps or overlaps, and the first one must
-- contain the day the card was created. The table's own checks keep the due date after closing.
CREATE OR REPLACE FUNCTION guard_card_statement() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE config credit_card_settings%ROWTYPE; last_end DATE; state TEXT; created_on DATE;
BEGIN
    IF TG_OP='DELETE' THEN
        RAISE EXCEPTION 'Statements are preserved' USING ERRCODE='23514',CONSTRAINT='card_statement_immutable';
    END IF;
    SELECT status INTO state FROM account WHERE id=NEW.account_id FOR UPDATE;
    SELECT * INTO config FROM credit_card_settings WHERE account_id=NEW.account_id;
    IF NOT FOUND THEN RAISE EXCEPTION 'Not a card' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity'; END IF;
    IF TG_OP='UPDATE' THEN
        IF OLD.status='closed' AND NEW IS DISTINCT FROM OLD THEN
            RAISE EXCEPTION 'Closed statements are immutable' USING ERRCODE='23514',CONSTRAINT='card_statement_immutable';
        END IF;
        IF ROW(NEW.id,NEW.account_id,NEW.currency_id,NEW.period_start,NEW.period_end_exclusive,NEW.closing_date,NEW.due_date,NEW.billing_timezone,NEW.created_at)
            IS DISTINCT FROM ROW(OLD.id,OLD.account_id,OLD.currency_id,OLD.period_start,OLD.period_end_exclusive,OLD.closing_date,OLD.due_date,OLD.billing_timezone,OLD.created_at) THEN
            RAISE EXCEPTION 'Statement period is immutable' USING ERRCODE='23514',CONSTRAINT='card_statement_immutable';
        END IF;
        IF OLD.status='draft' AND NEW.status='closed' THEN
            IF state='closed' OR (clock_timestamp() AT TIME ZONE OLD.billing_timezone)::date<OLD.period_end_exclusive THEN
                RAISE EXCEPTION 'Period cannot close yet' USING ERRCODE='23514',CONSTRAINT='card_statement_not_ready';
            END IF;
            NEW.version:=OLD.version+1;
            NEW.closed_at:=clock_timestamp();
        END IF;
        RETURN NEW;
    END IF;
    IF NEW.status<>'draft' OR NEW.billing_timezone<>config.billing_timezone
        OR EXISTS(SELECT 1 FROM account_currency ac WHERE ac.account_id=NEW.account_id AND ac.currency_id<>NEW.currency_id)
        OR EXISTS(SELECT 1 FROM credit_card_statement s WHERE s.account_id=NEW.account_id AND s.currency_id=NEW.currency_id
            AND s.period_start<NEW.period_end_exclusive AND NEW.period_start<s.period_end_exclusive) THEN
        RAISE EXCEPTION 'Invalid statement period' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
    END IF;
    SELECT max(period_end_exclusive) INTO last_end FROM credit_card_statement WHERE account_id=NEW.account_id AND currency_id=NEW.currency_id;
    created_on:=(config.created_at AT TIME ZONE config.billing_timezone)::date;
    IF (last_end IS NULL AND (created_on<NEW.period_start OR created_on>=NEW.period_end_exclusive))
        OR (last_end IS NOT NULL AND (NEW.period_start<>last_end OR state='closed')) THEN
        RAISE EXCEPTION 'Statements must advance without gaps' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
    END IF;
    RETURN NEW;
END $$;

-- Purchases cannot be older than the card's first statement.
CREATE OR REPLACE FUNCTION guard_card_purchase_source() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE config credit_card_settings%ROWTYPE; local_date DATE;
BEGIN
    IF TG_OP IN ('UPDATE','DELETE') AND EXISTS(SELECT 1 FROM installment_plan WHERE purchase_transaction_id=OLD.id) THEN
        IF TG_OP='DELETE' THEN
            RAISE EXCEPTION 'Planned purchases cannot be deleted' USING ERRCODE='23514',CONSTRAINT='card_planned_purchase_immutable';
        END IF;
        IF ROW(NEW.account_id,NEW.currency_id,NEW.type,NEW.category_id,NEW.adjustment_direction,NEW.amount,
            NEW.transaction_date,NEW.deleted_at,NEW.is_opening_balance)
            IS DISTINCT FROM ROW(OLD.account_id,OLD.currency_id,OLD.type,OLD.category_id,OLD.adjustment_direction,OLD.amount,
            OLD.transaction_date,OLD.deleted_at,OLD.is_opening_balance) THEN
            RAISE EXCEPTION 'Planned purchase financial fields are immutable' USING ERRCODE='23514',CONSTRAINT='card_planned_purchase_immutable';
        END IF;
    END IF;
    IF TG_OP='DELETE' THEN RETURN OLD; END IF;
    IF NEW.type='expense' THEN
        SELECT * INTO config FROM credit_card_settings WHERE account_id=NEW.account_id;
        IF FOUND THEN
            local_date:=(NEW.transaction_date AT TIME ZONE config.billing_timezone)::date;
            IF NEW.transaction_date>clock_timestamp() OR
                NOT EXISTS(SELECT 1 FROM credit_card_statement s WHERE s.account_id=NEW.account_id AND s.period_start<=local_date) THEN
                RAISE EXCEPTION 'Purchase is outside tracked dates' USING ERRCODE='23514',CONSTRAINT='card_purchase_period';
            END IF;
        END IF;
    END IF;
    RETURN NEW;
END $$;

-- Installments must still be one month apart and add up to the purchase. No two can share a
-- statement: a short month must not move one to the other side of the closing day.
CREATE OR REPLACE FUNCTION guard_card_complete_schedule() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE pid BIGINT; p installment_plan%ROWTYPE; purchase financial_transaction%ROWTYPE;
    n BIGINT; total NUMERIC; first_number SMALLINT; last_number SMALLINT; places SMALLINT; cut SMALLINT;
BEGIN
    IF TG_TABLE_NAME='installment_plan' THEN pid:=NEW.id; ELSE pid:=NEW.installment_plan_id; END IF;
    SELECT * INTO p FROM installment_plan WHERE id=pid;
    SELECT * INTO purchase FROM financial_transaction WHERE id=p.purchase_transaction_id;
    PERFORM 1 FROM account WHERE id=purchase.account_id FOR UPDATE;
    SELECT decimal_places INTO places FROM currency WHERE id=purchase.currency_id;
    SELECT closing_day INTO cut FROM credit_card_settings WHERE account_id=purchase.account_id;
    SELECT count(*),sum(principal_amount),min(installment_number),max(installment_number)
        INTO n,total,first_number,last_number FROM installment WHERE installment_plan_id=pid;
    IF n<>p.installment_count OR total IS DISTINCT FROM purchase.amount OR first_number<>1 OR last_number<>p.installment_count
        OR EXISTS(SELECT 1 FROM installment i WHERE i.installment_plan_id=pid
            AND (i.scheduled_billing_date<>(p.first_billing_date+((i.installment_number-1)||' months')::interval)::date
                OR (extract(day FROM i.scheduled_billing_date)>cut)<>(extract(day FROM p.first_billing_date)>cut)
                OR i.principal_amount<>trunc(purchase.amount/p.installment_count,places)+
                    CASE WHEN i.installment_number<=((purchase.amount-trunc(purchase.amount/p.installment_count,places)*p.installment_count)*power(10::numeric,places))
                        THEN 1/power(10::numeric,places) ELSE 0 END)) THEN
        RAISE EXCEPTION 'Schedule must exactly reconcile principal, count and anchored dates'
            USING ERRCODE='23514',CONSTRAINT='card_installment_integrity';
    END IF;
    RETURN NULL;
END $$;

-- These checks no longer repeat which values the rule allows, only which columns belong together.
ALTER TABLE credit_card_settings DROP CONSTRAINT credit_card_settings_due_days_after_close_check;
ALTER TABLE credit_card_settings DROP CONSTRAINT card_due_rule;
ALTER TABLE credit_card_settings ADD CONSTRAINT card_due_rule CHECK (
    (due_date_rule='days_after_close' AND due_days_after_close IS NOT NULL AND due_days_after_close>0
        AND due_day_of_month IS NULL AND due_month_offset IS NULL)
    OR (due_date_rule='day_of_month' AND due_days_after_close IS NULL
        AND due_day_of_month IS NOT NULL AND due_day_of_month BETWEEN 1 AND 31
        AND due_month_offset IS NOT NULL AND due_month_offset>=0)
);

DROP FUNCTION card_payment_due(DATE,TEXT,SMALLINT,SMALLINT,SMALLINT);
DROP FUNCTION card_period_start(DATE,SMALLINT);
DROP FUNCTION card_period_close(DATE,SMALLINT);
