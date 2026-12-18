//! Migration table ownership (`lilith_sdk::owned::check`).

use lilith_sdk::owned::check;

const P: &str = "nocturne_guestbook_";

#[test]
fn own_objects_pass() {
    for sql in [
        "CREATE TABLE nocturne_guestbook_a (id INTEGER PRIMARY KEY, b TEXT DEFAULT 'FROM users')",
        "CREATE TABLE IF NOT EXISTS \"Nocturne_Guestbook_B\" (x); -- INSERT INTO users",
        "CREATE UNIQUE INDEX IF NOT EXISTS nocturne_guestbook_i ON nocturne_guestbook_a (b)",
        "ALTER TABLE nocturne_guestbook_a ADD COLUMN c TEXT",
        "CREATE TABLE nocturne_guestbook_c (a_id INTEGER REFERENCES nocturne_guestbook_a(id)
            ON DELETE CASCADE ON UPDATE CASCADE)",
        "INSERT INTO nocturne_guestbook_a (b) VALUES ('x') ON CONFLICT(b) DO UPDATE SET b = 'y'",
        "CREATE TRIGGER nocturne_guestbook_t AFTER UPDATE OF b ON nocturne_guestbook_a
            BEGIN UPDATE nocturne_guestbook_c SET a_id = 1 WHERE a_id = 2; END",
        "INSERT INTO nocturne_guestbook_c SELECT id FROM (SELECT id FROM nocturne_guestbook_a)",
    ] {
        assert_eq!(check(sql, P), Ok(()), "{sql}");
    }
}

#[test]
fn foreign_objects_are_refused() {
    for sql in [
        "CREATE TABLE users_extra (x)",
        "CREATE TABLE \"jobs\" (x)",
        "CREATE TABLE [audit_log2] (x)",
        "CREATE INDEX nocturne_guestbook_i ON users (email)",
        "CREATE INDEX users_i ON nocturne_guestbook_a (b)",
        "ALTER TABLE users ADD COLUMN guestbook TEXT",
        "INSERT INTO settings VALUES (1)",
        "INSERT OR REPLACE INTO settings VALUES (1)",
        "UPDATE users SET name = 'x' WHERE id = 1",
        "UPDATE OR IGNORE users SET name = 'x'",
        "DELETE FROM sessions WHERE id = 1",
        "CREATE VIEW nocturne_guestbook_v AS SELECT * FROM users",
        "CREATE TABLE nocturne_guestbook_d (u INTEGER REFERENCES users(id))",
        "CREATE TRIGGER nocturne_guestbook_t AFTER INSERT ON users BEGIN SELECT 1; END",
        "CREATE TABLE main.nocturne_guestbook_e (x)",
        "CREATE TABLE sqlite_nocturne_guestbook_x (x)",
        "CREATE TABLE nocturne_guestbookx (x)",
        "CREATE TABLE IF NOT EXISTS",
    ] {
        assert!(check(sql, P).is_err(), "accepted: {sql}");
    }
}
