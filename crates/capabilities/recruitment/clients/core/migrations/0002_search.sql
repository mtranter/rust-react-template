-- A copy of clients' own roots in a shape for searching them, kept from its
-- own topic from the earliest (ADR 0036). Rows are written only through
-- `app_db::Projecting`, which keeps their versions. Keep a copy like this only
-- for a read the aggregate's tables can't serve well, or point it at another
-- module's topic to search by that module's columns; otherwise delete it.
CREATE TABLE clients.client_search (
    id   uuid PRIMARY KEY,
    name text NOT NULL
);

CREATE INDEX client_search_name_idx ON clients.client_search (lower(name) text_pattern_ops, id);
