-- crm's copy of who its records can be about: candidates, clients and
-- clients' contacts, kept from the candidates' and clients' topics from the
-- earliest (ADR 0036), for their names beside a record and to find one by
-- name. Written only through `app_db::Projecting`.
CREATE TABLE crm.candidate (
    id   uuid PRIMARY KEY,
    name text NOT NULL
);

CREATE INDEX candidate_name_idx ON crm.candidate (lower(name) text_pattern_ops, id);

-- One row per client and per contact; a contact's row names its client.
CREATE TABLE crm.client (
    id   uuid PRIMARY KEY,
    name text NOT NULL
);

CREATE TABLE crm.contact (
    id        uuid PRIMARY KEY,
    client_id uuid NOT NULL,
    name      text NOT NULL,
    title     text
);

CREATE INDEX client_name_idx ON crm.client (lower(name) text_pattern_ops, id);
CREATE INDEX contact_name_idx ON crm.contact (lower(name) text_pattern_ops, id);
CREATE INDEX contact_client_idx ON crm.contact (client_id);
