-- The user said that nothing more will be paid or received for the item, although less than planned was.
ALTER TABLE budget_link ADD COLUMN final_payment BOOLEAN NOT NULL DEFAULT false;
