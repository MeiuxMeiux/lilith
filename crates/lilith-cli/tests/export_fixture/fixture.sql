-- DS-58 Nocturne fixture for `lilith export support`. NEW = 2026-05-28, OLD = 2020-09-13.
-- Every personal value here (reporter, emails, IPs, user agent, page URL, member ids,
-- bodies, internal notes, shots) must stay out of the export.
INSERT INTO tickets_tickets (id, number, title, body, kind, status, hidden, reporter_kind,
  reporter, page_url, user_agent, created_at, updated_at) VALUES
 ('t1', 1, 'Player stalls on track 3', 'mail fan@nocturne.example from 203.0.113.9', 'bug',
  'resolved', 0, 'user', 'nocturne-fan-1', 'https://nocturne.example/mixes', 'Mozilla/5.0',
  1780000000000, 1780000900000),
 ('t2', 2, 'Reach me at fan@nocturne.example or 198.51.100.7', 'please', 'idea', 'new', 0,
  'anon', 'anonhash-nocturne', NULL, 'Mozilla/5.0', 1780000100000, 1780000100000),
 ('t3', 3, 'spam spam', 'buy now', 'question', 'wontfix', 1, 'anon', 'anonhash-spam', NULL,
  '', 1780000200000, 1780000200000),
 ('t4', 4, 'Old question', 'how?', 'question', 'triaged', 0, 'user', 'nocturne-fan-2', NULL,
  '', 1600000000000, 1600000000000);
INSERT INTO tickets_comments (id, ticket_id, author, body, internal, created_at) VALUES
 ('c1', 't1', 'nocturne-fan-1', 'still broken', 0, 1780000300000),
 ('c2', 't1', 'nocturne-staff', 'secret internal note', 1, 1780000400000),
 ('c3', 't1', 'nocturne-staff', 'Fixed in 1.2.0', 0, 1780000500000),
 ('c4', 't1', 'nocturne-staff', 'Ping us again if needed', 0, 1780000600000);
INSERT INTO tickets_events (ticket_id, kind, detail, actor, at) VALUES
 ('t1', 'status', 'new->triaged', 'nocturne-staff', 1780000450000),
 ('t1', 'status', 'triaged->resolved', 'nocturne-staff', 1780000700000);
INSERT INTO tickets_attachments (id, ticket_id, media_key, mime, width, height, bytes,
  created_at) VALUES ('a1', 't1', 'shotkey-nocturne', 'image/png', 10, 10, 99, 1780000000000);
INSERT INTO tickets_anchors (ticket_id, x_pct, y_pct, selector, viewport, skin, created_at)
  VALUES ('t1', 10, 20, 'main > p', '390x844', 'base', 1780000000000);
INSERT INTO roadmap_requests (id, title, body, member_id, created_at) VALUES
 ('r1', 'Dark mode', 'from member@nocturne.example', 'nocturne-member-1', 1780000000000);
INSERT INTO roadmap_items (id, source, source_key, title, status, visibility, updated_at) VALUES
 ('i1', 'request', 'r1', 'Dark mode', 'next', 'public', 1780000000000),
 ('i2', 'card', 'C-9', 'Offline mixes', 'later', 'private', 1780000050000);
INSERT INTO roadmap_votes (item_id, member_id, created_at) VALUES
 ('i1', 'nocturne-member-1', 1780000000000), ('i1', 'nocturne-member-2', 1780000000000);
INSERT INTO changelog_releases (version, sort_key, date, published_at, updated_at) VALUES
 ('1.2.0', '0001.0002.0000', '2026-05-28', 1780000000000, 1780000000000),
 ('unreleased', 'zzzz', '', NULL, 1780000000000);
INSERT INTO changelog_entries (id, release, kind, scope, text, cards, seq, superseded,
  updated_at) VALUES
 ('e1', '1.2.0', 'feat', 'player', 'Faster player
Loads in half the time', 'C-1', 1, 0, 1780000000000),
 ('e2', '1.2.0', 'fix', '', 'gone', '', 2, 1, 1780000000000),
 ('e3', '1.2.0', 'fix', '', 'hidden one', '', 3, 0, 1780000000000),
 ('e4', '1.2.0', 'fix', '', 'raw text', '', 4, 0, 1780000000000),
 ('e5', 'unreleased', 'feat', '', 'draft only', '', 1, 0, 1780000000000);
INSERT INTO changelog_overrides (entry_id, text, hidden, updated_at) VALUES
 ('e3', NULL, 1, 1780000000000), ('e4', 'Edited text', 0, 1780000000000);
