//! Q13-02a: the no-JS report form escapes every value, keeps page_url own-origin only,
//! and always carries the island's field names and maxlengths.
mod prop_gen;
use lilith_skin::render::report::{render_report_form, BotFields, ReportForm};
use lilith_skin::render::report::{REPORT_BODY_MAX, REPORT_KINDS, REPORT_TITLE_MAX};
use lilith_skin::render::safe_src;
use prop_gen::html::check;
use prop_gen::run;
use prop_gen::strs::{text, url};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

#[test]
fn report_form_escapes_and_guards() {
    run("report", |r| {
        let fields = BotFields {
            t: text(r),
            n: text(r),
            pc: r.one_in(2).then(|| text(r)),
        };
        let csrf = r.one_in(2).then(|| text(r));
        let page_url = url(r);
        let (title, body) = (text(r), text(r));
        let own: Vec<(String, String)> = (0..r.below(4)).map(|_| (text(r), text(r))).collect();
        let refs: Vec<(&str, &str)> = own.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let kinds: &[(&str, &str)] = if r.one_in(2) { REPORT_KINDS } else { &refs };
        let f = ReportForm {
            fields: fields.clone(),
            csrf: csrf.clone(),
            page_url: page_url.clone(),
            kinds,
            title: title.clone(),
            body: body.clone(),
        };
        let h = render_report_form(&f);
        let h = h.as_str();
        check(h, &[]).map_err(|e| format!("{e}\n{h}"))?;
        let hid =
            |n: &str, v: &str| format!("<input type=\"hidden\" name=\"{n}\" value=\"{}\">", esc(v));
        let mut want = vec![hid("_t", &fields.t), hid("_n", &fields.n)];
        want.extend(fields.pc.as_deref().map(|v| hid("_pc", v)));
        want.extend(csrf.as_deref().map(|v| hid("csrf", v)));
        want.push(format!("name=\"title\" value=\"{}\" required", esc(&title)));
        want.push(format!("rows=\"5\">{}</textarea>", esc(&body)));
        want.push(format!("maxlength=\"{REPORT_TITLE_MAX}\""));
        want.push(format!("maxlength=\"{REPORT_BODY_MAX}\""));
        for (v, l) in kinds {
            want.push(format!(
                "name=\"kind\" value=\"{}\">{}</button>",
                esc(v),
                esc(l)
            ));
        }
        if let Some(s) = want.iter().find(|s| !h.contains(s.as_str())) {
            return Err(format!("missing {s:?}\n{h}"));
        }
        let own_path = safe_src(&page_url).is_some_and(|p| p.starts_with('/'));
        let has = h.contains("name=\"page_url\"");
        if has != own_path || (has && !h.contains(&hid("page_url", &page_url))) {
            return Err(format!("page_url {page_url:?} own={own_path} has={has}"));
        }
        let forms = h.matches("<form ").count();
        let honeypot = h.contains("<input name=\"website\" value=\"\"");
        (forms == 1 && honeypot && h.ends_with("</form>"))
            .then_some(())
            .ok_or_else(|| format!("form shape forms={forms} honeypot={honeypot}"))
    });
}
