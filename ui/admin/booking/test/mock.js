// Mock booking server (fixture product "Nocturne"): intake requests, intake settings,
// events and the mail boxes compose. Requests go through the shell's real admin client.
// `clash`: accept answers 409 intake.taken unless override is sent; `denied`: all 403;
// `readOnly`: actions 403; `noMail`: the boxes routes 404; `feed`: the feed-token answer
// (200 = a fresh private link each mint, or a status: 403 / 404); `zone`: the venue zone the
// booking setup answers (BK-09; switch/undo keep a trail, newest first). `detail`: the status
// of GET .../{id} (200, 403, 404); r1 has a full log, a change and a text, the rest bare logs.
// Every POST action (note too) appends a log row, so Details reads back what was written.
// `extra`: more request rows; `fail`: ids whose actions answer 409 intake.illegal.
// correct makes c1, c2.. and cancels the old row (clash: 409 until override); undo-change
// restores it, or answers 422 when `undoGone`. `imp`: the import status (200, 403, 404); a
// PUT of a non-https address answers 422 {why}; set/clear flip `s.imp`.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const B = '/p/intake/admin/requests';
export const S = '/admin/api/plugins/intake/settings';
export const FEED = '/p/calendar/admin/feed-token';
export const IMP = '/p/calendar/admin/import';
const DAY = 864e5;
export const NOW = Date.now();
const iso = (ms) => new Date(ms).toISOString().slice(0, 10);
const row = (o) => ({ details: {}, source: 'site', flagged: false, end_ms: o.start_ms + 5 * 36e5, tz: 'UTC', hold_until_ms: 0, override_ok: false, created_ms: 1, day: iso(o.start_ms), ...o });
export const ASK = row({ id: 'r1', email: 'ada@nocturne.test', name: 'Ada Lane', start_ms: NOW + 20 * DAY, status: 'new', details: { venue: 'The Vault', city: 'Leeds', message: 'Wedding, 120 guests.', phone: '+44 7700 900123', guests: '120', budget: '£900' } });
export const HELD = row({ id: 'r2', email: 'bo@nocturne.test', name: 'Bo Reed', start_ms: NOW + 30 * DAY, status: 'held', hold_until_ms: NOW + 4 * DAY });
export const BOOKED = row({ id: 'r3', email: 'cy@nocturne.test', name: 'Cy Moss', start_ms: NOW + 10 * DAY, status: 'accepted' });
export const GIG = { id: 'e1', title: 'Nocturne Fridays', starts_at: NOW + 5 * DAY, tz: 'UTC', status: 'announced', public: true };
export const SAVED = { tz: 'UTC', requests: { enabled: true, days: 'fri,sat', blackouts: '', hold_days: 5, per_day: 1 }, hours: { fri_open: '21:00', fri_close: '03:00' } };
export const SETUP = '/p/intake/admin/booking/setup';
const P = {
  'request-confirm': { title: 'Requests you confirm', sentence: 'People ask for a date and you say yes, no, or hold it for them.', alts: ['charter-hourly', 'group-party'] },
  'charter-hourly': { title: 'Whole charter by the hour', sentence: 'Book the whole thing at $150 an hour, at least 4 hours.', alts: ['request-confirm'] },
  'group-party': { title: 'Group bookings', sentence: 'One person books for a party of 2 to 20 people.', alts: ['request-confirm'] },
};
const cur = (id) => ({ id, title: P[id].title, sentence: P[id].sentence });
function setupRoute(s, u, method, body) {
  const now = s.trail[0]?.preset ?? 'request-confirm';
  if (method === 'GET') return json({ current: { ...cur(now), mode: 'request' }, zone: s.zone, alternatives: P[now].alts.map((id) => ({ ...cur(id), why: `Why ${id}` })), history: s.trail.map((t, i) => ({ seq: i, kind: t.kind, title: P[t.preset].title, actor: 'nocturne-admin', at_ms: 1 })), can_undo: s.trail.length > 0 });
  if (s.readOnly) return json({ error: 'forbidden' }, 403);
  if (u === SETUP && !P[now].alts.includes(body.to)) return json({ error: 'intake.invalid' }, 422);
  const to = u === SETUP ? body.to : (s.trail[1]?.preset ?? 'request-confirm');
  s.trail.unshift({ kind: u === SETUP ? 'switch' : 'undo', preset: to });
  return json({ current: cur(to) });
}
/** `n` more open requests: name Guest i, venue Hall i, created in order. */
export const many = (n) => Array.from({ length: n }, (_, i) => row({ id: `m${i}`, email: `g${i}@nocturne.test`, name: `Guest ${i}`, start_ms: NOW + (40 + i) * DAY, status: 'new', created_ms: 100 + i, details: { venue: `Hall ${i}`, city: i % 2 ? 'York' : 'Hull' } }));
export const LOG = [
  { seq: 1, request_id: 'r1', action: 'submit', from: null, to: 'new', actor: 'public', note: '', override_ok: false, at_ms: NOW - 2 * DAY },
  { seq: 2, request_id: 'r1', action: 'note', from: 'new', to: 'new', actor: 'nocturne-admin', note: '<b>Call back</b> after 6', override_ok: false, at_ms: NOW - DAY },
];
export const CHANGES = [{ seq: 1, kind: 'reschedule', from_id: 'r0', to_id: 'r1', prior: '{}', lines: [{ field: 'start', from: '2027-01-01 21:00', to: '2027-01-08 21:00' }], actor: 'nocturne-admin', note: 'Moved a week', undo_until_ms: 0, at_ms: NOW - DAY }];
export const THREAD = [{ seq: 1, request_id: 'r1', dir: 'in', channel: 'sms', body: 'Is the 8th ok?', at_ms: NOW - DAY }];
const NEXT = { hold: 'held', accept: 'accepted', decline: 'declined', cancel: 'cancelled' };

export function server({ clash = false, short = false, denied = false, readOnly = false, noMail = false, feed = 200, zone = 'America/New_York', detail = 200, extra = [], fail = [], undoGone = false, undoTaken = false, imp = 200 } = {}) {
  const s = { fixes: 0, undo: {}, log: { r1: structuredClone(LOG) }, zone, readOnly, trail: [], mints: 0, calls: [], imp: false, requests: [ASK, HELD, BOOKED, ...extra], values: structuredClone(SAVED), sent: [] };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' && init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, body });
    if (denied) return json({ error: 'forbidden' }, 403);
    if (u === SETUP || u === `${SETUP}/undo`) return setupRoute(s, u, method, body);
    if (u === B) return json({ requests: s.requests });
    if (u === S && method === 'GET') return json({ schema: {}, values: s.values });
    if (u === S && method === 'PUT') return (s.values = body.settings), json({ ok: true });
    if (u === '/p/events/admin/events') return json({ events: [GIG] });
    const d = /^\/p\/intake\/admin\/requests\/([^/]+)(\/changes|\/thread)?$/.exec(u);
    if (d && method === 'GET') {
      const r = s.requests.find((x) => x.id === decodeURIComponent(d[1]));
      if (!d[2] && detail !== 200) return json({ error: detail === 403 ? 'forbidden' : 'intake.unknown' }, detail);
      if (!r) return json({ error: 'intake.unknown' }, 404);
      if (d[2] === '/changes') return json({ changes: r.id === 'r1' ? CHANGES : [] });
      if (d[2] === '/thread') return json({ thread: r.id === 'r1' ? THREAD : [] });
      return json({ request: r, log: s.log[r.id] ?? [{ seq: 1, request_id: r.id, action: 'submit', from: null, to: 'new', actor: 'public', note: '', override_ok: false, at_ms: 1 }] });
    }
    const c = /^\/p\/intake\/admin\/requests\/([^/]+)\/(correct|undo-change)$/.exec(u);
    if (c && method === 'POST') {
      if (readOnly) return json({ error: 'forbidden' }, 403);
      const r = s.requests.find((x) => x.id === c[1]);
      const set = (id, status) => (s.requests = s.requests.map((x) => (x.id === id ? { ...x, status } : x)));
      if (c[2] === 'undo-change') {
        if (undoTaken) return json({ error: 'intake.taken' }, 409);
        if (undoGone || !s.undo[r.id]) return json({ error: 'intake.invalid' }, 422);
        const { old, status } = s.undo[r.id];
        return set(r.id, 'cancelled'), set(old, status), json({ id: old });
      }
      if (clash && !body.override) return json({ error: 'intake.taken' }, 409);
      const id = `c${++s.fixes}`;
      s.undo[id] = { old: r.id, status: r.status };
      set(r.id, 'cancelled');
      s.requests = [...s.requests, { ...r, id, start_ms: body.start_ms ?? r.start_ms, end_ms: body.end_ms ?? r.end_ms, details: body.details ?? r.details }];
      return json({ id });
    }
    const m = /^\/p\/intake\/admin\/requests\/([^/]+)\/([a-z]+)$/.exec(u);
    if (m && method === 'POST') {
      if (readOnly) return json({ error: 'forbidden' }, 403);
      if (fail.includes(m[1])) return json({ error: 'intake.illegal' }, 409);
      if (clash && m[2] === 'accept' && !body.override) return json({ error: 'intake.taken' }, 409);
      if (short && m[2] === 'accept' && !body.override_short) return json({ error: 'intake.too_short' }, 422);
      const r = s.requests.find((x) => x.id === m[1]);
      const status = NEXT[m[2]] ?? r.status;
      s.requests = s.requests.map((x) => (x.id === r.id ? { ...x, status } : x));
      const log = (s.log[r.id] ??= []);
      log.push({ seq: log.length + 1, request_id: r.id, action: m[2], from: r.status, to: status, actor: 'nocturne-admin', note: body.note ?? '', override_ok: !!body.override, at_ms: NOW });
      return json({ status });
    }
    if (u === IMP) {
      if (imp !== 200) return json({ error: imp === 403 ? 'forbidden' : 'not_found' }, imp);
      if (method === 'PUT' && !body.url.startsWith('https://')) return json({ error: 'invalid', why: 'the address must start with https://' }, 422);
      if (method !== 'GET') s.imp = method === 'PUT';
      const on = s.imp && { state: 'ok', last_good_ms: NOW - 5 * 6e4, last_try_ms: NOW - 5 * 6e4, count: 3 };
      return json({ set: !!s.imp, state: 'off', last_good_ms: 0, last_try_ms: 0, error: '', count: 0, hosts: ['calendar.google.com', 'p01-caldav.icloud.com'], ...on });
    }
    if (u === FEED && method === 'POST') {
      if (feed !== 200) return json({ error: feed === 403 ? 'forbidden' : 'not_found' }, feed);
      const path = `/p/calendar/feed/tok${++s.mints}.ics`;
      return json({ path, url: `https://nocturne.test${path}` });
    }
    if (u.startsWith('/p/mail/admin/boxes/') && noMail) return json({ error: 'not_found' }, 404);
    if (u === '/p/mail/admin/boxes/addresses') return json({ items: [{ id: 7, local_part: 'hello' }, { id: 9, local_part: 'booking' }] });
    if (u === '/p/mail/admin/boxes/compose') return s.sent.push(body), json({ id: 1, status: 'held', reason: 'test mode' });
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  s.last = (url) => [...s.calls].reverse().find((c) => c.method !== 'GET' && c.url === url)?.body;
  return s;
}
