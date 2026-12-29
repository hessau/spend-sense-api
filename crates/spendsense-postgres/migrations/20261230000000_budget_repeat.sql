-- What repeats, and when. Starting a month adds the items of every template that falls in it.
CREATE TABLE budget_template (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    kind VARCHAR(7) NOT NULL,
    category_id BIGINT NOT NULL,
    currency_id BIGINT NOT NULL REFERENCES currency(id),
    name VARCHAR(100) NOT NULL CHECK (length(btrim(name)) > 0),
    amount NUMERIC(19,4) NOT NULL CHECK (amount > 0),
    every VARCHAR(10) NOT NULL,
    -- The last day of a shorter month stands for a day that it does not have.
    day SMALLINT NOT NULL CHECK (day BETWEEN 1 AND 31),
    second_day SMALLINT CHECK (second_day BETWEEN 1 AND 31),
    month SMALLINT CHECK (month BETWEEN 1 AND 12),
    version BIGINT NOT NULL DEFAULT 1 CHECK (version > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Stopped templates stay, because items point at them.
    removed_at TIMESTAMPTZ,
    CONSTRAINT budget_template_rhythm_check CHECK (
        CASE every
            WHEN 'month' THEN second_day IS NULL AND month IS NULL
            WHEN 'half_month' THEN second_day IS NOT NULL AND month IS NULL
            WHEN 'year' THEN second_day IS NULL AND month IS NOT NULL
            ELSE false
        END),
    CONSTRAINT budget_template_category_kind_fkey FOREIGN KEY (category_id, kind) REFERENCES category(id, type)
);
CREATE INDEX budget_template_user_idx ON budget_template(user_id);
CREATE INDEX budget_template_category_idx ON budget_template(category_id);

-- The template an item came from. Empty for an item that does not repeat.
ALTER TABLE budget_item ADD COLUMN template_id BIGINT REFERENCES budget_template(id);
CREATE INDEX budget_item_template_idx ON budget_item(template_id);
