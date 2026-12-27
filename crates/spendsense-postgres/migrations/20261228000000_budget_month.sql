-- Storage for one month's budget. The database keeps data integrity only: the rules live in
-- spendsense-domain, and the application checks who owns what and which accounts can have a role.

-- Decides which day and month it is for the user. Empty until they set up budgets.
ALTER TABLE app_user ADD COLUMN reporting_timezone TEXT
    CONSTRAINT app_user_reporting_timezone_check CHECK (length(btrim(reporting_timezone)) > 0);

CREATE TABLE budget_month (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    -- The first day stands for the whole month.
    month DATE NOT NULL CONSTRAINT budget_month_first_day CHECK (extract(day FROM month) = 1),
    version BIGINT NOT NULL DEFAULT 1 CHECK (version > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT budget_month_user_month_unique UNIQUE (user_id, month)
);

-- An account with no row here has no role yet for that month.
CREATE TABLE budget_account_role (
    budget_month_id BIGINT NOT NULL REFERENCES budget_month(id),
    account_id BIGINT NOT NULL REFERENCES account(id),
    role VARCHAR(9) NOT NULL
        CONSTRAINT budget_account_role_check CHECK (role IN ('available', 'reserve', 'excluded')),
    PRIMARY KEY (budget_month_id, account_id)
);
CREATE INDEX budget_account_role_account_idx ON budget_account_role(account_id);

-- Lets an item point at a category of its own kind. A category that has items cannot change type.
ALTER TABLE category ADD CONSTRAINT category_id_type_unique UNIQUE (id, type);

CREATE TABLE budget_item (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    budget_month_id BIGINT NOT NULL REFERENCES budget_month(id),
    kind VARCHAR(7) NOT NULL,
    category_id BIGINT NOT NULL,
    currency_id BIGINT NOT NULL REFERENCES currency(id),
    name VARCHAR(100) NOT NULL CHECK (length(btrim(name)) > 0),
    amount NUMERIC(19,4) NOT NULL CHECK (amount > 0),
    expected_date DATE NOT NULL,
    included BOOLEAN NOT NULL DEFAULT true,
    version BIGINT NOT NULL DEFAULT 1 CHECK (version > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Removed items stay, so links from later slices keep their history.
    removed_at TIMESTAMPTZ,
    CONSTRAINT budget_item_category_kind_fkey FOREIGN KEY (category_id, kind) REFERENCES category(id, type)
);
CREATE INDEX budget_item_month_idx ON budget_item(budget_month_id);
CREATE INDEX budget_item_category_idx ON budget_item(category_id);

-- The first answer to each create request, so sending it again cannot create anything twice.
CREATE TABLE budget_create_receipt (
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    operation VARCHAR(32) NOT NULL CHECK (length(btrim(operation)) > 0),
    key VARCHAR(128) NOT NULL CHECK (key ~ '^[A-Za-z0-9_.:-]+$'),
    request JSONB NOT NULL,
    response JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, operation, key)
);
