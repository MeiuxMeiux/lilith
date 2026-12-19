// e2e rig: one lilithd on a free 127.0.0.1 port over a temp data dir under target/e2e/.
// No-wipe rule: the rig only ever creates dirs (mkdtemp) and never deletes one; any dir
// that is not a fresh child of <repo>/target/e2e/ is refused before lilithd starts.
// lilithd gets a clean env (PATH only): the config loader refuses secret-looking vars.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
export const ROOT = path.join(REPO, 'target', 'e2e');
const BIN = path.join(REPO, 'target', 'debug', 'lilithd');
const UI = path.join(REPO, 'ui', 'admin', 'shell', 'dist');
const TOML = 'name = "Nocturne"\nslug = "nocturne"\ndata_dir = "data"\n';

/** Throws unless `dir` is a direct child of target/e2e/ (boot then refuses a used one). */
export function refuseOther(dir) {
  fs.mkdirSync(ROOT, { recursive: true });
  const real = fs.realpathSync(dir);
  if (path.dirname(real) !== fs.realpathSync(ROOT)) throw new Error(`e2e: refused dir ${dir} (not under ${ROOT})`);
  return real;
}

/** The run dir: E2E_DIR (made by `just e2e` with mktemp) or a fresh mkdtemp. */
export function scratch(env = process.env) {
  fs.mkdirSync(ROOT, { recursive: true });
  return refuseOther(env.E2E_DIR || fs.mkdtempSync(path.join(ROOT, 'run-')));
}

/** A free loopback port (bind :0, read, close). */
export function freePort() {
  return new Promise((ok, fail) => {
    const s = net.createServer().once('error', fail);
    s.listen(0, '127.0.0.1', () => {
      const { port } = s.address();
      s.close(() => ok(port));
    });
  });
}

/** Boot lilithd in <run>/<name>; resolves { base, setupLink, dir, stop } once /health answers.
 *  `skins`: repo skins/<id> dirs copied in as product packs (<dir>/site/skins, read at boot).
 *  `bin`: another lilithd build under target/ (the soak runs the release one); `pid` is returned.
 *  `hearth` (HEARTH-03c): pass --hearth and also resolve `hearthToken` (stdout only, never stored). */
export async function boot(name = 'lilithd', { skins = [], bin = BIN, hearth = false } = {}) {
  for (const p of [bin, path.join(UI, 'li-admin-shell.js')]) {
    if (!fs.existsSync(p)) throw new Error(`e2e: missing ${p} (just e2e builds it)`);
  }
  if (!fs.realpathSync(bin).startsWith(path.join(REPO, 'target') + path.sep)) throw new Error(`e2e: bin ${bin} not under target/`);
  if (!/^lilithd(-[a-z]+)?$/.test(name)) throw new Error(`e2e: bad data dir name ${name}`);
  const dir = path.join(scratch(), name);
  fs.mkdirSync(dir); // throws if it exists: a data dir is never reused
  fs.writeFileSync(path.join(dir, 'lilith.toml'), TOML);
  for (const id of skins) fs.cpSync(path.join(REPO, 'skins', id), path.join(dir, 'site', 'skins', id), { recursive: true });
  const port = await freePort();
  const args = ['--config', path.join(dir, 'lilith.toml'), '--listen', `127.0.0.1:${port}`, '--ui', UI, '--web', REPO, ...(hearth ? ['--hearth'] : [])];
  const env = { PATH: process.env.PATH ?? '/usr/bin:/bin' };
  const child = spawn(bin, args, { cwd: dir, env, stdio: ['ignore', 'pipe', 'pipe'] });
  const log = fs.createWriteStream(path.join(dir, 'lilithd.log'));
  child.stderr.pipe(log);
  const [setupLink, hearthToken] = await linkFrom(child, hearth);
  const base = `http://localhost:${port}`;
  await healthy(`http://127.0.0.1:${port}/health`, child);
  const stop = () => new Promise((ok) => {
    if (child.exitCode !== null) return ok();
    child.once('exit', () => ok());
    child.kill('SIGTERM');
  });
  return { base, setupLink, hearthToken, dir, stop, pid: child.pid };
}

// The setup link (and with --hearth the wizard token) is printed once on stdout (never
// logged): read it, never store it.
function linkFrom(child, hearth) {
  return new Promise((ok, fail) => {
    let buf = '';
    const t = setTimeout(() => fail(new Error('e2e: no setup link within 20 s')), 20_000);
    child.once('exit', (c) => fail(new Error(`e2e: lilithd exited early (${c})`)));
    child.stdout.on('data', (d) => {
      buf += d;
      const m = /(http:\/\/localhost:\d+\/admin\/setup#[A-Za-z0-9_-]+)/.exec(buf);
      const h = /lilithd: hearth-token ([0-9a-f]{64})\n/.exec(buf);
      if (m && (h || !hearth)) clearTimeout(t), ok([m[1], h?.[1] ?? '']);
    });
  });
}

async function healthy(url, child) {
  for (let i = 0; i < 100; i++) {
    if (child.exitCode !== null) throw new Error(`e2e: lilithd exited (${child.exitCode})`);
    try {
      if ((await fetch(url)).ok) return;
    } catch {}
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`e2e: ${url} never answered`);
}
