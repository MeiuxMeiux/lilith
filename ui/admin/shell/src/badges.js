// Live nav badges (DD-42). A plugin's `[[nav]]` entry names a badge source (`badge = "new"`),
// never a literal; the shell asks that plugin `GET /p/<plugin>/admin/badge/<source>` for
// `{count}` (the plugin checks its own permission). Counts refresh with the nav and once a
// minute while the page is visible; a failed or odd answer just shows no badge.

const WORD = /^[a-z0-9][a-z0-9-]{0,31}$/;
const EVERY = 60_000;

/** Entries that have a count to ask for: `[{ id, url }]`. */
// The asking plugin: `plugin:source` (a core panel whose counts a plugin owns, e.g. Trips =
// `runs:todo`), else the entry's own plugin (registry `source`; raw nav rows say `plugin`).
const split = (e) => {
  const [a, b] = String(e?.badge ?? '').split(':');
  return b === undefined ? [e?.source || e?.plugin || '', a] : [a, b];
};
export const sources = (entries) =>
  (entries ?? [])
    .map((e) => [e, ...split(e)])
    .filter(([, p, s]) => WORD.test(p) && WORD.test(s))
    .map(([e, p, s]) => ({ id: e.id, url: `/p/${p}/admin/badge/${s}` }));

/** `{ id: n }` for every source that answered with a whole count >= 0. */
export async function counts(get, entries) {
  const list = sources(entries);
  const got = await Promise.allSettled(list.map((s) => get(s.url)));
  const out = {};
  got.forEach((r, i) => {
    const n = r.status === 'fulfilled' ? r.value?.count : null;
    if (Number.isInteger(n) && n >= 0) out[list[i].id] = n;
  });
  return out;
}

/** Entries with their live `count` (0 when none). */
export const withCounts = (entries, c) => (entries ?? []).map((e) => ({ ...e, count: c?.[e.id] ?? 0 }));

/** Badge text: '' for 0, '99+' past 99. */
export const label = (n) => (!n ? '' : n > 99 ? '99+' : String(n));

/** `run(entries)` fetches now and re-arms the minute timer; `stop()` ends it. */
export function poller(get, done) {
  let timer = 0, last = [];
  const tick = async () => {
    if (typeof document === 'undefined' || document.visibilityState !== 'hidden') done(await counts(get, last));
  };
  return {
    run(entries) {
      (last = entries), clearInterval(timer);
      if (!sources(last).length) return done({});
      timer = setInterval(tick, EVERY);
      tick();
    },
    stop: () => clearInterval(timer),
  };
}
