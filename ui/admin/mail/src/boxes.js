// Mailboxes admin endpoints (plugin mounted at /p/mail; mocked in tests). The contract the
// panel expects from the mail plugin's boxes routes. Every call goes through the shell
// client (CSRF on writes, StepUp 401 -> passkey prompt + one retry). A server without
// the routes answers 404 on /addresses and the inbox keeps its flat list.
// GET  /admin/boxes/addresses -> { domain, test_mode, items: [{id, local_part, display_name,
//        mode, signature, catch_all, unread, forwards: [{id, target, verified}]}] }
// POST /admin/boxes/addresses {local_part, display_name, mode}        -> { id }
// POST /admin/boxes/addresses/:id {mode?, display_name?, signature?}  -> { id }
// POST /admin/boxes/addresses/:id/forwards {target} -> { id, verified } (token mail is
//        held unless the target is allowlisted in test mode)
// GET  /admin/boxes/threads[?address=id][&before=id] -> { items: [{id, address_id, subject,
//        counterpart, state, unread, count, last_ms}], next_before }
// GET  /admin/boxes/threads/:id -> { id, address_id, subject, counterpart, state, messages:
//        [{id, direction, from, to, subject, text, html, at_ms, status, reason,
//          attachments: [{id, name, content_type, size, refused}]}] }
//        (`html` is the server-sanitized HTML part or ''; `status` only on out messages)
// POST /admin/boxes/threads/:id/reply {idem_key, text}   -> { id, status, reason }
// POST /admin/boxes/compose {idem_key, address_id, to, subject, text} -> { id, status, reason }
import { BASE, need } from './api.js';

export const MODES = [
  { value: 'inbox', label: 'Inbox' },
  { value: 'forward', label: 'Forward' },
  { value: 'both', label: 'Both' },
];
const B = `${BASE}/boxes`;
const int = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const mode = (v) => (MODES.some((m) => m.value === v) ? v : 'inbox');
const id = (n) => {
  if (!Number.isSafeInteger(n) || n <= 0) throw new Error('That item id is not valid.');
  return n;
};

const fwd = (f) => ({ id: int(f?.id), target: str(f?.target), verified: f?.verified === true });
const addr = (a) => ({
  id: int(a?.id),
  local: str(a?.local_part),
  display: str(a?.display_name),
  mode: mode(a?.mode),
  signature: str(a?.signature),
  catchAll: a?.catch_all === true,
  unread: int(a?.unread),
  forwards: list(a?.forwards).map(fwd),
});

/** The addresses, or null when this server has no mailboxes routes (404). */
export async function addresses(api) {
  try {
    const d = await need(api).get(`${B}/addresses`);
    return { domain: str(d?.domain), testMode: d?.test_mode === true, items: list(d?.items).map(addr).filter((a) => a.id) };
  } catch (e) {
    if (e?.status === 404) return null;
    throw e;
  }
}

/** Local part rules the server enforces too: lower-case letters, digits, dot, dash. */
export function localError(v) {
  if (!v) return 'Enter the part before the @.';
  if (!/^[a-z0-9]([a-z0-9.-]{0,62}[a-z0-9])?$/.test(v) || v.includes('..')) return 'Use lower-case letters, digits, dots and dashes.';
  return '';
}

export async function createAddress(api, local, display, m) {
  const d = await need(api).post(`${B}/addresses`, { local_part: local, display_name: display, mode: mode(m) });
  return id(d?.id);
}

export async function updateAddress(api, n, patch) {
  await need(api).post(`${B}/addresses/${id(n)}`, patch);
}

export async function addForward(api, n, target) {
  const d = await need(api).post(`${B}/addresses/${id(n)}/forwards`, { target });
  return fwd({ ...d, target });
}

const thr = (t) => ({
  id: int(t?.id),
  address: int(t?.address_id),
  subject: str(t?.subject),
  counterpart: str(t?.counterpart),
  state: str(t?.state),
  unread: int(t?.unread),
  count: int(t?.count),
  at: int(t?.last_ms),
});

export async function threads(api, address = 0, before = 0) {
  const q = [address ? `address=${id(address)}` : '', before ? `before=${id(before)}` : ''].filter(Boolean).join('&');
  const d = await need(api).get(`${B}/threads${q ? `?${q}` : ''}`);
  return { items: list(d?.items).map(thr).filter((t) => t.id), next: int(d?.next_before) };
}

const att = (a) => ({ id: int(a?.id), name: str(a?.name), type: str(a?.content_type), size: int(a?.size), refused: str(a?.refused) });
const msg = (m) => ({
  id: int(m?.id),
  out: m?.direction === 'out',
  from: str(m?.from),
  to: str(m?.to),
  subject: str(m?.subject),
  text: str(m?.text),
  html: str(m?.html),
  at: int(m?.at_ms),
  status: str(m?.status),
  reason: str(m?.reason),
  attachments: list(m?.attachments).map(att),
});

export async function thread(api, n) {
  const d = await need(api).get(`${B}/threads/${id(n)}`);
  return { ...thr(d), messages: list(d?.messages).map(msg) };
}

const sent = (d) => ({ id: int(d?.id), status: str(d?.status), reason: str(d?.reason) });

export async function reply(api, n, idemKey, text) {
  return sent(await need(api).post(`${B}/threads/${id(n)}/reply`, { idem_key: idemKey, text }));
}

export async function composeFrom(api, body) {
  return sent(await need(api).post(`${B}/compose`, { ...body, address_id: id(body.address_id) }));
}

/** Plain words for a queued / held answer. */
export function sentNote(r) {
  if (r.status === 'held') return `Held, not sent${r.reason ? `: ${r.reason}` : ''}. Test mode only sends to allowlisted addresses.`;
  return r.status === 'queued' ? 'Queued to send.' : `Saved as ${r.status || 'unknown'}.`;
}
