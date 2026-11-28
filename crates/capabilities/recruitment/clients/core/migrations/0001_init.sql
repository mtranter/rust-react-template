-- Runs with search_path set to "clients" (spec §6).
CREATE SCHEMA IF NOT EXISTS clients;

CREATE TABLE clients.client (
    id               uuid        PRIMARY KEY,
    name             text        NOT NULL,
    industry         text,
    website          text,
    fee_basis_points integer     NOT NULL CHECK (fee_basis_points BETWEEN 0 AND 10000),
    status           text        NOT NULL CHECK (status IN ('prospect', 'active', 'dormant')),
    owner            text,
    notes            text        NOT NULL DEFAULT '',
    created_at       timestamptz NOT NULL,
    version          bigint      NOT NULL DEFAULT 1
);

-- A client's contacts: children of the client, rewritten beside its row.
CREATE TABLE clients.client_contact (
    client_id uuid    NOT NULL REFERENCES clients.client (id) ON DELETE CASCADE,
    id        uuid    NOT NULL,
    name      text    NOT NULL,
    title     text,
    email     text,
    phone     text,
    position  integer NOT NULL,
    PRIMARY KEY (client_id, id)
);
