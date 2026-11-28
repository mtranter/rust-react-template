-- Runs with search_path set to "pipeline" (spec §6).
CREATE SCHEMA IF NOT EXISTS pipeline;

-- candidate_id and job_id are the candidates and jobs modules' ids: plain
-- uuids, no foreign keys across modules.
CREATE TABLE pipeline.application (
    id               uuid        PRIMARY KEY,
    candidate_id     uuid        NOT NULL,
    job_id           uuid        NOT NULL,
    stage            text        NOT NULL,
    salary           bigint,
    created_at       timestamptz NOT NULL,
    stage_changed_at timestamptz NOT NULL,
    version          bigint      NOT NULL DEFAULT 1,
    CONSTRAINT application_candidate_job_key UNIQUE (candidate_id, job_id)
);

CREATE INDEX application_job_idx ON pipeline.application (job_id);

-- Copies of candidates' and jobs' columns the board shows, filters and sorts
-- by, kept from their topics from the earliest (ADR 0036). Written only
-- through `app_db::Projecting`.
CREATE TABLE pipeline.candidate (
    id   uuid PRIMARY KEY,
    name text NOT NULL
);

CREATE TABLE pipeline.job (
    id        uuid PRIMARY KEY,
    client_id uuid NOT NULL,
    title     text NOT NULL,
    status    text NOT NULL
);
