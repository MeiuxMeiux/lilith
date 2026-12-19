// Account API, mocked until the auth routes land. Shapes follow lilith-auth:
//   devices  (A2-03): DeviceInfo {.., established_by}; AddLink {id, link, svg, expires_ms}
//   sessions (A2-04): SessionInfo {id, label, created_ms, last_seen_ms} (+ `current` flag)
//   setup    (A2-05): Minted invite {id, token, expires_ms}; RecoveryCodes {set, codes}
//   hecate   (W3-02): ways-in {count, passkeys, passphrase, recovery_left, health, policy}
// `api` is the shell's client: CSRF header on every write, and a 401 step-up hint opens
// the shell's passkey prompt and retries once. Nothing here touches web storage.

export const BASE = '/admin/api/account';
export const URLS = {
  devices: `${BASE}/devices`,
  device: (id) => `${BASE}/devices/${encodeURIComponent(id)}`,
  link: `${BASE}/devices/link`,
  addBegin: `${BASE}/devices/add/begin`,
  addFinish: `${BASE}/devices/add/finish`,
  sessions: `${BASE}/sessions`,
  session: (id) => `${BASE}/sessions/${encodeURIComponent(id)}`,
  recovery: `${BASE}/recovery`,
  waysIn: `${BASE}/ways-in`,
  passphrase: `${BASE}/passphrase`,
  passSwitch: '/admin/api/settings/passphrase',
  people: '/admin/api/users',
  role: (id) => `/admin/api/users/${encodeURIComponent(id)}/role`,
  user: (id) => `/admin/api/users/${encodeURIComponent(id)}`,
  invites: '/admin/api/invites',
  origins: '/admin/api/origins',
};

/** Path the invite link opens; the token rides in the fragment (add links come whole from the server). */
export const LINK_PATHS = { invite: '/admin/invite#' };
export const linkFor = (kind, token, origin = globalThis.location?.origin ?? '') => `${origin}${LINK_PATHS[kind]}${token}`;

// The server's stable error codes (crates/lilith-auth devices/http.rs, setup/error.rs),
// in plain language. Shown verbatim to the user.
export const REASONS = {
  last_passkey: 'This is your only passkey. Add another passkey first, so you are never locked out.',
  unknown_device: 'That passkey was already removed.',
  bad_label: 'A label is 1 to 64 characters, with no control characters.',
  link_used: 'That add link was already used.',
  link_expired: 'That add link expired. Create a new one.',
  forbidden: 'Your role does not allow this.',
  bad_ttl: 'An invite lasts between 1 minute and 30 days.',
  owner_invite: 'An invite cannot grant the owner role.',
  unknown_role: 'That role does not exist.',
  unknown_user: 'That person was already removed.',
  self: 'You cannot remove yourself.',
  passkey_rejected: 'The passkey was not accepted. Try again.',
  too_short: 'That passphrase is too short.',
  passphrase_off: 'The site owner has switched passphrase sign-in off.',
  last_way_in: 'This passphrase is your only way in. Add a passkey first, then remove it.',
  bad_origin: 'Enter the full address exactly as the browser shows it on that site: https, a domain, no path (only localhost may use plain http). Quick tunnel names are refused.',
  ephemeral_origin: 'Quick tunnel addresses change on every start, so a passkey made there would stop working. Use a named domain.',
};

// The shell's ApiError carries the HTTP status; each action's statuses map 1:1 onto the
// server's codes (devices/http.rs), so the reason is the server's, not a guess.
const BY_STATUS = {
  remove: { 409: 'last_passkey', 404: 'unknown_device', 403: 'forbidden' },
  label: { 400: 'bad_label', 404: 'unknown_device', 403: 'forbidden' },
  add: { 400: 'passkey_rejected', 403: 'forbidden', 410: 'link_expired' },
  role: { 403: 'forbidden', 404: 'unknown_role' },
  removeUser: { 403: 'forbidden', 404: 'unknown_user' },
  invite: { 400: 'bad_ttl', 403: 'forbidden', 404: 'unknown_role' },
  passphrase: { 400: 'too_short', 403: 'passphrase_off', 409: 'last_way_in' },
  passSwitch: { 403: 'forbidden' },
  origin: { 400: 'bad_origin', 403: 'forbidden' },
};

/** Quick-tunnel names change on every start; the server refuses them too (400). */
export const ephemeral = (origin) => /\.trycloudflare\.com$/i.test(String(origin ?? ''));

/** Plain-language reason for a failed `action`. */
export function reason(err, action) {
  const code = err?.code ?? BY_STATUS[action]?.[err?.status];
  return REASONS[code] ?? err?.message ?? 'Something went wrong. Try again.';
}

const list = (v, k) => (Array.isArray(v?.[k]) ? v[k] : []);

/** Roles the actor may hand out: never owner, and only roles whose every permission
 *  the actor holds (an owner holds all). The server re-checks live. */
export function assignable(roles, me) {
  const mine = new Set(me?.perms ?? []);
  const owner = me?.role === 'owner';
  return roles.filter((r) => r.name !== 'owner' && (owner || (r.perms ?? []).every((p) => mine.has(p))));
}

export function account(api) {
  return {
    devices: async () => list(await api.get(URLS.devices), 'devices'),
    label: (id, label) => api.put(URLS.device(id), { label }),
    remove: (id) => api.del(URLS.device(id)),
    link: () => api.post(URLS.link, {}),
    addBegin: () => api.post(URLS.addBegin, {}),
    addFinish: (body) => api.post(URLS.addFinish, body),
    sessions: async () => list(await api.get(URLS.sessions), 'sessions'),
    revoke: (id) => api.del(URLS.session(id)),
    people: async () => {
      const v = await api.get(URLS.people);
      return { me: v?.me ?? {}, roles: list(v, 'roles'), users: list(v, 'users') };
    },
    setRole: (id, role) => api.put(URLS.role(id), { role }),
    removeUser: (id) => api.del(URLS.user(id)),
    invite: (role, ttl_ms) => api.post(URLS.invites, { role, ttl_ms }),
    recovery: () => api.post(URLS.recovery, {}),
    waysIn: () => api.get(URLS.waysIn),
    setPassphrase: (passphrase) => api.put(URLS.passphrase, { passphrase }),
    removePassphrase: () => api.del(URLS.passphrase),
    passSwitch: () => api.get(URLS.passSwitch),
    setPassSwitch: (passphrase) => api.put(URLS.passSwitch, { passphrase }),
    origins: () => api.get(URLS.origins),
    addOrigin: (origin) => api.post(URLS.origins, { origin }),
  };
}

export const DAY = 24 * 60 * 60 * 1000;
export const EXPIRY = [
  { value: String(60 * 60 * 1000), label: '1 hour' },
  { value: String(DAY), label: '1 day' },
  { value: String(7 * DAY), label: '7 days' },
  { value: String(30 * DAY), label: '30 days' },
];

/** Health 0-100 -> a plain word for the meter (the number is announced too). */
export const healthWord = (n) => (n >= 80 ? 'Strong' : n >= 40 ? 'Fair' : 'Weak');

export const when = (v) => {
  const d = new Date(typeof v === 'number' ? v : String(v ?? ''));
  return Number.isNaN(d.getTime()) ? 'never' : d.toLocaleString();
};
