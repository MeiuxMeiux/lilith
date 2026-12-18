//! DS-20 contact form: posts with no JS to the intake route, the success section is the
//! `#contact-sent` target, required fields never switch off, labels escaped, the
//! mailbox rides as a hidden field and must be a bare local part.
use lilith_skin::render::booking::BookField;
use lilith_skin::render::contact::{ContactForm, CONTACT_ACTION};

fn f(key: &str, on: bool, label: Option<&str>) -> BookField {
    BookField {
        key: key.into(),
        on,
        label: label.map(Into::into),
        choices: None,
    }
}

#[test]
fn default_form_posts_without_js_and_has_the_sent_target() {
    let h = ContactForm::default().html();
    assert!(h.contains(&format!("method=\"post\" action=\"{CONTACT_ACTION}\"")));
    assert!(h.contains("id=\"contact-sent\"") && h.contains("name=\"website\""));
    for k in ["name", "email", "subject", "message"] {
        assert!(h.contains(&format!("name=\"{k}\"")), "{k}");
    }
    assert!(!h.contains("name=\"phone\""), "phone off by default");
    assert!(!h.contains("name=\"box\""), "no mailbox = catch-all");
    assert!(
        !h.contains("data-island"),
        "no contact island ships; a marker would 404"
    );
    for bad in ["type=\"checkbox\"", "type=\"radio\"", "<select", "style="] {
        assert!(!h.contains(bad), "{bad}");
    }
}

#[test]
fn fields_are_configurable_and_escaped() {
    let c = ContactForm {
        title: Some("<b>Write</b>".into()),
        mailbox: Some("bookings".into()),
        fields: vec![
            f("phone", true, Some("Cell <x>")),
            f("subject", false, None),
        ],
        ..Default::default()
    };
    let h = c.html();
    assert!(h.contains("&lt;b&gt;Write&lt;/b&gt;") && !h.contains("<b>"));
    assert!(h.contains("name=\"phone\"") && h.contains("Cell &lt;x&gt;"));
    assert!(!h.contains("name=\"subject\""));
    assert!(h.contains("name=\"box\" value=\"bookings\""));
}

#[test]
fn bad_blocks_render_nothing() {
    let off = ContactForm {
        fields: vec![f("email", false, None)],
        ..Default::default()
    };
    assert!(!off.ok() && off.html().is_empty(), "required field off");
    let bad_box = ContactForm {
        mailbox: Some("x@evil.example".into()),
        ..Default::default()
    };
    assert!(bad_box.html().is_empty(), "mailbox must be a local part");
    let unknown = ContactForm {
        fields: vec![f("budget", true, None)],
        ..Default::default()
    };
    assert!(unknown.html().is_empty());
}
