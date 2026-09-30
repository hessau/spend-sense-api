CREATE TABLE person_status (
    code VARCHAR(8) PRIMARY KEY
);
INSERT INTO person_status (code) VALUES ('active'), ('inactive');

CREATE TABLE person (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    first_name VARCHAR(100) NOT NULL CHECK (length(btrim(first_name)) > 0),
    last_name VARCHAR(100) NOT NULL CHECK (length(btrim(last_name)) > 0),
    is_self BOOLEAN NOT NULL DEFAULT false,
    status VARCHAR(8) NOT NULL DEFAULT 'active' REFERENCES person_status(code),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ
);
CREATE INDEX person_user_id_idx ON person(user_id);
CREATE UNIQUE INDEX person_one_self_per_user
    ON person(user_id) WHERE is_self AND deleted_at IS NULL;
