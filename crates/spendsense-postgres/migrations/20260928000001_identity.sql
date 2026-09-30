CREATE TABLE app_user (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    email VARCHAR(255) NOT NULL,
    username VARCHAR(30) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    CONSTRAINT app_user_username_not_email CHECK (lower(username) <> lower(email))
);

CREATE UNIQUE INDEX app_user_email_unique ON app_user (lower(email));
CREATE UNIQUE INDEX app_user_username_unique ON app_user (lower(username));

CREATE TABLE user_identity (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    issuer TEXT NOT NULL,
    subject VARCHAR(255) NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT user_identity_issuer_subject_unique UNIQUE (issuer, subject)
);
CREATE INDEX user_identity_user_id_idx ON user_identity(user_id);
