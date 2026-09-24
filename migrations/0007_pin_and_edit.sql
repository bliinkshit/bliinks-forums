-- Add pinning support to posts
ALTER TABLE posts ADD COLUMN is_pinned INTEGER NOT NULL DEFAULT 0;

-- Add the "edit" permission scope for both resource types.
INSERT INTO permissions (scope, resource_type) VALUES ('edit', 'category');
INSERT INTO permissions (scope, resource_type) VALUES ('edit', 'post');

-- Grant edit to the user role (1) at the category level by default.
INSERT INTO role_permissions (role_id, permission_id)
    SELECT 1, id FROM permissions WHERE scope = 'edit' AND resource_type = 'category';
