CREATE TABLE titles (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT    NOT NULL UNIQUE,
    kind        TEXT    NOT NULL CHECK (kind IN ('post_count', 'role', 'custom')),
    min_posts   INTEGER,
    role_id     INTEGER,
    priority    INTEGER NOT NULL DEFAULT 0
);

INSERT INTO titles (name, kind, min_posts, role_id, priority) VALUES
    ('Newbie',        'post_count', 0,   NULL, 10),
    ('Member',        'post_count', 25,  NULL, 20),
    ('Regular',       'post_count', 100, NULL, 30),
    ('Veteran',       'post_count', 500, NULL, 40),
    ('Administrator', 'role',       NULL, 2,   100);

ALTER TABLE users ADD COLUMN title_id INTEGER REFERENCES titles(id);
