-- The day of the month an item repeats on. Empty means that it does not repeat. It can differ from
-- the day in expected_date: an item for day 31 is expected on the last day of a shorter month.
ALTER TABLE budget_item ADD COLUMN repeat_day SMALLINT
    CONSTRAINT budget_item_repeat_day_check CHECK (repeat_day BETWEEN 1 AND 31);
