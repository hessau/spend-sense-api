ALTER TABLE app_user ALTER COLUMN username DROP NOT NULL;
ALTER TABLE app_user
    ADD COLUMN first_name VARCHAR(100),
    ADD COLUMN last_name VARCHAR(100),
    ADD CONSTRAINT app_user_first_name_nonblank
        CHECK (first_name IS NULL OR length(btrim(first_name)) > 0),
    ADD CONSTRAINT app_user_last_name_nonblank
        CHECK (last_name IS NULL OR length(btrim(last_name)) > 0);
