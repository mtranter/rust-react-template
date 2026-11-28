-- Runs with search_path set to "jobs" (spec §6).
CREATE SCHEMA IF NOT EXISTS jobs;

-- `client_id` is a `clients` client's id, with no foreign key (ADR 0008).
CREATE TABLE jobs.job (
    id              uuid        PRIMARY KEY,
    client_id       uuid        NOT NULL,
    title           text        NOT NULL,
    description     text        NOT NULL DEFAULT '',
    required_skills text[]      NOT NULL DEFAULT '{}',
    salary_min      bigint,
    salary_max      bigint,
    location        text        NOT NULL DEFAULT '',
    workplace       text        NOT NULL,
    status          text        NOT NULL,
    created_at      timestamptz NOT NULL,
    version         bigint      NOT NULL DEFAULT 1
);

CREATE INDEX job_client_idx ON jobs.job (client_id, created_at DESC, id);
CREATE INDEX job_status_idx ON jobs.job (status, created_at DESC, id);
