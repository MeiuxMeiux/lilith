CREATE TABLE nocturne_posts (id INTEGER PRIMARY KEY, title TEXT NOT NULL);
@@
INSERT INTO nocturne_posts (title) VALUES ('drop table; truncate');
@@
CREATE TABLE c (id INTEGER, p INTEGER REFERENCES nocturne_posts ON DELETE CASCADE)
@@
ALTER TABLE nocturne_posts ADD COLUMN body TEXT -- drop later? never
@@
DELETE FROM nocturne_posts WHERE title = ''
@@
CREATE INDEX nocturne_idx ON nocturne_posts (title) /* rename */
