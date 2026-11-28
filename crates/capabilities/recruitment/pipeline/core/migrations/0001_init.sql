-- Runs with search_path set to "pipeline" (spec §6).
CREATE SCHEMA IF NOT EXISTS pipeline;

CREATE TABLE pipeline.application (
    id         uuid        PRIMARY KEY,
    name       text        NOT NULL,
    created_at timestamptz NOT NULL,
    version    bigint      NOT NULL DEFAULT 1
);
