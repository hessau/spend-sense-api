-- Purchases remain single ledger expenses. Installments only schedule principal.
CREATE TABLE installment_plan (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    purchase_transaction_id BIGINT NOT NULL UNIQUE REFERENCES financial_transaction(id),
    installment_count SMALLINT NOT NULL CHECK(installment_count BETWEEN 2 AND 120),
    first_billing_date DATE NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE installment (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    installment_plan_id BIGINT NOT NULL REFERENCES installment_plan(id),
    installment_number SMALLINT NOT NULL CHECK(installment_number BETWEEN 1 AND 120),
    principal_amount NUMERIC(19,4) NOT NULL CHECK(principal_amount>0 AND principal_amount<1000000000000000),
    scheduled_billing_date DATE NOT NULL,
    UNIQUE(installment_plan_id,installment_number)
);
CREATE INDEX installment_billing_date_idx ON installment(scheduled_billing_date,id);
ALTER TABLE transaction_create_receipt ADD COLUMN response_metadata JSONB NOT NULL DEFAULT '{}'::jsonb
    CHECK(jsonb_typeof(response_metadata)='object');

CREATE FUNCTION card_period_close(d DATE,cut SMALLINT) RETURNS DATE LANGUAGE SQL IMMUTABLE STRICT AS $$
    WITH m AS (SELECT date_trunc('month',d::timestamp)::date first),
    c AS (SELECT first,(first+least(cut::int,extract(day FROM first+interval '1 month - 1 day')::int)-1)::date close FROM m),
    n AS (SELECT (first+interval '1 month')::date first FROM c)
    SELECT CASE WHEN d<=c.close THEN c.close ELSE
        (n.first+least(cut::int,extract(day FROM n.first+interval '1 month - 1 day')::int)-1)::date END
    FROM c CROSS JOIN n;
$$;
CREATE FUNCTION card_period_start(d DATE,cut SMALLINT) RETURNS DATE LANGUAGE SQL IMMUTABLE STRICT AS $$
    SELECT card_period_close((card_period_close(d,cut)-interval '1 month')::date,cut)+1;
$$;

CREATE FUNCTION guard_card_plan_write() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE aid BIGINT; state TEXT; purchase financial_transaction%ROWTYPE; config credit_card_settings%ROWTYPE;
BEGIN
    IF TG_OP<>'INSERT' THEN
        RAISE EXCEPTION 'Plans are immutable' USING ERRCODE='23514',CONSTRAINT='card_planned_purchase_immutable';
    END IF;
    SELECT account_id INTO aid FROM financial_transaction WHERE id=NEW.purchase_transaction_id;
    SELECT status INTO state FROM account WHERE id=aid FOR UPDATE;
    IF state IS DISTINCT FROM 'active' THEN
        RAISE EXCEPTION 'Financing requires an active card' USING ERRCODE='23514',CONSTRAINT='card_installment_integrity';
    END IF;
    SELECT * INTO purchase FROM financial_transaction WHERE id=NEW.purchase_transaction_id;
    SELECT * INTO config FROM credit_card_settings WHERE account_id=aid;
    IF NOT FOUND OR purchase.type<>'expense' OR purchase.deleted_at IS NOT NULL OR purchase.is_opening_balance
        OR NEW.first_billing_date<(purchase.transaction_date AT TIME ZONE config.billing_timezone)::date THEN
        RAISE EXCEPTION 'Invalid installment purchase' USING ERRCODE='23514',CONSTRAINT='card_installment_integrity';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER card_plan_write BEFORE INSERT OR UPDATE OR DELETE ON installment_plan
    FOR EACH ROW EXECUTE FUNCTION guard_card_plan_write();

CREATE FUNCTION guard_card_installment_write() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE total SMALLINT; places SMALLINT; aid BIGINT;
BEGIN
    IF TG_OP<>'INSERT' THEN
        RAISE EXCEPTION 'Schedules are immutable' USING ERRCODE='23514',CONSTRAINT='card_planned_purchase_immutable';
    END IF;
    SELECT ft.account_id INTO aid FROM installment_plan p JOIN financial_transaction ft ON ft.id=p.purchase_transaction_id
        WHERE p.id=NEW.installment_plan_id;
    PERFORM 1 FROM account WHERE id=aid FOR UPDATE;
    SELECT p.installment_count,c.decimal_places INTO total,places FROM installment_plan p
        JOIN financial_transaction ft ON ft.id=p.purchase_transaction_id JOIN currency c ON c.id=ft.currency_id
        WHERE p.id=NEW.installment_plan_id;
    IF total IS NULL OR NEW.installment_number>total OR NEW.principal_amount<>trunc(NEW.principal_amount,places) THEN
        RAISE EXCEPTION 'Invalid installment amount or sequence' USING ERRCODE='23514',CONSTRAINT='card_installment_integrity';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER card_installment_write BEFORE INSERT OR UPDATE OR DELETE ON installment
    FOR EACH ROW EXECUTE FUNCTION guard_card_installment_write();

CREATE FUNCTION guard_card_complete_schedule() RETURNS trigger LANGUAGE plpgsql AS $$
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
                OR card_period_close(i.scheduled_billing_date,cut)<>card_period_close(
                    (date_trunc('month',card_period_close(p.first_billing_date,cut)::timestamp)+((i.installment_number-1)||' months')::interval)::date,cut)
                OR i.principal_amount<>trunc(purchase.amount/p.installment_count,places)+
                    CASE WHEN i.installment_number<=((purchase.amount-trunc(purchase.amount/p.installment_count,places)*p.installment_count)*power(10::numeric,places))
                        THEN 1/power(10::numeric,places) ELSE 0 END)) THEN
        RAISE EXCEPTION 'Schedule must exactly reconcile principal, count and anchored dates'
            USING ERRCODE='23514',CONSTRAINT='card_installment_integrity';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER card_plan_complete AFTER INSERT ON installment_plan
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_card_complete_schedule();
CREATE CONSTRAINT TRIGGER card_installment_complete AFTER INSERT ON installment
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_card_complete_schedule();

CREATE FUNCTION guard_card_purchase_source() RETURNS trigger LANGUAGE plpgsql AS $$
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
                local_date<card_period_start((config.created_at AT TIME ZONE config.billing_timezone)::date,config.closing_day) THEN
                RAISE EXCEPTION 'Purchase is outside tracked dates' USING ERRCODE='23514',CONSTRAINT='card_purchase_period';
            END IF;
        END IF;
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER zz_card_purchase_source BEFORE INSERT OR UPDATE OR DELETE ON financial_transaction
    FOR EACH ROW EXECUTE FUNCTION guard_card_purchase_source();

-- Statements hold local-date billing periods; only closed items are persisted.
CREATE TABLE credit_card_statement (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    account_id BIGINT NOT NULL,
    currency_id BIGINT NOT NULL,
    period_start DATE NOT NULL,
    period_end_exclusive DATE NOT NULL,
    closing_date DATE NOT NULL,
    due_date DATE NOT NULL,
    billing_timezone TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','closed')),
    version BIGINT NOT NULL DEFAULT 1 CHECK(version>0),
    closed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY(account_id,currency_id) REFERENCES account_currency(account_id,currency_id),
    UNIQUE(account_id,currency_id,period_start),
    CHECK(period_start<period_end_exclusive),
    CHECK(closing_date=period_end_exclusive-1),
    CHECK(due_date>closing_date),
    CHECK((status='closed')=(closed_at IS NOT NULL))
);
CREATE UNIQUE INDEX card_one_draft ON credit_card_statement(account_id,currency_id) WHERE status='draft';
CREATE INDEX card_statement_due ON credit_card_statement(account_id,currency_id,due_date,id);
CREATE TABLE credit_card_statement_item (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    statement_id BIGINT NOT NULL REFERENCES credit_card_statement(id),
    transaction_id BIGINT UNIQUE REFERENCES financial_transaction(id),
    installment_id BIGINT UNIQUE REFERENCES installment(id),
    billed_amount NUMERIC(19,4) NOT NULL,
    description_snapshot VARCHAR(300) NOT NULL,
    installment_number SMALLINT,
    installment_count SMALLINT,
    CHECK((transaction_id IS NOT NULL)<>(installment_id IS NOT NULL)),
    CHECK((installment_id IS NULL)=(installment_number IS NULL)),
    CHECK((installment_id IS NULL)=(installment_count IS NULL))
);
CREATE INDEX card_statement_items ON credit_card_statement_item(statement_id,id);

CREATE FUNCTION card_statement_sources(sid BIGINT) RETURNS TABLE(
    transaction_id BIGINT,installment_id BIGINT,purchase_transaction_id BIGINT,plan_id BIGINT,
    billed_amount NUMERIC,purchase_amount NUMERIC,description TEXT,
    installment_number SMALLINT,installment_count SMALLINT,scheduled_billing_date DATE
) LANGUAGE SQL STABLE AS $$
    SELECT ft.id,NULL::bigint,ft.id,NULL::bigint,ft.amount,ft.amount,ft.description::text,
        NULL::smallint,NULL::smallint,NULL::date
    FROM credit_card_statement s JOIN financial_transaction ft ON ft.account_id=s.account_id AND ft.currency_id=s.currency_id
    WHERE s.id=sid AND ft.type='expense' AND ft.deleted_at IS NULL
        AND (ft.transaction_date AT TIME ZONE s.billing_timezone)::date>=s.period_start
        AND (ft.transaction_date AT TIME ZONE s.billing_timezone)::date<s.period_end_exclusive
        AND NOT EXISTS(SELECT 1 FROM installment_plan p WHERE p.purchase_transaction_id=ft.id)
    UNION ALL
    SELECT NULL::bigint,i.id,ft.id,p.id,i.principal_amount,ft.amount,ft.description::text,
        i.installment_number,p.installment_count,i.scheduled_billing_date
    FROM credit_card_statement s JOIN financial_transaction ft ON ft.account_id=s.account_id AND ft.currency_id=s.currency_id
        JOIN installment_plan p ON p.purchase_transaction_id=ft.id JOIN installment i ON i.installment_plan_id=p.id
    WHERE s.id=sid AND ft.deleted_at IS NULL AND i.scheduled_billing_date>=s.period_start AND i.scheduled_billing_date<s.period_end_exclusive;
$$;

CREATE FUNCTION guard_card_statement() RETURNS trigger LANGUAGE plpgsql AS $$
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
        OR NEW.due_date<>NEW.closing_date+config.due_days_after_close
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
CREATE TRIGGER card_statement_write BEFORE INSERT OR UPDATE OR DELETE ON credit_card_statement
    FOR EACH ROW EXECUTE FUNCTION guard_card_statement();

CREATE FUNCTION card_initialize_statement(aid BIGINT) RETURNS void LANGUAGE plpgsql AS $$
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
        VALUES(aid,cid,first_day,close_day+1,close_day,close_day+config.due_days_after_close,config.billing_timezone);
END $$;
CREATE FUNCTION initialize_card_statement_trigger() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM card_initialize_statement(NEW.account_id);
    RETURN NEW;
END $$;
CREATE TRIGGER card_initial_statement AFTER INSERT ON credit_card_settings FOR EACH ROW EXECUTE FUNCTION initialize_card_statement_trigger();
CREATE TRIGGER card_initial_statement_currency AFTER INSERT ON account_currency FOR EACH ROW EXECUTE FUNCTION initialize_card_statement_trigger();
-- Preserve the explicitly recorded tracking origin for any cards already created locally.
SELECT card_initialize_statement(account_id) FROM credit_card_settings ORDER BY account_id;

CREATE FUNCTION guard_card_item() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE sid BIGINT; state TEXT; source RECORD;
BEGIN
    sid:=COALESCE(NEW.statement_id,OLD.statement_id);
    PERFORM 1 FROM account a JOIN credit_card_statement s ON s.account_id=a.id WHERE s.id=sid FOR UPDATE OF a;
    SELECT status INTO state FROM credit_card_statement WHERE id=sid;
    IF state IS DISTINCT FROM 'draft' OR TG_OP<>'INSERT' THEN
        RAISE EXCEPTION 'Bill items can only be materialized when closing' USING ERRCODE='23514',CONSTRAINT='card_statement_immutable';
    END IF;
    IF NEW.transaction_id IS NOT NULL THEN
        SELECT * INTO source FROM card_statement_sources(sid) v WHERE v.transaction_id=NEW.transaction_id AND v.installment_id IS NULL;
    ELSE
        SELECT * INTO source FROM card_statement_sources(sid) v WHERE v.installment_id=NEW.installment_id AND v.transaction_id IS NULL;
    END IF;
    IF NOT FOUND OR ROW(NEW.billed_amount,NEW.description_snapshot,NEW.installment_number,NEW.installment_count)
        IS DISTINCT FROM ROW(source.billed_amount,source.description::varchar,source.installment_number,source.installment_count) THEN
        RAISE EXCEPTION 'Item must match its eligible source' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER card_item_write BEFORE INSERT OR UPDATE OR DELETE ON credit_card_statement_item FOR EACH ROW EXECUTE FUNCTION guard_card_item();

CREATE FUNCTION guard_card_complete_statement() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE sid BIGINT; state TEXT;
BEGIN
    IF TG_TABLE_NAME='credit_card_statement' THEN sid:=NEW.id; ELSE sid:=NEW.statement_id; END IF;
    SELECT status INTO state FROM credit_card_statement WHERE id=sid;
    IF state='draft' THEN
        IF EXISTS(SELECT 1 FROM credit_card_statement_item WHERE statement_id=sid) THEN
            RAISE EXCEPTION 'Draft items are computed, not persisted' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
        END IF;
        RETURN NULL;
    END IF;
    IF TG_TABLE_NAME='credit_card_statement_item' THEN RETURN NULL; END IF;
    IF EXISTS(SELECT transaction_id,installment_id,billed_amount FROM card_statement_sources(sid)
        EXCEPT SELECT transaction_id,installment_id,billed_amount FROM credit_card_statement_item WHERE statement_id=sid)
        OR EXISTS(SELECT transaction_id,installment_id,billed_amount FROM credit_card_statement_item WHERE statement_id=sid
        EXCEPT SELECT transaction_id,installment_id,billed_amount FROM card_statement_sources(sid)) THEN
        RAISE EXCEPTION 'Closed bill must include every eligible source exactly once' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
    END IF;
    IF NOT EXISTS(SELECT 1 FROM credit_card_statement next_s JOIN credit_card_statement s ON s.id=sid
        WHERE next_s.account_id=s.account_id AND next_s.currency_id=s.currency_id AND next_s.period_start=s.period_end_exclusive) THEN
        RAISE EXCEPTION 'Closing must create the next period' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER card_statement_complete AFTER INSERT OR UPDATE ON credit_card_statement
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_card_complete_statement();
CREATE CONSTRAINT TRIGGER card_item_complete AFTER INSERT ON credit_card_statement_item
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_card_complete_statement();

CREATE FUNCTION guard_card_billed_source() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE config credit_card_settings%ROWTYPE; changed BOOLEAN:=true;
BEGIN
    IF TG_OP='DELETE' AND EXISTS(SELECT 1 FROM credit_card_settings WHERE account_id=OLD.account_id) THEN
        RAISE EXCEPTION 'Card history uses tombstones, not physical deletion' USING ERRCODE='23514',CONSTRAINT='card_billed_purchase_immutable';
    END IF;
    IF TG_OP IN ('UPDATE','DELETE') AND EXISTS(SELECT 1 FROM credit_card_statement_item WHERE transaction_id=OLD.id) THEN
        IF TG_OP='DELETE' OR ROW(NEW.account_id,NEW.currency_id,NEW.type,NEW.category_id,NEW.amount,NEW.adjustment_direction,NEW.transaction_date,NEW.deleted_at,NEW.is_opening_balance)
            IS DISTINCT FROM ROW(OLD.account_id,OLD.currency_id,OLD.type,OLD.category_id,OLD.amount,OLD.adjustment_direction,OLD.transaction_date,OLD.deleted_at,OLD.is_opening_balance) THEN
            RAISE EXCEPTION 'Billed source financial fields are immutable' USING ERRCODE='23514',CONSTRAINT='card_billed_purchase_immutable';
        END IF;
    END IF;
    IF TG_OP='DELETE' THEN RETURN OLD; END IF;
    IF TG_OP='UPDATE' THEN
        changed:=ROW(NEW.account_id,NEW.currency_id,NEW.type,NEW.amount,NEW.transaction_date,NEW.deleted_at)
            IS DISTINCT FROM ROW(OLD.account_id,OLD.currency_id,OLD.type,OLD.amount,OLD.transaction_date,OLD.deleted_at);
    END IF;
    IF NEW.type='expense' AND changed AND EXISTS(SELECT 1 FROM credit_card_statement s
        WHERE s.account_id=NEW.account_id AND s.currency_id=NEW.currency_id AND s.status='closed'
        AND (NEW.transaction_date AT TIME ZONE s.billing_timezone)::date>=s.period_start
        AND (NEW.transaction_date AT TIME ZONE s.billing_timezone)::date<s.period_end_exclusive) THEN
        RAISE EXCEPTION 'Purchase is in a closed period' USING ERRCODE='23514',CONSTRAINT='card_purchase_period';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER zzz_card_billed_source BEFORE INSERT OR UPDATE OR DELETE ON financial_transaction FOR EACH ROW EXECUTE FUNCTION guard_card_billed_source();
CREATE FUNCTION guard_card_plan_billing() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE aid BIGINT;
BEGIN
    SELECT account_id INTO aid FROM financial_transaction WHERE id=NEW.purchase_transaction_id;
    PERFORM 1 FROM account WHERE id=aid FOR UPDATE;
    IF EXISTS(SELECT 1 FROM credit_card_statement_item WHERE transaction_id=NEW.purchase_transaction_id) THEN
        RAISE EXCEPTION 'A billed purchase cannot become a plan' USING ERRCODE='23514',CONSTRAINT='card_billed_purchase_immutable';
    END IF;
    IF EXISTS(SELECT 1 FROM credit_card_statement WHERE account_id=aid AND status='closed'
        AND NEW.first_billing_date>=period_start AND NEW.first_billing_date<period_end_exclusive) THEN
        RAISE EXCEPTION 'First installment belongs to a closed period' USING ERRCODE='23514',CONSTRAINT='card_purchase_period';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER zz_card_plan_billing BEFORE INSERT ON installment_plan FOR EACH ROW EXECUTE FUNCTION guard_card_plan_billing();

CREATE FUNCTION invalidate_card_drafts() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE old_aid BIGINT; new_aid BIGINT; old_cid BIGINT; new_cid BIGINT;
    old_time TIMESTAMPTZ; new_time TIMESTAMPTZ; scheduled DATE; purchase_id BIGINT;
BEGIN
    IF TG_TABLE_NAME='financial_transaction' THEN
        IF TG_OP='UPDATE' AND ROW(NEW.account_id,NEW.currency_id,NEW.type,NEW.amount,NEW.transaction_date,NEW.description,NEW.category_id,NEW.deleted_at)
            IS NOT DISTINCT FROM ROW(OLD.account_id,OLD.currency_id,OLD.type,OLD.amount,OLD.transaction_date,OLD.description,OLD.category_id,OLD.deleted_at) THEN RETURN NULL; END IF;
        IF TG_OP<>'INSERT' AND OLD.type='expense' THEN old_aid:=OLD.account_id; old_cid:=OLD.currency_id; old_time:=OLD.transaction_date; purchase_id:=OLD.id; END IF;
        IF TG_OP<>'DELETE' AND NEW.type='expense' THEN new_aid:=NEW.account_id; new_cid:=NEW.currency_id; new_time:=NEW.transaction_date; purchase_id:=NEW.id; END IF;
    ELSIF TG_TABLE_NAME='installment_plan' THEN
        SELECT account_id,currency_id,transaction_date,id INTO new_aid,new_cid,new_time,purchase_id FROM financial_transaction WHERE id=NEW.purchase_transaction_id;
    ELSE
        scheduled:=NEW.scheduled_billing_date;
        SELECT ft.account_id,ft.currency_id,ft.id INTO new_aid,new_cid,purchase_id FROM installment_plan p JOIN financial_transaction ft ON ft.id=p.purchase_transaction_id WHERE p.id=NEW.installment_plan_id;
    END IF;
    UPDATE credit_card_statement s SET version=version+1 WHERE s.status='draft' AND (
        (s.account_id=old_aid AND s.currency_id=old_cid AND (old_time AT TIME ZONE s.billing_timezone)::date>=s.period_start AND (old_time AT TIME ZONE s.billing_timezone)::date<s.period_end_exclusive)
        OR (s.account_id=new_aid AND s.currency_id=new_cid AND ((new_time AT TIME ZONE s.billing_timezone)::date>=s.period_start AND (new_time AT TIME ZONE s.billing_timezone)::date<s.period_end_exclusive
            OR scheduled>=s.period_start AND scheduled<s.period_end_exclusive))
        OR (s.account_id=COALESCE(new_aid,old_aid) AND s.currency_id=COALESCE(new_cid,old_cid) AND EXISTS(
            SELECT 1 FROM installment_plan p JOIN installment i ON i.installment_plan_id=p.id WHERE p.purchase_transaction_id=purchase_id
                AND i.scheduled_billing_date>=s.period_start AND i.scheduled_billing_date<s.period_end_exclusive))
    );
    RETURN NULL;
END $$;
CREATE TRIGGER card_draft_transaction AFTER INSERT OR UPDATE OR DELETE ON financial_transaction FOR EACH ROW EXECUTE FUNCTION invalidate_card_drafts();
CREATE TRIGGER card_draft_plan AFTER INSERT ON installment_plan FOR EACH ROW EXECUTE FUNCTION invalidate_card_drafts();
CREATE TRIGGER card_draft_installment AFTER INSERT ON installment FOR EACH ROW EXECUTE FUNCTION invalidate_card_drafts();

CREATE FUNCTION card_has_obligations(aid BIGINT) RETURNS BOOLEAN LANGUAGE SQL STABLE AS $$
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
        AND COALESCE((SELECT SUM(billed_amount) FROM credit_card_statement_item WHERE statement_id=s.id),0)>0);
$$;
CREATE FUNCTION guard_card_closure() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT 1 FROM credit_card_settings WHERE account_id=OLD.id) THEN
        IF OLD.status='closed' AND NEW.status<>OLD.status THEN
            RAISE EXCEPTION 'Closed cards are terminal' USING ERRCODE='23514',CONSTRAINT='card_obligations';
        END IF;
        IF NEW.status='closed' AND OLD.status<>'closed' AND card_has_obligations(OLD.id) THEN
            RAISE EXCEPTION 'Card obligations remain' USING ERRCODE='23514',CONSTRAINT='card_obligations';
        END IF;
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER card_close_obligations BEFORE UPDATE OF status ON account FOR EACH ROW EXECUTE FUNCTION guard_card_closure();
CREATE FUNCTION guard_card_tracking_origin() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.created_at IS DISTINCT FROM OLD.created_at THEN
        RAISE EXCEPTION 'Card tracking origin is immutable' USING ERRCODE='23514',CONSTRAINT='card_calendar_immutable';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER card_tracking_origin BEFORE UPDATE ON credit_card_settings FOR EACH ROW EXECUTE FUNCTION guard_card_tracking_origin();
