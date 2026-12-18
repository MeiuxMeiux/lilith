// REL-17 soak: boot the release lilithd on a fresh temp instance (rig/boot.js: a new dir
// under target/e2e/, never reused, never deleted), then run SOAK_SECS (default 300) of
// local GET traffic from SOAK_CONC (default 8) loops over public pages, the admin shell and a
// signed-out API call. Prints one JSON line: requests, errors (status not the expected one), p50/p95/p99 ms, req/s
// and RSS (VmRSS of the lilithd pid, sampled each second: start, peak, end, in MiB).
// SOAK_BIN picks another build under target/. Linux only (reads /proc). No outbound calls: every request goes to 127.0.0.1.
import fs from 'node:fs';
import path from 'node:path';
import { REPO, boot } from './boot.js';

const SECS = Number(process.env.SOAK_SECS ?? 300);
const CONC = Number(process.env.SOAK_CONC ?? 8);
// [path, expected status]: a fresh instance has no home page yet, so `/` is not in the mix.
const PATHS = [['/health', 200], ['/admin/', 200], ['/robots.txt', 200], ['/no-such-page', 404], ['/admin/api/nav', 401]];
if (!(SECS > 0 && SECS <= 3600 && CONC > 0 && CONC <= 64)) throw new Error('soak: SOAK_SECS 1..3600, SOAK_CONC 1..64');

const rss = (pid) => {
  const m = /VmRSS:\s+(\d+) kB/.exec(fs.readFileSync(`/proc/${pid}/status`, 'utf8'));
  return m ? Number(m[1]) / 1024 : NaN;
};
const pct = (xs, p) => xs[Math.min(xs.length - 1, Math.floor((p / 100) * xs.length))] ?? NaN;
const r1 = (n) => Math.round(n * 10) / 10;

const bin = path.resolve(REPO, process.env.SOAK_BIN ?? 'target/release/lilithd'); // boot refuses one outside target/
const inst = await boot('lilithd', { bin });
const base = inst.base.replace('localhost', '127.0.0.1');
const times = [];
let errors = 0;
const mem = [rss(inst.pid)];
const sampler = setInterval(() => mem.push(rss(inst.pid)), 1000);
const until = Date.now() + SECS * 1000;

async function loop(k) {
  for (let i = k; Date.now() < until; i++) {
    const [p, want] = PATHS[i % PATHS.length];
    const t = performance.now();
    try {
      const res = await fetch(base + p, { redirect: 'manual' });
      await res.arrayBuffer();
      if (res.status !== want) errors++;
    } catch {
      errors++;
    }
    times.push(performance.now() - t);
  }
}

try {
  await Promise.all(Array.from({ length: CONC }, (_, k) => loop(k)));
} finally {
  clearInterval(sampler);
  mem.push(rss(inst.pid));
  await inst.stop();
}
times.sort((a, b) => a - b);
const out = {
  secs: SECS, conc: CONC, requests: times.length, errors, rps: r1(times.length / SECS),
  p50_ms: r1(pct(times, 50)), p95_ms: r1(pct(times, 95)), p99_ms: r1(pct(times, 99)),
  rss_mib: { start: r1(mem[0]), peak: r1(Math.max(...mem)), end: r1(mem[mem.length - 1]) }, dir: inst.dir,
};
console.log(JSON.stringify(out));
if (errors) process.exitCode = 1;
