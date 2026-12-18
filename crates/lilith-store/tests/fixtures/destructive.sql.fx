DROP TABLE nocturne_posts;
@@
drop index nocturne_idx
@@
Drop View nocturne_v
@@
dRoP /* odd */ TRIGGER nocturne_t
@@
TRUNCATE nocturne_posts
@@
truncate table nocturne_posts -- comment after
@@
DELETE FROM nocturne_posts;
@@
delete from nocturne_posts -- where id = 1
@@
DELETE FROM nocturne_posts /* WHERE id = 1 */;
@@
CREATE TABLE ok (id INTEGER); DELETE FROM nocturne_posts; SELECT 1 WHERE 1
@@
ALTER TABLE nocturne_posts DROP COLUMN title
@@
alter /* x */ table nocturne_posts
  drop -- y
  title
@@
ALTER TABLE nocturne_posts RENAME TO nocturne_old
@@
alter table nocturne_posts rename column title to name
@@
attach 'other' as o
@@
PRAGMA foreign_keys = 0
