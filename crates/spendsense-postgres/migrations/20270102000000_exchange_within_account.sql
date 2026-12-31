-- A transfer may stay inside one account when it changes currency: the two sides must be different
-- account-currency pairs, not different accounts.
ALTER TABLE transfer
    DROP CONSTRAINT transfer_shape,
    ADD CONSTRAINT transfer_shape CHECK (
        source_account_id<>destination_account_id OR source_currency_id<>destination_currency_id);
