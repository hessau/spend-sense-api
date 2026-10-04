CREATE TABLE category_type (code VARCHAR(7) PRIMARY KEY);
INSERT INTO category_type (code) VALUES ('income'), ('expense');
CREATE TABLE category_status (code VARCHAR(8) PRIMARY KEY);
INSERT INTO category_status (code) VALUES ('active'), ('inactive');
CREATE TABLE category (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT REFERENCES app_user(id),
    name VARCHAR(100) NOT NULL CHECK (length(btrim(name)) > 0),
    type VARCHAR(7) NOT NULL REFERENCES category_type(code),
    status VARCHAR(8) NOT NULL DEFAULT 'active' REFERENCES category_status(code),
    is_system BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    CONSTRAINT category_owner_origin CHECK (is_system = (user_id IS NULL))
);
CREATE INDEX category_user_id_idx ON category(user_id);
CREATE UNIQUE INDEX category_user_active_name_unique
    ON category(user_id, type, lower(btrim(name)))
    WHERE NOT is_system AND status = 'active' AND deleted_at IS NULL;
CREATE UNIQUE INDEX category_system_active_name_unique
    ON category(type, lower(btrim(name)))
    WHERE is_system AND status = 'active' AND deleted_at IS NULL;
INSERT INTO category (name, type, is_system) VALUES
    ('Salary', 'income', true), ('Freelance', 'income', true),
    ('Investments', 'income', true), ('Other income', 'income', true),
    ('Housing', 'expense', true), ('Food', 'expense', true),
    ('Transportation', 'expense', true), ('Utilities', 'expense', true),
    ('Healthcare', 'expense', true), ('Entertainment', 'expense', true),
    ('Other expense', 'expense', true);
