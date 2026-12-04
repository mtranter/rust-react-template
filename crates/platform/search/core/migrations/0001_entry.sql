-- Runs with search_path set to "search" (ADR 0021).

-- In `public`, where every module's queries find their types and operators. A
-- database provisioned without a superuser has them created beforehand.
CREATE EXTENSION IF NOT EXISTS pg_trgm SCHEMA public;
CREATE EXTENSION IF NOT EXISTS vector SCHEMA public;

-- One row per record worth jumping to (ADR 0058), as its Module's
-- `SearchMapper` maps its topic's entity, kept from the earliest each holds.
-- Rows are written only by `app_db::Projection`, which keeps their versions.
CREATE TABLE search.entry (
    -- The topic's key: a root's id.
    id             text        PRIMARY KEY,
    concept        text        NOT NULL,
    title          text        NOT NULL,
    subtitle       text,
    keywords       text        NOT NULL,
    -- Other entries' ids whose titles also find this one, and those titles, kept
    -- current as they change: a note's author's name finds the note.
    related        text[]      NOT NULL,
    related_titles text        NOT NULL DEFAULT '',
    -- Who may see it: whoever may perform `scope_action` on `scope_resource`
    -- with these attributes (each text, or JSON null), as the owning Module's
    -- policies decide.
    scope_resource text        NOT NULL,
    scope_action   text        NOT NULL,
    scope_attrs    jsonb       NOT NULL,
    app            text        NOT NULL,
    route          text        NOT NULL,
    updated_at     timestamptz NOT NULL,
    document       text        GENERATED ALWAYS AS (
        lower(title || ' ' || coalesce(subtitle, '') || ' ' || keywords || ' ' || related_titles)
    ) STORED,
    words          tsvector    GENERATED ALWAYS AS (
        to_tsvector('english'::regconfig,
            title || ' ' || coalesce(subtitle, '') || ' ' || keywords || ' ' || related_titles)
    ) STORED,
    -- The worker embeds `document` (`app-embedder`) whenever its hash differs
    -- from the one embedded, or the model has changed.
    text_hash      text        GENERATED ALWAYS AS (md5(
        lower(title || ' ' || coalesce(subtitle, '') || ' ' || keywords || ' ' || related_titles)
    )) STORED,
    embedding      public.vector(384),
    model          text,
    embedded_hash  text
);

CREATE INDEX entry_document_trgm_idx ON search.entry USING gin (document public.gin_trgm_ops);
-- Exact and prefix matches on the title, which rank first.
CREATE INDEX entry_title_prefix_idx ON search.entry (lower(title) text_pattern_ops);
CREATE INDEX entry_words_idx ON search.entry USING gin (words);
CREATE INDEX entry_embedding_idx ON search.entry USING hnsw (embedding public.vector_cosine_ops);
CREATE INDEX entry_related_idx ON search.entry USING gin (related);
CREATE INDEX entry_unembedded_idx ON search.entry (id)
    WHERE embedded_hash IS NULL OR embedded_hash <> text_hash;

-- The Apps the org hides (ADR 0052), from the ui-settings Module's app visibility Topic:
-- their entries are found by no one.
CREATE TABLE search.hidden_apps (
    key    text   PRIMARY KEY,
    hidden text[] NOT NULL
);
