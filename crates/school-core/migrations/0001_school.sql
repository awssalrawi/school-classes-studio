CREATE TABLE grades (
    id INTEGER PRIMARY KEY,
    stage TEXT NOT NULL CHECK (stage IN ('intermediate', 'preparatory')),
    number INTEGER NOT NULL CHECK (number BETWEEN 1 AND 3),
    name_ar TEXT NOT NULL,
    name_en TEXT NOT NULL,
    CHECK (id = number + CASE stage WHEN 'intermediate' THEN 0 ELSE 3 END)
) STRICT;

CREATE TABLE branches (
    id INTEGER PRIMARY KEY,
    grade_id INTEGER NOT NULL REFERENCES grades(id),
    kind TEXT NOT NULL,
    UNIQUE (grade_id, kind),
    CHECK ((grade_id <= 3 AND kind = 'general')
        OR (grade_id >= 4 AND kind IN ('scientific', 'literary')))
) STRICT;

CREATE TABLE classes (
    id INTEGER PRIMARY KEY,
    branch_id INTEGER NOT NULL REFERENCES branches(id),
    subject_name_ar TEXT NOT NULL,
    subject_name_en TEXT NOT NULL,
    language TEXT NOT NULL,
    color TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'ready', 'running', 'paused', 'complete')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    started_at TEXT
) STRICT;

CREATE TABLE books (
    id INTEGER PRIMARY KEY,
    class_id INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    storage_key TEXT NOT NULL UNIQUE CHECK (storage_key LIKE 'books/%' AND storage_key NOT LIKE '%/../%'),
    pages INTEGER CHECK (pages > 0),
    uploaded_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    structure_json TEXT CHECK (json_type(structure_json) = 'array')
) STRICT;
CREATE INDEX books_by_class ON books(class_id);

CREATE TABLE plans (
    id INTEGER PRIMARY KEY,
    class_id INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    version INTEGER NOT NULL CHECK (version > 0),
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'approved')),
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    approved_at TEXT,
    UNIQUE (class_id, version)
) STRICT;

CREATE TABLE chapters (
    id INTEGER PRIMARY KEY,
    plan_id INTEGER NOT NULL REFERENCES plans(id) ON DELETE CASCADE,
    ord INTEGER NOT NULL CHECK (ord >= 0),
    title TEXT NOT NULL,
    UNIQUE (plan_id, ord)
) STRICT;

CREATE TABLE parts (
    id INTEGER PRIMARY KEY,
    chapter_id INTEGER NOT NULL REFERENCES chapters(id) ON DELETE CASCADE,
    ord INTEGER NOT NULL CHECK (ord >= 0),
    title TEXT NOT NULL,
    UNIQUE (chapter_id, ord)
) STRICT;

CREATE TABLE items (
    id INTEGER PRIMARY KEY,
    part_id INTEGER NOT NULL REFERENCES parts(id) ON DELETE CASCADE,
    ord INTEGER NOT NULL CHECK (ord >= 0),
    kind TEXT NOT NULL CHECK (kind IN ('video', 'practice')),
    title TEXT NOT NULL,
    goal TEXT NOT NULL,
    book_refs_json TEXT NOT NULL CHECK (json_type(book_refs_json) = 'array'),
    status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'active', 'done', 'failed', 'needs_review')),
    scheduled_for TEXT,
    started_at TEXT,
    finished_at TEXT,
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    criteria_version INTEGER CHECK (criteria_version > 0),
    outputs_json TEXT NOT NULL DEFAULT '[]' CHECK (json_type(outputs_json) = 'array'),
    error TEXT,
    UNIQUE (part_id, ord)
) STRICT;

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

CREATE TABLE feedback (
    id INTEGER PRIMARY KEY,
    item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    applied_rule TEXT
) STRICT;
CREATE INDEX feedback_by_item ON feedback(item_id);

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;
