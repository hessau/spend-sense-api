CREATE TABLE account_status (code VARCHAR(8) PRIMARY KEY);
INSERT INTO account_status(code) VALUES ('active'), ('inactive'), ('closed');
CREATE TABLE account (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name VARCHAR(150) NOT NULL CHECK (length(btrim(name)) > 0),
    alias VARCHAR(50),
    account_type_id BIGINT NOT NULL REFERENCES account_type(id),
    person_id BIGINT NOT NULL REFERENCES person(id),
    status VARCHAR(8) NOT NULL DEFAULT 'active' REFERENCES account_status(code),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ
);
CREATE INDEX account_person_id_idx ON account(person_id);
CREATE INDEX account_account_type_id_idx ON account(account_type_id);
