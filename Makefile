TEST_DATABASE_URL ?= postgres://spendsense:spendsense@127.0.0.1:5432/spendsense_test

.PHONY: db-up db-test-up test

db-up:
	docker compose up -d --wait postgres

db-test-up: db-up
	@if ! docker compose exec -T postgres psql -U spendsense -d postgres -tAc "SELECT 1 FROM pg_database WHERE datname = 'spendsense_test'" | grep -q 1; then \
		docker compose exec -T postgres psql -U spendsense -d postgres -c "CREATE DATABASE spendsense_test"; \
	fi

test: db-test-up
	@if [ -f .env ]; then set -a; . ./.env; set +a; fi; DATABASE_URL="$${TEST_DATABASE_URL:-$(TEST_DATABASE_URL)}" cargo test --workspace --locked $(TEST_ARGS)

# Only the tests that need the database. verify-full uses this.
.PHONY: test-db
test-db: TEST_ARGS := --test '*'
test-db: test
