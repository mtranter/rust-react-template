-- Runs with search_path set to "interviews" (spec §6).
CREATE SCHEMA IF NOT EXISTS interviews;

-- application_id is pipeline's, a plain uuid with no foreign key (ADR 0008).
CREATE TABLE interviews.interview (
    id               uuid        PRIMARY KEY,
    application_id   uuid        NOT NULL,
    kind             text        NOT NULL,
    scheduled_at     timestamptz NOT NULL,
    duration_minutes integer     NOT NULL,
    interviewers     text[]      NOT NULL DEFAULT '{}',
    location         text        NOT NULL DEFAULT '',
    status           text        NOT NULL,
    outcome          text,
    feedback         text        NOT NULL DEFAULT '',
    created_at       timestamptz NOT NULL,
    version          bigint      NOT NULL DEFAULT 1
);

CREATE INDEX interview_application_idx ON interviews.interview (application_id, scheduled_at);
CREATE INDEX interview_scheduled_at_idx ON interviews.interview (scheduled_at, id);
