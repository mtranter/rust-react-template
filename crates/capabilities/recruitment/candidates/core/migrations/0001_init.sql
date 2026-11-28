-- Runs with search_path set to "candidates" (spec §6).
CREATE SCHEMA IF NOT EXISTS candidates;

-- The enums are text checked by the domain, so a new value needs no migration.
CREATE TABLE candidates.candidate (
    id                 uuid        PRIMARY KEY,
    name               text        NOT NULL,
    email              text,
    skills             text[]      NOT NULL DEFAULT '{}',
    seniority          text        NOT NULL,
    location           text        NOT NULL DEFAULT '',
    remote_preference  text        NOT NULL,
    salary_expectation bigint,
    status             text        NOT NULL,
    notes              text        NOT NULL DEFAULT '',
    created_at         timestamptz NOT NULL,
    version            bigint      NOT NULL DEFAULT 1
);

CREATE INDEX candidate_status_idx ON candidates.candidate (status, created_at DESC, id);
CREATE INDEX candidate_skills_idx ON candidates.candidate USING gin (skills);
