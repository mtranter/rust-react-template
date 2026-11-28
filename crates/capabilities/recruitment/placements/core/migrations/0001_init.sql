-- Runs with search_path set to "placements" (spec §6).
CREATE SCHEMA IF NOT EXISTS placements;

-- The ids are other modules' (pipeline's application, candidates', jobs',
-- clients'), with no foreign keys (ADR 0008). One placement per application,
-- so a redelivered `stage_changed` makes none twice.
CREATE TABLE placements.placement (
    id               uuid        PRIMARY KEY,
    application_id   uuid        NOT NULL CONSTRAINT placement_application_key UNIQUE,
    candidate_id     uuid        NOT NULL,
    job_id           uuid        NOT NULL,
    client_id        uuid        NOT NULL,
    salary           bigint      NOT NULL,
    fee_basis_points integer     NOT NULL,
    placed_on        date        NOT NULL,
    start_date       date,
    guarantee_days   integer     NOT NULL,
    status           text        NOT NULL,
    created_at       timestamptz NOT NULL,
    version          bigint      NOT NULL DEFAULT 1
);

CREATE INDEX placement_placed_on_idx ON placements.placement (placed_on DESC, id);
CREATE INDEX placement_client_idx ON placements.placement (client_id, placed_on DESC);

-- Copies of the other modules' roots a placement is made from and shown with,
-- kept from their topics from the earliest (ADR 0036). Rows are written only
-- through `app_db::Projecting`.
CREATE TABLE placements.candidate (
    id   uuid PRIMARY KEY,
    name text NOT NULL
);

CREATE TABLE placements.job (
    id        uuid PRIMARY KEY,
    client_id uuid NOT NULL,
    title     text NOT NULL
);

CREATE TABLE placements.client (
    id               uuid    PRIMARY KEY,
    name             text    NOT NULL,
    fee_basis_points integer NOT NULL
);
