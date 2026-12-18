-- Local date of the scheduled slot, including skipped nights.
ALTER TABLE classes ADD COLUMN last_run_date TEXT;
ALTER TABLE items ADD COLUMN revision_plan_key TEXT;
ALTER TABLE jobs ADD COLUMN run_key TEXT;
CREATE INDEX jobs_by_run ON jobs(run_key, stage, id);

-- Persist the work directory and criteria snapshot before any stage starts.
-- Keep earlier directories for selective revisions and version comparison.
CREATE TABLE pipeline_runs (
    item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    version INTEGER NOT NULL CHECK(version > 0),
    prefix TEXT NOT NULL UNIQUE,
    reason TEXT NOT NULL CHECK(reason IN ('first', 'revision', 'retry')),
    criteria INTEGER NOT NULL CHECK(criteria > 0),
    PRIMARY KEY(item_id,version)
) STRICT;
