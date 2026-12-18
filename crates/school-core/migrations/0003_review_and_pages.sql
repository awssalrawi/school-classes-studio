-- Rebuild the constrained table and its dependants with foreign keys enabled.
-- Renaming items also retargets the old job and feedback foreign keys.
DROP TRIGGER one_active_on_insert;
DROP TRIGGER one_active_on_update;
DROP VIEW active_items_by_class;
DROP INDEX active_items;
DROP INDEX jobs_by_item;
ALTER TABLE items RENAME TO old_items;
ALTER TABLE jobs RENAME TO old_jobs;

CREATE TABLE items (
    id INTEGER PRIMARY KEY,
    part_id INTEGER NOT NULL REFERENCES parts(id) ON DELETE CASCADE,
    ord INTEGER NOT NULL CHECK (ord >= 0),
    kind TEXT NOT NULL CHECK (kind IN ('video', 'practice', 'chapter_review')),
    title TEXT NOT NULL,
    goal TEXT NOT NULL,
    book_refs_json TEXT NOT NULL CHECK (json_type(book_refs_json) = 'array'),
    status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'active', 'done', 'failed', 'needs_review', 'in_review', 'changes_requested')),
    scheduled_for TEXT,
    started_at TEXT,
    finished_at TEXT,
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    criteria_version INTEGER CHECK (criteria_version > 0),
    outputs_json TEXT NOT NULL DEFAULT '[]' CHECK (json_type(outputs_json) = 'array'),
    error TEXT,
    current_version_id INTEGER,
    retry_priority INTEGER NOT NULL DEFAULT 0,
    UNIQUE (part_id, ord),
    FOREIGN KEY (id, current_version_id) REFERENCES item_versions(item_id, id)
        DEFERRABLE INITIALLY DEFERRED
) STRICT;

CREATE TABLE item_versions (
    id INTEGER PRIMARY KEY,
    item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    version INTEGER NOT NULL CHECK (version > 0),
    reason TEXT NOT NULL CHECK (reason IN ('first', 'revision', 'retry')),
    outputs_json TEXT NOT NULL DEFAULT '[]' CHECK (json_type(outputs_json) = 'array'),
    criteria_version INTEGER CHECK (criteria_version > 0),
    qa_json TEXT NOT NULL DEFAULT '{}' CHECK (json_type(qa_json) = 'object'),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (item_id, version),
    UNIQUE (item_id, id)
) STRICT;

INSERT INTO items (id, part_id, ord, kind, title, goal, book_refs_json, status, scheduled_for,
                   started_at, finished_at, attempts, criteria_version, outputs_json, error)
SELECT id, part_id, ord, kind, title, goal, book_refs_json,
       CASE status WHEN 'needs_review' THEN 'in_review' ELSE status END,
       scheduled_for, started_at, finished_at, attempts, criteria_version, outputs_json, error
FROM old_items;

-- Preserve published files and attach historical feedback to a first version.
INSERT INTO item_versions (item_id, version, reason, outputs_json, criteria_version, qa_json, created_at)
SELECT id, 1, 'first', outputs_json, criteria_version,
       CASE WHEN status = 'needs_review' THEN json_object('warnings', json_array(coalesce(error, 'Legacy QA flagged this item')))
            ELSE '{}' END,
       coalesce(finished_at, started_at, CURRENT_TIMESTAMP)
FROM old_items WHERE status IN ('done', 'needs_review') OR json_array_length(outputs_json) > 0
    OR EXISTS (SELECT 1 FROM feedback WHERE item_id = old_items.id);

UPDATE items SET current_version_id = (SELECT id FROM item_versions WHERE item_id = items.id);
UPDATE items SET outputs_json = '[]' WHERE status != 'done';

-- Check active items across all parts and plan versions without duplicating class_id.
CREATE INDEX active_items ON items(part_id) WHERE status = 'active';
CREATE VIEW active_items_by_class AS
    SELECT plans.class_id, items.id AS item_id
    FROM items
    JOIN parts ON parts.id = items.part_id
    JOIN chapters ON chapters.id = parts.chapter_id
    JOIN plans ON plans.id = chapters.plan_id
    WHERE items.status = 'active';

CREATE TRIGGER one_active_on_insert AFTER INSERT ON items WHEN NEW.status = 'active'
BEGIN
    SELECT RAISE(ABORT, 'class already has an active item')
    FROM active_items_by_class
    WHERE class_id = (SELECT class_id FROM active_items_by_class WHERE item_id = NEW.id)
      AND item_id != NEW.id;
END;

CREATE TRIGGER one_active_on_update AFTER UPDATE OF status, part_id ON items WHEN NEW.status = 'active'
BEGIN
    SELECT RAISE(ABORT, 'class already has an active item')
    FROM active_items_by_class
    WHERE class_id = (SELECT class_id FROM active_items_by_class WHERE item_id = NEW.id)
      AND item_id != NEW.id;
END;

CREATE TABLE jobs (
    id INTEGER PRIMARY KEY,
    item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    stage TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'active', 'done', 'failed')),
    percent INTEGER NOT NULL DEFAULT 0 CHECK (percent BETWEEN 0 AND 100),
    log_key TEXT,
    started_at TEXT,
    finished_at TEXT
) STRICT;
CREATE INDEX jobs_by_item ON jobs(item_id);

INSERT INTO jobs SELECT * FROM old_jobs;

CREATE TABLE reviews (
    id INTEGER PRIMARY KEY,
    item_version_id INTEGER NOT NULL REFERENCES item_versions(id) ON DELETE CASCADE,
    decision TEXT NOT NULL CHECK (decision IN ('approve', 'request_changes')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;
CREATE INDEX reviews_by_version ON reviews(item_version_id);

CREATE TABLE review_notes (
    id INTEGER PRIMARY KEY,
    review_id INTEGER NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    at_sec REAL CHECK (at_sec >= 0),
    section TEXT,
    apply_to_all INTEGER NOT NULL DEFAULT 0 CHECK (apply_to_all IN (0,1)),
    CHECK (at_sec IS NULL OR section IS NULL)
) STRICT;
CREATE INDEX notes_by_review ON review_notes(review_id);

CREATE TABLE criteria_proposals (
    id INTEGER PRIMARY KEY,
    review_note_id INTEGER NOT NULL REFERENCES review_notes(id) ON DELETE CASCADE,
    proposed_text TEXT NOT NULL,
    rule_id TEXT,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','accepted','rejected')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    decided_at TEXT
) STRICT;

INSERT INTO reviews (id, item_version_id, decision, created_at)
SELECT f.id, i.current_version_id, 'request_changes', f.created_at
FROM feedback f JOIN items i ON i.id = f.item_id;
INSERT INTO review_notes (id, review_id, text, apply_to_all)
SELECT id, id, text, applied_rule IS NOT NULL FROM feedback;
INSERT INTO criteria_proposals (review_note_id, proposed_text, rule_id, status, created_at, decided_at)
SELECT id, text, applied_rule, 'accepted', created_at, created_at FROM feedback WHERE applied_rule IS NOT NULL;
DROP TABLE feedback;
DROP TABLE old_jobs;
DROP TABLE old_items;

CREATE TABLE coverage (
    plan_id INTEGER NOT NULL REFERENCES plans(id) ON DELETE CASCADE,
    book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    page_start INTEGER NOT NULL CHECK (page_start > 0),
    page_end INTEGER NOT NULL CHECK (page_end >= page_start),
    heading_path TEXT NOT NULL DEFAULT '[]' CHECK (json_type(heading_path) = 'array'),
    item_ids_json TEXT NOT NULL DEFAULT '[]' CHECK (json_type(item_ids_json) = 'array'),
    skipped INTEGER NOT NULL DEFAULT 0 CHECK (skipped IN (0,1)),
    PRIMARY KEY (plan_id, book_id, page_start, page_end, heading_path, skipped)
) STRICT;

CREATE TABLE ingest_jobs (
    book_id INTEGER PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','active','done','failed')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;
INSERT INTO ingest_jobs (book_id, status)
SELECT id, CASE WHEN structure_json IS NULL THEN 'queued' ELSE 'done' END FROM books;

CREATE VIEW class_items AS
SELECT p.class_id, p.id AS plan_id, c.ord AS chapter_ord, pt.ord AS part_ord, i.*
FROM plans p JOIN chapters c ON c.plan_id = p.id
JOIN parts pt ON pt.chapter_id = c.id JOIN items i ON i.part_id = pt.id;

INSERT OR IGNORE INTO settings (key, value) VALUES ('review_backlog_limit', '5');
