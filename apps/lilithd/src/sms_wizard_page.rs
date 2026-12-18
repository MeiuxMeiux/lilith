//! W5-09b page body: notices ($0 cap, provider, step-up), step list, one card per plan
//! (endpoint, payload preview, cost line, approve/submit forms), the run result and the
//! `sms.a2p_*` audit rows. Every dynamic string is escaped; result codes are a fixed set.

use lilith_plugin_sms::{mask, A2pEvent, A2pPlan};

use crate::ui::esc;
use crate::ui::Worn;

use super::say::{cost, notices, steps};

pub struct View {
    /// `None` = no provider wired; else "fake" or "live".
    pub provider: Option<&'static str>,
    pub plans: Vec<A2pPlan>,
    pub audit: Vec<(i64, String, String, String)>,
    /// The month cap on `sms:a2p` in micros (`None` unreadable; a missing row reads $0).
    pub cap: Option<u64>,
    pub stepped_up: bool,
    pub csrf: String,
    pub flash: Option<&'static str>,
    pub worn: Option<Worn>,
}

fn form(v: &View, to: &str, hash: &str, label: &str, on: bool) -> String {
    let off = if on { "" } else { " disabled" };
    format!(
        "<form class=\"a2-form\" method=\"post\" action=\"/admin/a2p/{to}\">\
         <input type=\"hidden\" name=\"csrf\" value=\"{}\"><input type=\"hidden\" name=\"plan_hash\" value=\"{}\">\
         <button class=\"a2-go\" type=\"submit\"{off}>{label}</button></form>",
        esc(&v.csrf),
        esc(hash)
    )
}

fn plan(v: &View, p: &A2pPlan) -> String {
    let body = serde_json::to_string_pretty(&p.body).unwrap_or_default();
    let act = match p.state {
        A2pEvent::Created => form(v, "approve", &p.hash, "Approve plan", true),
        A2pEvent::Approved => form(v, "run", &p.hash, "Submit", v.provider == Some("fake")),
        A2pEvent::Executed => format!(
            "<p class=\"a2-done\">Submitted: resource {}</p>",
            esc(&mask(&p.resource_id))
        ),
    };
    format!(
        "<article class=\"a2-plan\"><h2>{} <span class=\"a2-state\">{}</span></h2><dl class=\"a2-meta\">\
         <dt>Endpoint</dt><dd><code>POST {}</code></dd><dt>Cost</dt><dd>{}</dd>\
         <dt>Plan</dt><dd><code class=\"a2-hash\">{}</code></dd></dl>\
         <pre class=\"a2-body\" aria-label=\"Payload preview\">{}</pre>{act}</article>",
        p.step.as_str(),
        p.state.as_str(),
        p.step.endpoint(),
        esc(&cost(p.step)),
        esc(&p.hash),
        esc(&body)
    )
}

fn audit(v: &View) -> String {
    let li: String = v
        .audit
        .iter()
        .map(|(ts, a, t, d)| {
            format!(
                "<li><code>{}</code> {} {} <span class=\"a2-when\">{}</span></li>",
                esc(a),
                esc(t),
                esc(d),
                ts / 1000
            )
        })
        .collect();
    let li = if li.is_empty() {
        "<li>No A2P events yet.</li>".into()
    } else {
        li
    };
    format!("<section class=\"a2-audit\"><h2>Audit</h2><ol>{li}</ol></section>")
}

pub fn html(v: &View) -> String {
    let plans: String = v.plans.iter().map(|p| plan(v, p)).collect();
    let plans = if plans.is_empty() {
        "<p class=\"a2-note\">No plans yet: create one with the A2P API.</p>".into()
    } else {
        plans
    };
    let mut head = v.worn.as_ref().map(|w| w.links.clone()).unwrap_or_default();
    head += "<link rel=\"stylesheet\" href=\"/admin/a2p/style.css\"><meta name=\"robots\" content=\"noindex\">";
    let attrs = v.worn.as_ref().map_or(String::new(), |w| {
        format!(
            " data-skin=\"{}\" data-theme=\"{}\"",
            esc(&w.skin),
            w.mode.as_str()
        )
    });
    format!(
        "<!doctype html><html lang=\"en\"{attrs}><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>A2P setup</title>{head}</head><body><main class=\"a2-main\"><h1>A2P 10DLC setup</h1>\
         {}{}<section class=\"a2-plans\">{plans}</section>{}</main></body></html>",
        notices(v),
        steps(v),
        audit(v)
    )
}
