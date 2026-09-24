-- add and configure default RBAC

CREATE TABLE roles (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT ''
);

CREATE TABLE permissions (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    scope         TEXT NOT NULL,
    resource_type TEXT NOT NULL,
    description   TEXT NOT NULL DEFAULT '',
    UNIQUE (scope, resource_type)
);

CREATE TABLE role_permissions (
    role_id       INTEGER NOT NULL REFERENCES roles(id)       ON DELETE CASCADE,
    permission_id INTEGER NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

CREATE TABLE resource_overrides (
    resource_type TEXT    NOT NULL,
    resource_id   INTEGER NOT NULL,
    permission_id INTEGER NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    role_id       INTEGER NOT NULL REFERENCES roles(id)       ON DELETE CASCADE,
    granted       INTEGER NOT NULL CHECK (granted IN (0, 1)),
    PRIMARY KEY (resource_type, resource_id, permission_id, role_id)
);

CREATE INDEX idx_resource_overrides_lookup
    ON resource_overrides (resource_type, resource_id);

ALTER TABLE users ADD COLUMN role_id INTEGER REFERENCES roles(id);

INSERT INTO roles (id, name, description) VALUES
    (1, 'user',  'Standard forum member'),
    (2, 'admin', 'Forum administrator');

INSERT INTO permissions (id, scope, resource_type, description) VALUES
    (1, 'read',   'category', 'View a category and its thread list'),
    (2, 'post',   'category', 'Create a new thread in a category'),
    (3, 'read',   'post',     'View a thread and its replies'),
    (4, 'reply',  'post',     'Post a reply in a thread'),
    (5, 'lock',   'post',     'Lock or unlock a thread'),
    (6, 'delete', 'post',     'Soft-delete any post');

-- user role: read categories, post threads, read posts, reply
INSERT INTO role_permissions (role_id, permission_id) VALUES
    (1, 1),  -- user  : category:read
    (1, 2),  -- user  : category:post
    (1, 3),  -- user  : post:read
    (1, 4);  -- user  : post:reply

-- admin role: everything
INSERT INTO role_permissions (role_id, permission_id) VALUES
    (2, 1),  -- admin : category:read
    (2, 2),  -- admin : category:post
    (2, 3),  -- admin : post:read
    (2, 4),  -- admin : post:reply
    (2, 5),  -- admin : post:lock
    (2, 6);  -- admin : post:delete

UPDATE users SET role_id = 1 WHERE role_id IS NULL;

ALTER TABLE posts ADD COLUMN is_locked INTEGER NOT NULL DEFAULT 0;