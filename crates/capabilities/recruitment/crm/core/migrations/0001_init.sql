-- Runs with search_path set to "crm" (spec §6).
CREATE SCHEMA IF NOT EXISTS crm;

-- subject_id is another module's id (candidates or clients): no foreign key.
CREATE TABLE crm.activity (
    id                uuid        PRIMARY KEY,
    subject_kind      text        NOT NULL CHECK (subject_kind IN ('candidate', 'client', 'contact')),
    subject_id        uuid        NOT NULL,
    subject_client_id uuid,
    kind              text        NOT NULL CHECK (kind IN ('call', 'email', 'meeting', 'note')),
    summary           text        NOT NULL,
    body              text        NOT NULL,
    occurred_at       timestamptz NOT NULL,
    logged_by         text        NOT NULL,
    created_at        timestamptz NOT NULL,
    version           bigint      NOT NULL DEFAULT 1
);

CREATE INDEX activity_subject_idx ON crm.activity (subject_kind, subject_id, occurred_at DESC);
CREATE INDEX activity_client_idx ON crm.activity (subject_client_id, occurred_at DESC);

CREATE TABLE crm.task (
    id                uuid        PRIMARY KEY,
    title             text        NOT NULL,
    notes             text        NOT NULL,
    due_on            date        NOT NULL,
    owner             text        NOT NULL,
    subject_kind      text        CHECK (subject_kind IN ('candidate', 'client', 'contact')),
    subject_id        uuid,
    subject_client_id uuid,
    completed_at      timestamptz,
    announced_due_on  date,
    created_at        timestamptz NOT NULL,
    version           bigint      NOT NULL DEFAULT 1
);

CREATE INDEX task_owner_due_idx ON crm.task (owner, due_on) WHERE completed_at IS NULL;

CREATE TABLE crm.lead (
    id              uuid        PRIMARY KEY,
    company         text        NOT NULL,
    contact_name    text,
    contact_email   text,
    estimated_value bigint,
    owner           text        NOT NULL,
    notes           text        NOT NULL,
    stage           text        NOT NULL CHECK (stage IN ('prospect', 'contacted', 'meeting', 'proposal', 'won', 'lost')),
    client_id       uuid,
    created_at      timestamptz NOT NULL,
    version         bigint      NOT NULL DEFAULT 1
);

CREATE INDEX lead_stage_idx ON crm.lead (stage, created_at DESC);
