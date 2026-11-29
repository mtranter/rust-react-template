-- Scheduling asks pipeline whether an application is still open, so the copy
-- keeps only what lists filter and sort by. The stage is dropped once no
-- running build writes it.
ALTER TABLE interviews.application ALTER COLUMN stage DROP NOT NULL;
