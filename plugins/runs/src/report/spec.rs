//! Report SQL (DD-13): columns and one query per kind. Every query opens with the window CTE
//! `w(f, t, now)` bound to ?1..?3 so all kinds take the same parameters.

use super::CREDITS;

const W: &str = "WITH w(f, t, now) AS (SELECT ?1, ?2, ?3)";
const IN_W: &str = "i.starts_ms >= w.f AND i.starts_ms < w.t";
const LIVE: &str = "('held','pending_checks','confirmed')";

pub(super) fn spec(kind: &str) -> Option<(Vec<&'static str>, String)> {
    fn c(s: &'static str) -> Vec<&'static str> {
        s.split(',').map(str::trim).collect()
    }
    let (cols, body) = match kind {
        "runs" => (c("run, day, cancelled, held, pending, confirmed, cancelled_seats, rain_checked, waiting, booked_cents, paid_cents"),
            format!("SELECT i.id, i.day, i.cancelled,
              COUNT(CASE WHEN s.state = 'held' AND s.hold_until > w.now THEN 1 END),
              COUNT(CASE WHEN s.state = 'pending_checks' THEN 1 END), COUNT(CASE WHEN s.state = 'confirmed' THEN 1 END),
              COUNT(CASE WHEN s.state = 'cancelled' THEN 1 END), COUNT(CASE WHEN s.state = 'rain_checked' THEN 1 END),
              (SELECT COUNT(*) FROM runs_waitlist x WHERE x.run_id = i.id AND x.state IN ('waiting','offered')),
              COALESCE(SUM(CASE WHEN s.state IN ('pending_checks','confirmed') THEN s.total_cents END), 0),
              COALESCE(SUM(s.paid_cents), 0)
            FROM w, runs_items i LEFT JOIN runs_seats s ON s.run_id = i.id
            WHERE {IN_W} GROUP BY i.id ORDER BY i.starts_ms, i.id")),
        "revenue" => (c("method, payments, cents"),
            format!("SELECT p.method, COUNT(*), SUM(p.cents) FROM w, runs_payments p
              JOIN runs_seats s ON s.id = p.seat_id JOIN runs_items i ON i.id = s.run_id
              WHERE {IN_W} GROUP BY p.method
            UNION ALL SELECT 'refunded', COUNT(*), COALESCE(-SUM(s.refund_cents), 0) FROM w, runs_seats s
              JOIN runs_items i ON i.id = s.run_id WHERE {IN_W} AND s.refund_cents > 0 HAVING COUNT(*) > 0 ORDER BY 1")),
        "balances" => (c("seat, run, day, dependent, guardian, state, due_cents"),
            format!("SELECT s.id, i.id, i.day, s.dependent, s.guardian, s.state, s.total_cents - s.paid_cents
              FROM w, runs_seats s JOIN runs_items i ON i.id = s.run_id
              WHERE {IN_W} AND s.state IN ('pending_checks','confirmed') AND s.paid_cents < s.total_cents
              ORDER BY i.starts_ms, s.id")),
        "checks" => (c("seat, run, day, dependent, guardian, missing"),
            format!("SELECT s.id, i.id, i.day, s.dependent, s.guardian, GROUP_CONCAT(c.id, ' ')
              FROM w, runs_seats s JOIN runs_items i ON i.id = s.run_id
              JOIN runs_checks c ON c.active = 1 AND c.required = 1
              LEFT JOIN runs_seat_checks k ON k.seat_id = s.id AND k.check_id = c.id
              WHERE {IN_W} AND s.state IN {LIVE} AND COALESCE(k.ok, 0) = 0
              GROUP BY s.id ORDER BY i.starts_ms, s.id")),
        "waivers" => (c("run, day, seats, waiver_ok, missing"),
            format!("SELECT i.id, i.day, COUNT(s.id), COUNT(CASE WHEN k.ok = 1 THEN 1 END),
              COUNT(s.id) - COUNT(CASE WHEN k.ok = 1 THEN 1 END)
              FROM w, runs_items i LEFT JOIN runs_seats s ON s.run_id = i.id AND s.state IN {LIVE}
              LEFT JOIN runs_seat_checks k ON k.seat_id = s.id AND k.check_id = 'waiver'
              WHERE {IN_W} GROUP BY i.id ORDER BY i.starts_ms, i.id")),
        "waitlist" => (c("run, day, waiting, offered, taken, expired, left"),
            format!("SELECT i.id, i.day, COUNT(CASE WHEN x.state = 'waiting' THEN 1 END),
              COUNT(CASE WHEN x.state = 'offered' THEN 1 END), COUNT(CASE WHEN x.state = 'taken' THEN 1 END),
              COUNT(CASE WHEN x.state = 'expired' THEN 1 END), COUNT(CASE WHEN x.state = 'left' THEN 1 END)
              FROM w, runs_items i JOIN runs_waitlist x ON x.run_id = i.id
              WHERE {IN_W} GROUP BY i.id ORDER BY i.starts_ms, i.id")),
        "noshows" => (c("seat, run, day, dependent, guardian, marked_by, at_ms"),
            format!("SELECT s.id, i.id, i.day, s.dependent, s.guardian, e.by_user, e.at_ms
              FROM w, runs_events e JOIN runs_seats s ON s.id = e.seat_id JOIN runs_items i ON i.id = s.run_id
              WHERE {IN_W} AND e.action = 'no_show' ORDER BY e.at_ms, e.id")),
        "credits" => (c("line, credits, cents"),
            "SELECT 'issued', COUNT(*), COALESCE(SUM(cents), 0) FROM w, runs_credits
              WHERE at_ms >= w.f AND at_ms < w.t
            UNION ALL SELECT 'voided', COUNT(*), COALESCE(SUM(cents), 0) FROM w, runs_credits
              WHERE void_ms >= w.f AND void_ms < w.t
            UNION ALL SELECT 'used', COUNT(*), COALESCE(SUM(cents), 0) FROM w, runs_credit_uses
              WHERE at_ms >= w.f AND at_ms < w.t
            UNION ALL SELECT 'expiring_30d', COUNT(*), COALESCE(SUM(lft), 0) FROM w, l
              WHERE lft > 0 AND expires_ms >= w.now AND expires_ms < w.now + 30 * 86400000
            UNION ALL SELECT 'expired_unused', COUNT(*), COALESCE(SUM(lft), 0) FROM w, l
              WHERE lft > 0 AND expires_ms < w.now".into()),
        _ => return None,
    };
    let lft = ", l AS (SELECT c.expires_ms, c.cents - COALESCE((SELECT SUM(u.cents) FROM runs_credit_uses u
        WHERE u.credit_id = c.id), 0) AS lft FROM runs_credits c WHERE c.void_ms IS NULL)";
    let with = if kind == CREDITS {
        format!("{W}{lft}")
    } else {
        W.to_string()
    };
    Some((cols, format!("{with} {body}")))
}
