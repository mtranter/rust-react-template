-- The board shows, sorts and filters by a job's title only: its client and
-- status were copied but never read. This build stops writing them; they are
-- dropped once no build that writes them is running.
ALTER TABLE pipeline.job ALTER COLUMN client_id DROP NOT NULL, ALTER COLUMN status DROP NOT NULL;
