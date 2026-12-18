//! A contact submission, checked and ready for a mailbox: single-line name, phone and
//! subject (CR/LF folded), a bare email address, a non-empty message, an optional
//! mailbox local part. [`Contact::subject_line`] and [`Contact::text`] are what the host
//! stores as the thread's first message.

/// Posted keys the form may send (anything else is ignored).
pub const CONTACT_KEYS: [&str; 6] = ["name", "email", "phone", "subject", "message", "box"];
/// Longest single-line field.
pub const MAX_FIELD: usize = 200;
/// Longest message.
pub const MAX_MESSAGE: usize = 3000;

/// One checked submission (`inquiry` is the stored inquiry id, `flagged` = suspect).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contact {
    pub email: String,
    pub name: String,
    pub phone: String,
    pub subject: String,
    pub message: String,
    pub mailbox: Option<String>,
    pub flagged: bool,
    pub inquiry: String,
}

fn line(v: Option<&str>) -> Result<String, String> {
    let v: String = v
        .unwrap_or("")
        .trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    match v.chars().count() <= MAX_FIELD {
        true => Ok(v),
        false => Err("field too long".into()),
    }
}

/// A bare address: one `@`, a dotted domain, no spaces or controls, at most 254 bytes.
pub fn email_ok(e: &str) -> bool {
    let Some((local, dom)) = e.split_once('@') else {
        return false;
    };
    e.len() <= 254
        && !local.is_empty()
        && dom.contains('.')
        && !dom.starts_with('.')
        && !dom.ends_with('.')
        && !dom.contains('@')
        && !e
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "<>,;\"".contains(c))
}

impl Contact {
    /// Check the posted fields; `Err` names the first problem.
    pub fn read<'a>(get: impl Fn(&str) -> Option<&'a str>) -> Result<Self, String> {
        let email = get("email").unwrap_or("").trim().to_ascii_lowercase();
        if !email_ok(&email) {
            return Err("email".into());
        }
        let message = get("message").unwrap_or("").trim().replace("\r\n", "\n");
        let n = message.chars().count();
        if n == 0 || n > MAX_MESSAGE {
            return Err("message".into());
        }
        let mailbox = get("box").map(str::trim).filter(|b| !b.is_empty());
        if mailbox.is_some_and(|b| !mailbox_ok(b)) {
            return Err("box".into());
        }
        Ok(Self {
            email,
            name: line(get("name"))?,
            phone: line(get("phone"))?,
            subject: line(get("subject"))?,
            message,
            mailbox: mailbox.map(str::to_owned),
            ..Self::default()
        })
    }

    /// The thread subject: the visitor's subject, else who wrote.
    pub fn subject_line(&self) -> String {
        match (self.subject.is_empty(), self.name.is_empty()) {
            (false, _) => format!("Contact form: {}", self.subject),
            (true, false) => format!("Contact form: message from {}", self.name),
            (true, true) => "Contact form message".into(),
        }
    }

    /// The message body: who, how to reach them, then what they wrote.
    pub fn text(&self) -> String {
        let mut t = String::new();
        for (k, v) in [
            ("Name", &self.name),
            ("Email", &self.email),
            ("Phone", &self.phone),
        ] {
            if !v.is_empty() {
                t += &format!("{k}: {v}\n");
            }
        }
        t + "\n" + &self.message
    }
}

/// A mailbox local part: 1..=64 of `a-z 0-9 . _ -` (the skin block's rule).
pub fn mailbox_ok(m: &str) -> bool {
    (1..=64).contains(&m.len())
        && m.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}
