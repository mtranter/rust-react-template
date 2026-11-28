-- A copy of clients' names, kept from the clients module's topic from the earliest
-- (ADR 0036), to show and sort jobs by their client's name. Rows are written
-- only through `app_db::Projecting`.
CREATE TABLE jobs.client (
    id   uuid PRIMARY KEY,
    name text NOT NULL
);
