//! BETA-RUN-01: seed a NEW local beta product dir for `just beta-up`.
//! `beta_seed <dir> <fixture-dir>`: refuses a dir that is not under `target/beta/`, that
//! already exists, or that sits under a `.lilith-production` marker. Writes only inside
//! the new dir: lilith.toml, brand/, data/ (boot + content enabled), the imported site.

#[cfg(feature = "content")]
fn main() -> std::process::ExitCode {
    match seed() {
        Ok(dir) => {
            println!("beta_seed: seeded {}", dir.display());
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("beta_seed: refused: {e}");
            std::process::ExitCode::from(5)
        }
    }
}

#[cfg(not(feature = "content"))]
fn main() {
    eprintln!("beta_seed: needs the content feature");
    std::process::exit(2);
}

#[cfg(feature = "content")]
fn s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[cfg(feature = "content")]
fn seed() -> Result<std::path::PathBuf, String> {
    use std::path::Path;
    use std::sync::Arc;
    let mut a = std::env::args().skip(1);
    let usage = "usage: beta_seed <target/beta/STAMP> <fixtures/nocturne-site>";
    let (dir, fixture) = (a.next().ok_or(usage)?, a.next().ok_or(usage)?);
    let parent = Path::new(&dir).parent().ok_or("no parent dir")?;
    let parent = std::fs::canonicalize(parent).map_err(|e| format!("{dir}: parent: {e}"))?;
    if !parent.ends_with("target/beta") {
        return Err(format!("{dir}: not directly under target/beta/"));
    }
    for up in parent.ancestors() {
        if up.join(".lilith-production").exists() {
            return Err(format!("{}: holds .lilith-production", up.display()));
        }
    }
    let dir = parent.join(Path::new(&dir).file_name().ok_or("no dir name")?);
    // create_dir (not _all) fails if it exists: an older scratch dir is never reused.
    std::fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let toml = "name = \"Lilith\"\nslug = \"lilith\"\ndata_dir = \"data\"\n";
    std::fs::write(dir.join("lilith.toml"), toml).map_err(s)?;
    std::fs::create_dir(dir.join("brand")).map_err(s)?;
    let fx = Path::new(&fixture);
    std::fs::copy(fx.join("brand.toml"), dir.join("brand/brand.toml"))
        .map_err(|e| format!("brand.toml: {e}"))?;
    let o = lilithd::BootOptions {
        config: dir.join("lilith.toml"),
        listen: "127.0.0.1:8787".into(),
        egress_fixtures: Some(dir.join("fixtures")),
        ui_dist: dir.join("dist"),
    };
    let b = lilithd::boot(&o, Vec::new())?;
    b.state.plugins.enable("content").map_err(s)?;
    let folder = dir.join("import");
    let n = lilith_plugin_content::portable::fixture::convert(fx, &folder).map_err(s)?;
    let clock: lilith_plugin_content::Clock = Arc::new(|| {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        t.map_or(0, |d| d.as_millis() as i64)
    });
    let cfg = lilith_plugin_content::RenderCfg::default();
    let port = lilith_plugin_content::Portable::new(b.state.store.clone(), clock, cfg);
    let report = port.import(&folder).map_err(s)?;
    let added = report.added.len();
    if added != n {
        return Err(format!("imported {added} of {n}: {report:?}"));
    }
    b.crash.clean().map_err(s)?;
    Ok(dir)
}
