// Availability <-> the intake settings, and the calendar's day map. Settings keep the
// server's shapes (requests.days "mon,tue", requests.blackouts "a..b,c", hours.mon_open
// "HH:MM"); the panel edits a plain model and writes back only the keys it owns.
export const DAYS = ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'];
export const DAY_LABEL = { mon: 'Mon', tue: 'Tue', wed: 'Wed', thu: 'Thu', fri: 'Fri', sat: 'Sat', sun: 'Sun' };
import { choices, stopText, stops } from './tour.js';

const ISO = /^\d{4}-\d{2}-\d{2}$/;
const HM = /^([01]\d|2[0-3]):[0-5]\d$/;
const obj = (v) => (v && typeof v === 'object' && !Array.isArray(v) ? v : {});
const num = (v, lo, hi, d) => (Number.isSafeInteger(v) && v >= lo && v <= hi ? v : d);

/** Blackout text -> sorted [{from, to}] (bad parts dropped). */
export function ranges(text) {
  return String(text ?? '').split(',').map((p) => p.trim()).filter(Boolean).map((p) => {
    const [a, b = a] = p.split('..').map((x) => x.trim());
    return { from: a, to: b };
  }).filter((r) => ISO.test(r.from) && ISO.test(r.to) && r.from <= r.to).sort((x, y) => x.from.localeCompare(y.from));
}
export const rangeText = (rs) => rs.map((r) => (r.from === r.to ? r.from : `${r.from}..${r.to}`)).join(',');

/** The editable model from saved settings `v`. */
export function model(v) {
  const q = obj(obj(v).requests);
  const h = obj(obj(v).hours);
  const on = typeof q.days === 'string' ? q.days.split(',').map((d) => d.trim()) : DAYS;
  return {
    enabled: q.enabled === true,
    week: DAYS.map((d) => ({ day: d, on: on.includes(d), open: HM.test(h[`${d}_open`]) ? h[`${d}_open`] : '20:00', close: HM.test(h[`${d}_close`]) ? h[`${d}_close`] : '02:00' })),
    blackouts: ranges(q.blackouts),
    tour: stops(q.tour),
    zones: choices(typeof obj(v).tz === 'string' ? obj(v).tz : 'UTC', q.zones, stops(q.tour)),
    buffer_minutes: num(q.buffer_minutes, 0, 720, 0),
    min_hours: num(q.min_hours, 0, 24, 0),
    lead_hours: num(q.lead_hours, 0, 8760, 48),
    horizon_months: num(q.horizon_months, 1, 36, 12),
    per_day: num(q.per_day, 1, 10, 1),
    hold_days: num(q.hold_days, 1, 60, 5),
  };
}

/** Saved settings `v` with model `m` written in (other keys kept as they were). */
export function apply(v, m) {
  const base = obj(v);
  const hours = { ...obj(base.hours) };
  for (const w of m.week) {
    hours[`${w.day}_open`] = w.on ? w.open : '';
    hours[`${w.day}_close`] = w.on ? w.close : '';
  }
  const requests = {
    ...obj(base.requests),
    enabled: m.enabled,
    days: m.week.filter((w) => w.on).map((w) => w.day).join(','),
    blackouts: rangeText(m.blackouts),
    tour: stopText(m.tour),
    buffer_minutes: m.buffer_minutes,
    min_hours: m.min_hours,
    lead_hours: m.lead_hours,
    horizon_months: m.horizon_months,
    per_day: m.per_day,
    hold_days: m.hold_days,
  };
  return { ...base, hours, requests };
}

const next = (d, n = 1) => new Date(Date.parse(`${d}T00:00:00Z`) + n * 864e5).toISOString().slice(0, 10);
export const blocked = (rs, d) => rs.some((r) => r.from <= d && d <= r.to);
/** Ranges with day `d` blocked (a one-day range). */
export const block = (rs, d) => (blocked(rs, d) ? rs : ranges(rangeText([...rs, { from: d, to: d }])));
/** Ranges with day `d` free again (a range through it is split). */
export function unblock(rs, d) {
  const out = [];
  for (const r of rs) {
    if (!(r.from <= d && d <= r.to)) out.push(r);
    else {
      if (r.from < d) out.push({ from: r.from, to: next(d, -1) });
      if (d < r.to) out.push({ from: next(d), to: r.to });
    }
  }
  return out;
}

/** "YYYY-MM-DD" for epoch `ms` in zone `tz`. */
export function local(ms, tz = 'UTC') {
  try {
    return new Intl.DateTimeFormat('en-CA', { timeZone: tz, year: 'numeric', month: '2-digit', day: '2-digit' }).format(ms);
  } catch {
    return new Date(ms).toISOString().slice(0, 10);
  }
}

/** Calendar entries: accepted and held requests, gigs, blocked days in [from, to]. */
export function entries(reqs, gigs, rs, from, to) {
  const out = [];
  for (const r of reqs) if (r.status === 'accepted' || r.status === 'held') out.push({ day: r.day || local(r.start_ms, r.tz), kind: r.status, label: r.name || r.email, id: r.id, ms: r.start_ms });
  for (const g of gigs) out.push({ day: local(g.starts_at, g.tz), kind: 'gig', label: g.title, id: g.id, ms: g.starts_at });
  for (const r of rs) for (let d = r.from < from ? from : r.from; d <= r.to && d <= to; d = next(d)) out.push({ day: d, kind: 'blocked', label: 'Blocked', id: `b-${d}`, ms: Date.parse(`${d}T00:00:00Z`) });
  return out.filter((e) => e.day >= from && e.day <= to).sort((a, b) => a.day.localeCompare(b.day) || a.ms - b.ms);
}
export const days = (es) => [...new Set(es.map((e) => e.day))].join(',');
export { next as addDays };
