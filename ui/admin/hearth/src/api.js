// Hearth wizard (HEARTH-03). Before an owner exists the page talks to the HEARTH-02 gate
// with this boot's wizard token (from the URL fragment only, wiped from the address bar,
// sent only in the x-hearth-token header). Every gate miss is a plain 404.
// GET  /hearth/api/doctor -> { ok, checks: [{id, status: pass|warn|fail, detail, fix}] }
// POST /hearth/api/owner  -> { token } (this boot's one-time setup token; HEARTH-03a)
// After the passkey the session cookie is set and the shell client carries on.
export const URLS = { doctor: '/hearth/api/doctor', owner: '/hearth/api/owner' };
export const HEADER = 'x-hearth-token';

/** The wizard token from a location hash ('' unless 64 hex chars). */
export const tokenFromHash = (hash) => {
  const t = String(hash ?? '').replace(/^#/, '');
  return /^[0-9a-f]{64}$/.test(t) ? t : '';
};

/** What the person launches (step 1): the HEARTH-04 starters (templates/starters/<id>.toml;
 *  a test keeps ids and plugins in step). Applied right after the owner key. */
export const PICKS = [
  { id: 'website', label: 'Website', note: 'Pages, a blog and search-friendly addresses.', plugins: ['content'] },
  { id: 'signups', label: 'Website + signups and mail', note: 'Adds a signup form and mail to your list.', plugins: ['content', 'mail', 'funnels'] },
  { id: 'shop', label: 'Shop', note: 'Products, a cart and orders.', plugins: ['content', 'commerce'] },
  { id: 'community', label: 'Community', note: 'Members, posts and moderation.', plugins: ['content', 'community'] },
  { id: 'bookings', label: 'Bookings', note: 'Events and bookable times.', plugins: ['content', 'events', 'calendar'] },
  { id: 'blank', label: 'Blank', note: 'Only pages; pick other plugins yourself.', plugins: ['content'] },
];

/** Where people reach the site (step 2). Only this computer works in this version. */
export const PLACES = [
  { id: 'local', label: 'Only this computer', note: 'Free, and nothing goes out to the internet.', ready: true },
  { id: 'lan', label: 'My home network', note: 'Coming later: needs a secure local name for passkeys.', ready: false },
  { id: 'preview', label: 'Share a preview link', note: 'Coming later: a quick look only, the address changes on restart.', ready: false },
  { id: 'domain', label: 'My own domain', note: 'Coming later: through a tunnel to a domain you own.', ready: false },
  { id: 'server', label: 'A real server', note: 'Coming later: move this site to a server with the deploy guide.', ready: false },
];

export const STEPS = ['Checks', 'What', 'Where', 'Owner key', 'Plugins', 'Keys', 'Backups', 'Done'];

const ROW = { pass: 'Ready', warn: 'Worth a look', fail: 'Needs fixing' };

/** Doctor body -> {ok, rows} (unknown statuses count as failures, fail closed). */
export function checks(v) {
  const rows = (Array.isArray(v?.checks) ? v.checks : []).map((c) => {
    const status = ROW[c?.status] ? c.status : 'fail';
    return { id: String(c?.id ?? ''), status, word: ROW[status], detail: String(c?.detail ?? ''), fix: c?.fix ? String(c.fix) : '' };
  });
  return { ok: v?.ok === true && rows.length > 0 && rows.every((r) => r.status !== 'fail'), rows };
}

export const GONE = 'This setup window has closed (the site already has an owner, or Lilith restarted). Open Setup again from the tray, or sign in.';

/** One call through the gate. Throws {gone} on 404, {network} when unreachable. */
async function gate(f, token, url, method) {
  let res;
  try {
    res = await f(url, { method, headers: { accept: 'application/json', [HEADER]: token }, credentials: 'same-origin' });
  } catch {
    throw Object.assign(new Error('The site could not be reached. Is Lilith still running?'), { kind: 'network' });
  }
  if (res.status === 404) throw Object.assign(new Error(GONE), { kind: 'gone' });
  if (!res.ok) throw Object.assign(new Error('Something went wrong. Try again.'), { kind: 'http' });
  return res.json();
}

/** The gate calls, bound to one token (fetch injectable for tests). */
export function hearth(token, f = (...a) => globalThis.fetch(...a)) {
  return {
    doctor: async () => checks(await gate(f, token, URLS.doctor, 'GET')),
    owner: async () => String((await gate(f, token, URLS.owner, 'POST'))?.token ?? ''),
  };
}

/** Apply starter `id` through the shell client (CSRF, step-up prompt + retry) after the
 *  owner key. Never throws: returns the sentence step 4 shows (enabling only adds). */
export async function start(api, id) {
  try {
    const a = await api.post(`/admin/api/starters/${encodeURIComponent(id)}`, {});
    const on = [...(a?.enabled ?? []), ...(a?.already ?? [])];
    const pages = (a?.added ?? []).length;
    return `Switched on: ${on.join(', ') || 'nothing new'}. ${pages} sample page${pages === 1 ? '' : 's'} added; change the words any time.`;
  } catch (e) {
    const missing = e?.body?.missing;
    if (e?.status === 409 && Array.isArray(missing)) return `This version of Lilith does not include ${missing.join(', ')}, so nothing was switched on. Pick what you need below.`;
    return `The starter was not applied (${e?.message || 'unknown error'}). Pick what you need below.`;
  }
}
