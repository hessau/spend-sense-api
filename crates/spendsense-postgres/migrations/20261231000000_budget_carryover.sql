-- What an earlier month keeps of an item that was carried over to a later one: the item as it was at
-- that moment. The item itself is in one month at a time, in budget_item.budget_month_id.
CREATE TABLE budget_item_past_month (
    budget_item_id BIGINT NOT NULL REFERENCES budget_item(id),
    budget_month_id BIGINT NOT NULL REFERENCES budget_month(id),
    expected_date DATE NOT NULL,
    amount NUMERIC(19,4) NOT NULL CHECK (amount > 0),
    -- Less than the planned amount, because only an unfinished item is carried over.
    linked_amount NUMERIC(19,4) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (budget_item_id, budget_month_id),
    CONSTRAINT budget_item_past_month_linked_check CHECK (linked_amount >= 0 AND linked_amount < amount)
);
CREATE INDEX budget_item_past_month_month_idx ON budget_item_past_month(budget_month_id);
