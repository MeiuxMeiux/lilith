//! Small helpers: a runtime and the migration splitter.

pub fn block_on<F: std::future::Future>(f: F) -> F::Output {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(f)
}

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
