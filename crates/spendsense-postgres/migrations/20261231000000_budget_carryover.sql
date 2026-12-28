-- What an earlier month keeps of an item that was carried over to a later one: the item as it was at
-- that moment. The item itself is in one month at a time, in budget_item.budget_month_id.
-- Links are not copied, because they can still be removed. A link belongs to the month the item was in
-- when it was made: compare budget_link.created_at with created_at here.
CREATE TABLE budget_item_past_month (
    budget_item_id BIGINT NOT NULL REFERENCES budget_item(id),
    budget_month_id BIGINT NOT NULL REFERENCES budget_month(id),
    name VARCHAR(100) NOT NULL,
    kind VARCHAR(7) NOT NULL,
    category_id BIGINT NOT NULL,
    currency_id BIGINT NOT NULL REFERENCES currency(id),
    expected_date DATE NOT NULL,
    amount NUMERIC(19,4) NOT NULL CHECK (amount > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (budget_item_id, budget_month_id),
    CONSTRAINT budget_item_past_month_category_kind_fkey FOREIGN KEY (category_id, kind) REFERENCES category(id, type)
);
CREATE INDEX budget_item_past_month_month_idx ON budget_item_past_month(budget_month_id);
