-- Copies of pipeline's applications and of the candidates' names and jobs'
-- titles they point at, each kept from its provider's topic from the earliest
-- (ADR 0036), to validate a schedule's application and to show, filter and sort
-- interviews by candidate and job. Rows are written only through `app_db::Projecting`.
CREATE TABLE interviews.application (
    id           uuid PRIMARY KEY,
    candidate_id uuid NOT NULL,
    job_id       uuid NOT NULL,
    stage        text NOT NULL
);

CREATE TABLE interviews.candidate (
    id   uuid PRIMARY KEY,
    name text NOT NULL
);

CREATE TABLE interviews.job (
    id    uuid PRIMARY KEY,
    title text NOT NULL
);
