//! Small test helpers: migration splitter, a Nocturne message, a runtime.

use mail::send::{Message, Stream};

/// Split a migration into statements, keeping `BEGIN ... END;` trigger bodies whole.
pub fn statements(sql: &str) -> Vec<String> {
    let (mut out, mut cur) = (Vec::new(), String::new());
    for line in sql.lines().filter(|l| !l.trim_start().starts_with("--")) {
        cur.push_str(line);
        cur.push('\n');
        let t = line.trim_end();
        let in_trigger = cur.contains("BEGIN") && !t.ends_with("END;");
        if t.ends_with(';') && !in_trigger {
            out.push(std::mem::take(&mut cur));
        }
    }
    out
}

pub fn msg(key: &str, stream: Stream) -> Message {
    Message {
        idem_key: key.into(),
        stream,
        to: "reader@nocturne.example".into(),
        from: "hello@nocturne.example".into(),
        subject: "Welcome to Nocturne".into(),
        text: "Thanks for signing up.".into(),
        html: Some("<p>Thanks for signing up.</p>".into()),
        headers: Vec::new(),
        unsub: None,
    }
}

pub fn block_on<F: std::future::Future>(f: F) -> F::Output {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(f)
}

/// Mail templates compiled against the shipped "nocturne" skin.
pub fn mailer() -> mail::templates::Mailer {
    use lilith_skin::{FontCatalog, Pack};
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fonts = FontCatalog::load(&repo.join("ui/kit/fonts/fonts.toml")).unwrap();
    let pack = Pack::load(&repo.join("skins/nocturne"), &fonts).unwrap();
    mail::templates::Mailer::new(&pack, "Nocturne", &mail::templates::builtins()).unwrap()
}
