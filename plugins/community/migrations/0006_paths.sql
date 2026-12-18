-- Community v6 (W4-04 comment tree). Additive only: one new column, one new index and a
-- backfill of the new column (no row is removed or replaced).
-- path = the ancestor ids root-first joined by '/', ending with the comment's own id, so
-- a subtree is a path prefix and ORDER BY path walks the tree depth-first.
ALTER TABLE community_comments ADD COLUMN path TEXT;
CREATE INDEX IF NOT EXISTS community_comments_path ON community_comments (node_id, path);
WITH RECURSIVE community_walk (id, p) AS (
    SELECT id, id FROM community_comments WHERE parent_id IS NULL
    UNION ALL
    SELECT k.id, community_walk.p || '/' || k.id FROM community_comments k
      JOIN community_walk ON k.parent_id = community_walk.id
)
UPDATE community_comments
   SET path = (SELECT p FROM community_walk WHERE community_walk.id = community_comments.id)
WHERE path IS NULL;
