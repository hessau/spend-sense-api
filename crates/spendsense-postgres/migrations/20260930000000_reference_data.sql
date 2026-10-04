CREATE TABLE currency (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name VARCHAR(100) NOT NULL CHECK (length(btrim(name)) > 0),
    code VARCHAR(10) NOT NULL UNIQUE CHECK (code ~ '^[A-Z]{3}$'),
    decimal_places SMALLINT NOT NULL DEFAULT 2 CHECK (decimal_places BETWEEN 0 AND 4),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ
);

INSERT INTO currency (name, code, decimal_places) VALUES
    ('Euro', 'EUR', 2),
    ('Mexican Peso', 'MXN', 2),
    ('US Dollar', 'USD', 2);

CREATE TABLE account_category (
    code VARCHAR(13) PRIMARY KEY
);
INSERT INTO account_category (code) VALUES ('transactional'), ('savings');

CREATE TABLE account_type (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name VARCHAR(100) NOT NULL CHECK (length(btrim(name)) > 0),
    category VARCHAR(13) NOT NULL REFERENCES account_category(code),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    CONSTRAINT account_type_category_name_unique UNIQUE (category, name)
);
INSERT INTO account_type (name, category) VALUES
    ('Savings', 'savings'),
    ('Transactional', 'transactional');
