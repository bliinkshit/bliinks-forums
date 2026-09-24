ALTER TABLE posts ADD COLUMN quoted_post_id INTEGER REFERENCES posts(id) ON DELETE SET NULL;
CREATE INDEX idx_posts_quoted_post_id ON posts(quoted_post_id);
