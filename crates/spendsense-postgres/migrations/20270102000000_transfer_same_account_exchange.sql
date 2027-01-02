-- BE-10 allows exchanging currencies inside one account: the money leaves one currency position
-- and arrives in another of the same account. Only the same account with the same currency moves
-- nothing, so only that stays refused.
ALTER TABLE transfer
    DROP CONSTRAINT transfer_shape,
    ADD CONSTRAINT transfer_shape
        CHECK(source_account_id<>destination_account_id
            OR source_currency_id<>destination_currency_id);
