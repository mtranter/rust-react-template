-- A placement's job title is shown, never sorted or filtered by: a list takes
-- it from `jobs` for its page, so the copy of jobs is retired. Its table is
-- dropped in a later migration, once no running build serves it.
SELECT messaging.retire('placements.copy_jobs');

-- A placement takes its fee rate from `clients` when it is made: the copy keeps
-- only the name lists sort by. Dropped later, once no build writes it.
ALTER TABLE placements.client ALTER COLUMN fee_basis_points DROP NOT NULL;
