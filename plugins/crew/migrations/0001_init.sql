-- Crew (DD-10). Additive only. Settings are key/value rows an admin edits.
CREATE TABLE crew_config (key TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT INTO crew_config (key, value) VALUES
  ('ratio', '8'), ('junior_weight', '0'), ('min_adults', '2'),
  ('tier_adult', 'Adult'), ('tier_junior', 'Junior'),
  ('kinds', 'background:Background check,first_aid:CPR / first aid,licence:Driving licence'),
  ('required', 'background'), ('roles', 'lead,crew');

-- A member; `user` links an account when there is one. tier: adult | junior.
CREATE TABLE crew_members (
  id TEXT PRIMARY KEY, user TEXT, name TEXT NOT NULL, tier TEXT NOT NULL,
  phone TEXT NOT NULL DEFAULT '', created_ms INTEGER NOT NULL);

-- One cert per member and kind; a renewal moves `expires` (YYYY-MM-DD, last valid day
-- is the day before) and keeps the old value in crew_cert_log.
CREATE TABLE crew_certs (
  id TEXT PRIMARY KEY, member TEXT NOT NULL, kind TEXT NOT NULL, expires TEXT NOT NULL,
  updated_ms INTEGER NOT NULL);
CREATE UNIQUE INDEX crew_certs_member_kind ON crew_certs (member, kind);
CREATE TABLE crew_cert_log (
  cert TEXT NOT NULL, expires TEXT NOT NULL, at_ms INTEGER NOT NULL);

-- Crew per run with a role. Removing a row is an unassignment (logged below).
CREATE TABLE crew_assign (
  run TEXT NOT NULL, member TEXT NOT NULL, role TEXT NOT NULL, at_ms INTEGER NOT NULL,
  PRIMARY KEY (run, member));
CREATE TABLE crew_assign_log (
  run TEXT NOT NULL, member TEXT NOT NULL, role TEXT NOT NULL, action TEXT NOT NULL,
  at_ms INTEGER NOT NULL);
