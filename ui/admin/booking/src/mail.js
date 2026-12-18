// The mail each action sends, previewed and editable before it goes. Templates are plain
// text with the request's name and date filled in (fill.js: the owner's saved mail words,
// else the defaults); the owner may still edit the result before it goes. Sending goes
// through the mail plugin's boxes compose (test mode holds it), from the `booking` address
// when there is one, else the first address. No mailbox = no mail, the action still stands.
import { fill, words } from './fill.js';

const BOXES = '/p/mail/admin/boxes';

/** "Saturday, 14 March 2026" in the request's own zone. */
export function day(ms, tz = 'UTC') {
  try {
    return new Intl.DateTimeFormat('en-GB', { timeZone: tz, weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }).format(ms);
  } catch {
    return new Date(ms).toISOString().slice(0, 10);
  }
}

/** "8:00 PM Mountain time" for epoch `ms` in the venue zone `tz` (DS-109: the zone is
 * named so a touring stop never reads as the owner's time). */
export function when(ms, tz = 'UTC') {
  try {
    const f = new Intl.DateTimeFormat('en-US', { timeZone: tz, hour: 'numeric', minute: '2-digit', timeZoneName: 'longGeneric' });
    const p = f.formatToParts(ms);
    const time = p.filter((x) => x.type !== 'timeZoneName').map((x) => x.value).join('').trim();
    const name = (p.find((x) => x.type === 'timeZoneName')?.value || tz).replace(/ Time$/, ' time');
    return `${time} ${name}`.replace(/\s+/g, ' ');
  } catch {
    return '';
  }
}

const first = (name) => String(name || '').trim().split(/\s+/)[0] || 'there';

/** Subject and body for an action on request `r` (accept, hold, decline, cancel, reply):
 * the saved mail words `o.words` (DS-111, fill.js) else the plain defaults, filled in. */
export function template(action, r, o = {}) {
  const vars = { first: first(r.name), date: day(r.start_ms, r.tz), time: when(r.start_ms, r.tz), zone: r.tz || 'UTC', hold_days: o.hold_days ?? 5, venue: r.details?.venue || '' };
  const w = words(action, o.words);
  return { subject: fill(w.subject, vars), text: fill(w.text, vars) };
}

const key = () => (globalThis.crypto?.randomUUID?.() ?? `${Date.now()}-${Math.random()}`).slice(0, 64);

/** The sending address id: `booking` first, else the first one; 0 when mail has none. */
export async function from(api) {
  try {
    const items = (await api.get(`${BOXES}/addresses`))?.items;
    const all = Array.isArray(items) ? items : [];
    const pick = all.find((a) => a?.local_part === 'booking') ?? all[0];
    return Number.isSafeInteger(pick?.id) ? pick.id : 0;
  } catch (e) {
    if ([403, 404].includes(e?.status)) return 0;
    throw e;
  }
}

/** Send `m` ({subject, text}) to the request's address. Resolves to the words to show. */
export async function send(api, r, m) {
  const address_id = await from(api);
  if (!address_id) return 'No mailbox is set up, so no mail went.';
  const out = await api.post(`${BOXES}/compose`, { idem_key: key(), address_id, to: r.email, subject: m.subject.slice(0, 300), text: m.text.slice(0, 20000) });
  return out?.status === 'held' ? 'Mail held, not sent (test mode).' : 'Mail sent.';
}
