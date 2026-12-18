// Busy times from the owner's own calendar (calendar plugin, ics-in). The server keeps the
// private address sealed and never sends it back; the panel only sees how the sync went.
// GET    /p/calendar/admin/import -> {set, state, last_good_ms, last_try_ms, error, count, hosts}
// PUT    /p/calendar/admin/import {url} (calendar.manage + step-up) -> same; 422 {why} = bad address
// DELETE /p/calendar/admin/import (calendar.manage + step-up) -> same, set false
import { need } from './api.js';

export const IMPORT = '/p/calendar/admin/import';
const STATES = ['off', 'ok', 'stale', 'failing'];
const int = (v) => (Number.isSafeInteger(v) ? v : 0);
const str = (v) => (typeof v === 'string' ? v : '');

/** The answer as the card keeps it (unknown state reads as off). */
export function health(v) {
  const state = STATES.includes(v?.state) ? v.state : 'off';
  const hosts = Array.isArray(v?.hosts) ? v.hosts.filter((h) => typeof h === 'string') : [];
  return { set: v?.set === true, state, good: int(v?.last_good_ms), tried: int(v?.last_try_ms), error: str(v?.error), count: int(v?.count), hosts };
}

export const readImport = async (api) => health(await need(api).get(IMPORT));
export const setImport = async (api, url) => health(await need(api).put(IMPORT, { url: String(url).trim() }));
export async function clearImport(api) {
  if (!api?.del) throw new Error('The admin connection is not ready.');
  return health(await api.del(IMPORT));
}

/** "just now", "5 minutes ago", "3 hours ago", "2 days ago". */
export function ago(ms, now = Date.now()) {
  const m = Math.max(0, Math.round((now - ms) / 6e4));
  if (m < 1) return 'just now';
  const [n, u] = m < 60 ? [m, 'minute'] : m < 2880 ? [Math.round(m / 60), 'hour'] : [Math.round(m / 1440), 'day'];
  return `${n} ${u}${n === 1 ? '' : 's'} ago`;
}

/** One plain line for where the sync stands. */
export function line(h, now = Date.now()) {
  if (!h.set) return 'No calendar connected. Every open day follows your availability only.';
  const busy = `${h.count} busy ${h.count === 1 ? 'time' : 'times'}`;
  if (h.state === 'ok') return `Last synced ${ago(h.good, now)}: ${busy} close those days.`;
  if (h.state === 'stale') return `Last good sync ${ago(h.good, now)}. Still using its ${busy} until a sync works again.`;
  return h.tried ? 'Saved, but the calendar could not be read yet.' : 'Saved. The first sync runs within 10 minutes.';
}

/** Words for a refused save or remove. */
export function busyWhy(e, fallback) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 403) return 'Your role cannot change the calendar (needs calendar.manage).';
  if (e?.status === 404) return 'The calendar is not on for this site.';
  if (e?.status === 422) return `That address will not work: ${str(e?.body?.why) || 'check it and paste it again'}.`;
  return fallback(e);
}
