//! One booking form field (`booking.rs`): label, input or textarea, the inline "why".
use super::super::url::esc;
use super::icons::icon;

/// One field: (key, default label, step 1..=4, required, choices `|`-joined).
pub const BOOK_FIELDS: &[(&str, &str, u8, bool, &str)] = &[
    (
        "kind",
        "What is the event?",
        1,
        true,
        "Club night|Private party|Wedding|Corporate|Radio or guest mix|Other",
    ),
    ("date", "Date", 2, true, ""),
    ("start", "Start time", 2, true, ""),
    ("end", "End time", 2, true, ""),
    ("venue", "Venue", 3, false, ""),
    ("city", "City", 3, false, ""),
    (
        "setting",
        "Indoor or outdoor?",
        3,
        false,
        "Indoor|Outdoor|Both",
    ),
    (
        "guests",
        "Expected guests",
        3,
        false,
        "Under 50|50 to 150|150 to 500|500+",
    ),
    (
        "sound",
        "Is sound equipment provided?",
        3,
        false,
        "Yes|No|Not sure",
    ),
    ("name", "Your name", 4, true, ""),
    ("email", "Email", 4, true, ""),
    ("phone", "Phone (optional)", 4, false, ""),
    (
        "budget",
        "Budget (optional)",
        4,
        false,
        "Under $500|$500 to $1,000|$1,000 to $2,500|$2,500+",
    ),
    ("message", "Anything else?", 4, false, ""),
];

/// A live field (key, label, step, required, choices) as HTML, escaped; `icons` puts a
/// line icon on each choice chip that has one (`booking_icons.rs`).
pub(super) fn field(f: &(&str, String, u8, bool, String), icons: bool) -> String {
    let (key, label, req, choices) = (f.0, &f.1, f.3, f.4.as_str());
    let id = format!("book-{key}");
    let need = if req {
        " required aria-required=\"true\""
    } else {
        ""
    };
    let (kind, extra) = match key {
        "email" => ("email", " autocomplete=\"email\"".to_string()),
        "phone" => ("tel", " autocomplete=\"tel\"".to_string()),
        "name" => ("text", " autocomplete=\"name\"".to_string()),
        "date" => (
            "text",
            " inputmode=\"numeric\" placeholder=\"YYYY-MM-DD\" pattern=\"\\d{4}-\\d{2}-\\d{2}\""
                .to_string(),
        ),
        "start" | "end" => (
            "text",
            " inputmode=\"numeric\" placeholder=\"HH:MM\" pattern=\"\\d{2}:\\d{2}\"".to_string(),
        ),
        _ if !choices.is_empty() => (
            "text",
            format!(
                " data-choices=\"{}\" placeholder=\"{}\"",
                esc(choices),
                esc(&choices.replace('|', ", "))
            ),
        ),
        _ => ("text", String::new()),
    };
    let input = match key {
        "message" => format!(
            "<textarea id=\"{id}\" name=\"{key}\" rows=\"4\" maxlength=\"4000\"{need}></textarea>"
        ),
        _ => format!(
            "<input type=\"{kind}\" id=\"{id}\" name=\"{key}\" maxlength=\"254\"{extra}{need}>"
        ),
    };
    // DS-84: choice chips are served (CSS picks them or the input by `scripting`): no hydrate
    // shift. The island labels the group (aria-labelledby) once it is live.
    let chips = match choices.is_empty() {
        true => String::new(),
        false => chips(choices, icons),
    };
    format!(
        "<div class=\"li-book-field\" data-field=\"{key}\"><label for=\"{id}\">{}</label>{input}{chips}<p class=\"li-book-why\" id=\"{id}-why\" hidden></p></div>",
        esc(label)
    )
}

/// The choice chips: a radiogroup of plain buttons the booking island binds.
fn chips(choices: &str, icons: bool) -> String {
    let b = |c: &str| {
        let i = if icons { icon(c) } else { String::new() };
        let c = esc(c);
        format!("<button type=\"button\" class=\"li-book-chip\" role=\"radio\" aria-checked=\"false\" value=\"{c}\">{i}{c}</button>")
    };
    let all: String = choices.split('|').map(b).collect();
    format!("<div class=\"li-book-chips\" role=\"radiogroup\">{all}</div>")
}
