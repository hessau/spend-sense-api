-- How much of a transaction belongs to a planned item. The database keeps data integrity only: the
-- rules live in spendsense-domain, and the application checks owners, types, currencies and totals.
CREATE TABLE budget_link (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    transaction_id BIGINT NOT NULL REFERENCES financial_transaction(id),
    budget_item_id BIGINT NOT NULL REFERENCES budget_item(id),
    amount NUMERIC(19,4) NOT NULL CHECK (amount > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Removed links stay, so removing one again can succeed. They count nowhere.
    removed_at TIMESTAMPTZ
);
CREATE UNIQUE INDEX budget_link_transaction_item_unique
    ON budget_link(transaction_id, budget_item_id) WHERE removed_at IS NULL;
CREATE INDEX budget_link_item_idx ON budget_link(budget_item_id);
