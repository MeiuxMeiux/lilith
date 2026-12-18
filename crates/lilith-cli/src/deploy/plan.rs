//! `deploy plan`: the exact steps for one host and the owner box that runs them. Pure text:
//! no network, no file written. ship/back/prove do the work on the box itself.

use serde_json::{json, Value};

pub struct Plan {
    pub host: String,
    pub product: String,
    pub bin: String,
    pub root: String,
    pub unit: String,
    pub health: String,
}

const BAR: &str = "+==============================================================+";

pub fn build(p: &Plan) -> Value {
    let (h, r, b, u, n) = (&p.host, &p.root, &p.bin, &p.unit, &p.product);
    let up = format!("/tmp/{b}.new");
    let hc = format!("curl -fsS --max-time 5 {}", p.health);
    let steps = vec![
        format!("just release   # local: builds target/release/{b}"),
        format!("scp target/release/{b} {h}:{up}"),
        format!("ssh {h} 'lilith deploy preflight --root {r} --bin {up}'"),
        format!(
            "scp ops/systemd/server.service {h}:/tmp/{u} && ssh {h} 'sudo install -m 0644 /tmp/{u} /etc/systemd/system/{u} && sudo systemctl daemon-reload'   # unit"
        ),
        format!(
            "scp ops/nginx/site.conf {h}:/tmp/{n}.conf && ssh {h} 'sudo install -m 0644 /tmp/{n}.conf /etc/nginx/sites-available/{n}.conf && sudo nginx -t'   # vhost (link + reload by hand)"
        ),
        format!(
            "ssh {h} 'lilith deploy ship --root {r} --bin {up} --restart \"systemctl restart {u}\" --health \"{hc}\"'"
        ),
        format!(
            "ssh {h} 'lilith deploy prove --root {r} --pid $(systemctl show -p MainPID --value {u}) --health \"{hc}\"'"
        ),
    ];
    let mut boxed = vec![
        BAR.to_string(),
        format!(
            "|  OWNER RUNS THIS  --  WHERE: your desk, the {} repo{}|",
            p.product,
            pad(&p.product)
        ),
        BAR.to_string(),
    ];
    boxed.extend(steps.iter().map(|s| format!("  {s}")));
    json!({
        "host": h, "product": p.product, "root": r, "unit": u, "bin": b,
        "steps": steps,
        "back": format!("ssh {h} 'lilith deploy back --root {r} --restart \"systemctl restart {u}\"'"),
        "notes": [
            format!("ExecStart must be {r}/current/{b} so prove sees the shipped binary"),
            format!("everything under {r} must be owned by the service user (preflight checks)"),
            "an unhealthy ship switches back by itself; releases are never deleted",
            "unit = ops/systemd/server.service, vhost = ops/nginx/site.conf (rendered by lilith new)",
        ],
        "owner_box": boxed.join("\n"),
        "writes": false,
    })
}

fn pad(product: &str) -> String {
    let used = "|  OWNER RUNS THIS  --  WHERE: your desk, the  repo".len() + product.len();
    " ".repeat(BAR.len().saturating_sub(used + 1).max(1))
}
