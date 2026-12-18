//! Board export: CSV of the filtered board, every cell quoted with quotes doubled and a
//! leading formula sign defused (spreadsheet injection).

use crate::board::Filter;
use crate::model::Result;
use crate::Runs;

/// A CSV cell: quoted, quotes doubled, a leading formula sign (= + - @ tab CR) defused.
pub fn cell(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    format!("\"{}\"", s.replace('"', "\"\""))
}

impl Runs {
    /// CSV of the filtered board: seat, dependent, guardian, state, paid, method, cents, then
    /// one yes/no column per active check.
    pub fn board_csv(&self, run: &str, f: &Filter) -> Result<String> {
        let lines = self.board_rows(run, f)?;
        let checks: Vec<String> = self
            .checks()?
            .into_iter()
            .filter(|c| c.active)
            .map(|c| c.id)
            .collect();
        let mut head = vec![
            "seat",
            "dependent",
            "guardian",
            "state",
            "paid",
            "method",
            "paid_cents",
            "total_cents",
        ];
        head.extend(checks.iter().map(String::as_str));
        let mut out = head.iter().map(|h| cell(h)).collect::<Vec<_>>().join(",") + "\n";
        for l in lines {
            let s = &l.seat;
            let mut row = vec![
                s.id.clone(),
                s.dependent.clone(),
                s.guardian.clone(),
                s.state.clone(),
                l.paid.state.clone(),
                l.paid.method.clone().unwrap_or_default(),
                s.paid_cents.to_string(),
                s.total_cents.to_string(),
            ];
            row.extend(
                l.checks
                    .iter()
                    .map(|c| if c.ok { "yes" } else { "no" }.to_string()),
            );
            out += &(row.iter().map(|c| cell(c)).collect::<Vec<_>>().join(",") + "\n");
        }
        Ok(out)
    }
}
