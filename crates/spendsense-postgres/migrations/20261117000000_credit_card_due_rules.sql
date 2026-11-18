-- Preserve existing schedules and receipts; extend only new card configuration.
ALTER TABLE credit_card_settings
    ADD COLUMN due_date_rule TEXT NOT NULL DEFAULT 'days_after_close',
    ALTER COLUMN due_days_after_close DROP NOT NULL,
    ADD COLUMN due_day_of_month SMALLINT,
    ADD COLUMN due_month_offset SMALLINT;
ALTER TABLE credit_card_settings ADD CONSTRAINT card_due_rule CHECK (
    (due_date_rule='days_after_close' AND due_days_after_close IS NOT NULL
        AND due_days_after_close BETWEEN 1 AND 90 AND due_day_of_month IS NULL AND due_month_offset IS NULL)
    OR (due_date_rule='day_of_month' AND due_days_after_close IS NULL
        AND due_day_of_month IS NOT NULL AND due_day_of_month BETWEEN 1 AND 31
        AND due_month_offset IS NOT NULL AND due_month_offset IN (0,1)
        AND (due_month_offset=1 OR (closing_day<=27 AND due_day_of_month>closing_day)))
);

CREATE FUNCTION card_payment_due(close_date DATE, rule TEXT, days SMALLINT, day SMALLINT, month_offset SMALLINT)
RETURNS DATE LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE target_month DATE; result DATE;
BEGIN
    IF close_date IS NULL THEN
        RAISE EXCEPTION 'Closing date is required' USING ERRCODE='23514',CONSTRAINT='card_due_rule';
    END IF;
    IF rule='days_after_close' AND days BETWEEN 1 AND 90 AND day IS NULL AND month_offset IS NULL THEN
        result:=close_date+days;
    ELSIF rule='day_of_month' AND days IS NULL AND day BETWEEN 1 AND 31
        AND (month_offset=1 OR (month_offset=0 AND extract(day FROM close_date)<=27 AND day>extract(day FROM close_date))) THEN
        target_month:=(date_trunc('month',close_date::timestamp)+make_interval(months=>month_offset))::date;
        result:=target_month+least(day,extract(day FROM (target_month+interval '1 month - 1 day'))::integer)-1;
    ELSE
        RAISE EXCEPTION 'Invalid payment due rule' USING ERRCODE='23514',CONSTRAINT='card_due_rule';
    END IF;
    IF result<=close_date THEN
        RAISE EXCEPTION 'Payment must follow closing' USING ERRCODE='23514',CONSTRAINT='card_due_rule';
    END IF;
    RETURN result;
END $$;

CREATE OR REPLACE FUNCTION guard_credit_card_settings_write() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE state TEXT;
BEGIN
    SELECT status INTO state FROM account WHERE id=COALESCE(NEW.account_id,OLD.account_id) FOR UPDATE;
    IF TG_OP='DELETE' OR state='closed' THEN
        RAISE EXCEPTION 'Card settings are preserved and closed accounts are read only' USING ERRCODE='23514',CONSTRAINT='card_settings_immutable';
    END IF;
    IF TG_OP='UPDATE' THEN
        IF NEW.account_id<>OLD.account_id OR NEW.closing_day<>OLD.closing_day
            OR NEW.due_days_after_close IS DISTINCT FROM OLD.due_days_after_close
            OR NEW.due_date_rule IS DISTINCT FROM OLD.due_date_rule
            OR NEW.due_day_of_month IS DISTINCT FROM OLD.due_day_of_month
            OR NEW.due_month_offset IS DISTINCT FROM OLD.due_month_offset OR NEW.billing_timezone<>OLD.billing_timezone THEN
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

CREATE OR REPLACE FUNCTION guard_card_statement() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE config credit_card_settings%ROWTYPE; last_end DATE; state TEXT;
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
        OR NEW.closing_date<>card_period_close(NEW.period_start,config.closing_day)
        OR NEW.period_start<>card_period_start(NEW.period_start,config.closing_day)
        OR NEW.due_date<>card_payment_due(NEW.closing_date,config.due_date_rule,config.due_days_after_close,config.due_day_of_month,config.due_month_offset)
        OR EXISTS(SELECT 1 FROM account_currency ac WHERE ac.account_id=NEW.account_id AND ac.currency_id<>NEW.currency_id)
        OR EXISTS(SELECT 1 FROM credit_card_statement s WHERE s.account_id=NEW.account_id AND s.currency_id=NEW.currency_id
            AND s.period_start<NEW.period_end_exclusive AND NEW.period_start<s.period_end_exclusive) THEN
        RAISE EXCEPTION 'Invalid statement period' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
    END IF;
    SELECT max(period_end_exclusive) INTO last_end FROM credit_card_statement WHERE account_id=NEW.account_id AND currency_id=NEW.currency_id;
    IF (last_end IS NULL AND NEW.period_start<>card_period_start((config.created_at AT TIME ZONE config.billing_timezone)::date,config.closing_day))
        OR (last_end IS NOT NULL AND (NEW.period_start<>last_end OR state='closed')) THEN
        RAISE EXCEPTION 'Statements must advance without gaps' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
    END IF;
    RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION card_initialize_statement(aid BIGINT) RETURNS void LANGUAGE plpgsql AS $$
DECLARE config credit_card_settings%ROWTYPE; cid BIGINT; first_day DATE; close_day DATE;
BEGIN
    PERFORM 1 FROM account WHERE id=aid FOR UPDATE;
    IF EXISTS(SELECT 1 FROM credit_card_statement WHERE account_id=aid) THEN RETURN; END IF;
    SELECT * INTO config FROM credit_card_settings WHERE account_id=aid;
    SELECT currency_id INTO cid FROM account_currency WHERE account_id=aid AND deleted_at IS NULL;
    IF config.account_id IS NULL OR cid IS NULL THEN RETURN; END IF;
    IF NOT EXISTS(SELECT 1 FROM pg_timezone_names WHERE name=config.billing_timezone) THEN
        RETURN; -- The existing deferred configuration guard reports card_timezone.
    END IF;
    first_day:=card_period_start((config.created_at AT TIME ZONE config.billing_timezone)::date,config.closing_day);
    close_day:=card_period_close(first_day,config.closing_day);
    INSERT INTO credit_card_statement(account_id,currency_id,period_start,period_end_exclusive,closing_date,due_date,billing_timezone)
        VALUES(aid,cid,first_day,close_day+1,close_day,card_payment_due(close_day,config.due_date_rule,config.due_days_after_close,config.due_day_of_month,config.due_month_offset),config.billing_timezone);
END $$;

