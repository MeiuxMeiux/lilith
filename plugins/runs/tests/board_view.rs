//! The board view: rows per seat with paid + each check, filters, bulk actions, CSV export
//! with formula-escaped cells.

mod common;

use common::*;
use lilith_plugin_runs::board::Filter;
use lilith_plugin_runs::board_csv::cell;
use lilith_plugin_runs::tx::Ask;

fn three(g: &Rig) -> (String, Vec<String>) {
    let run = g.open_run();
    let ids = ["ana-kid1", "=HYPERLINK(\"x\")", "cy-kid1"]
        .iter()
        .map(|d| {
            g.r.hold(
                &run,
                "ana",
                &Ask {
                    dependent: (*d).into(),
                    ..Ask::default()
                },
            )
            .unwrap()
            .id
        })
        .collect();
    (run, ids)
}

#[test]
fn filters_by_state_paid_and_unmet_check() {
    let g = rig();
    let (run, s) = three(&g);
    g.r.mark(&s[0], "cash", None, "", "staff").unwrap();
    g.r.set_check(&s[1], "pickup", true, "", "staff").unwrap();
    let all = g.r.board_rows(&run, &Filter::default()).unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].checks.len(), 5);
    let unpaid =
        g.r.board_rows(
            &run,
            &Filter {
                paid: Some("unpaid".into()),
                ..Filter::default()
            },
        )
        .unwrap();
    assert_eq!(
        unpaid.iter().map(|l| l.seat.id.clone()).collect::<Vec<_>>(),
        s[1..].to_vec()
    );
    let no_pickup =
        g.r.board_rows(
            &run,
            &Filter {
                unmet: Some("pickup".into()),
                ..Filter::default()
            },
        )
        .unwrap();
    assert_eq!(no_pickup.len(), 2);
    let held =
        g.r.board_rows(
            &run,
            &Filter {
                state: Some("confirmed".into()),
                ..Filter::default()
            },
        )
        .unwrap();
    assert!(held.is_empty());
}

#[test]
fn bulk_check_then_bulk_confirm() {
    let g = rig();
    let (run, s) = three(&g);
    for d in ["ana-kid1", "=HYPERLINK(\"x\")"] {
        g.pass(d);
    }
    for c in [
        "waiver",
        "venue_member",
        "venue_waiver",
        "emergency",
        "pickup",
    ] {
        let r = g.r.bulk_check(&s[..2], c, true, "staff");
        assert!(r.iter().all(|(_, r)| r.is_ok()));
    }
    let out = g.r.bulk_confirm(&s, "admin");
    let ok: Vec<bool> = out.iter().map(|(_, r)| r.is_ok()).collect();
    assert_eq!(ok, [true, true, false]);
    let f = Filter {
        state: Some("pending_checks".into()),
        ..Filter::default()
    };
    assert_eq!(g.r.board_rows(&run, &f).unwrap()[0].seat.id, s[2]);
    assert!(g.r.bulk_check(&["nope".into()], "pickup", true, "staff")[0]
        .1
        .is_err());
}

#[test]
fn export_is_quoted_and_formula_escaped() {
    let g = rig();
    let (run, s) = three(&g);
    g.r.set_check(&s[2], "waiver", true, "", "staff").unwrap();
    let csv = g.r.board_csv(&run, &Filter::default()).unwrap();
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 4);
    assert!(lines[0].starts_with("\"seat\",\"dependent\",\"guardian\",\"state\",\"paid\""));
    assert!(lines[0].ends_with("\"pickup\""));
    assert!(
        lines[2].contains("\"'=HYPERLINK(\"\"x\"\")\""),
        "{}",
        lines[2]
    );
    assert!(lines[3].contains("\"cy-kid1\"") && lines[3].contains(",\"yes\","));
    for (raw, want) in [
        ("+1", "\"'+1\""),
        ("-2", "\"'-2\""),
        ("@a", "\"'@a\""),
        ("\tx", "\"'\tx\""),
        ("ok", "\"ok\""),
    ] {
        assert_eq!(cell(raw), want);
    }
}
