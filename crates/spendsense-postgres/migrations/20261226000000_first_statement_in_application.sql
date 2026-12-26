-- The application now creates each card's first statement, in the same transaction as the card.
-- Existing statements do not change, and guard_card_statement still checks the dates of new ones.
DROP TRIGGER card_initial_statement ON credit_card_settings;
DROP TRIGGER card_initial_statement_currency ON account_currency;
DROP FUNCTION initialize_card_statement_trigger();
DROP FUNCTION card_initialize_statement(BIGINT);

-- The triggers also made sure that no card was left without a statement. This keeps that promise.
CREATE FUNCTION guard_card_first_statement() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS(SELECT 1 FROM credit_card_statement WHERE account_id=NEW.account_id) THEN
        RAISE EXCEPTION 'A card needs its first statement' USING ERRCODE='23514',CONSTRAINT='card_first_statement';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER card_first_statement AFTER INSERT ON credit_card_settings
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_card_first_statement();
