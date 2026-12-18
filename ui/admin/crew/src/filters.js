// Crew list filters (BURN-DOUBLE-A2-05): search, tier and certificate filters over the
// roster, a CSV of members and expiry dates, and which runs are short of adults. All in the
// browser; the server still decides who may work a run. A certificate is "expired" from the
// day after its last day; on the last day it still shows under "within 30 days". Picked
// certificate filters add up (expired + within 30 days = everything to renew).
import { csv, href } from '../../reports/src/csv.js';
import { blocker, certState, SOON } from './certs.js';

/** Configured kinds `m` has no dated certificate for. The roster does not say which kinds are
 *  required, so this is "not on file", never "not allowed to work". */
export const missing = (m, kinds) => kinds.filter((k) => !m.certs.some((c) => c.kind === k.value && c.expires));

export const CERTS = [
  { value: 'expired', label: 'Expired', test: (m, st, now) => m.certs.some((c) => certState(c.expires, now) === 'expired') },
  { value: 'soon', label: `Within ${SOON} days`, test: (m, st, now) => m.certs.some((c) => certState(c.expires, now) === 'soon') },
  { value: 'missing', label: 'Not on file', test: (m, st) => missing(m, st.kinds).length > 0 },
];

/** Members matching every search word (name or phone) and the tier ('' = all). */
export function find(st, q = '', tier = '') {
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  return st.members.filter((m) => (!tier || m.tier === tier) && words.every((w) => `${m.name} ${m.phone}`.toLowerCase().includes(w)));
}

/** Chip options with a count badge per certificate filter. */
export const options = (members, st, now) => CERTS.map((f) => ({ value: f.value, label: f.label, badge: String(members.filter((m) => f.test(m, st, now)).length) }));

/** Members in any picked certificate state (no pick = all of them). */
export function pickCerts(members, st, now, picks = []) {
  const on = CERTS.filter((f) => picks.includes(f.value));
  return on.length ? members.filter((m) => on.some((f) => f.test(m, st, now))) : members;
}

const WORDS = { expired: 'expired', soon: `ends within ${SOON} days`, ok: 'valid', none: 'not on file' };
/** One row per member and certificate, the missing ones included. No phone numbers. */
export function table(members, st, now) {
  const label = (k) => st.kinds.find((x) => x.value === k)?.label ?? k;
  const rows = members.flatMap((m) => {
    const line = (what, expires, state) => [m.name, st.tiers[m.tier], what, expires, state];
    const held = m.certs.filter((c) => c.expires).map((c) => line(label(c.kind), c.expires, WORDS[certState(c.expires, now)]));
    const gone = missing(m, st.kinds).map((k) => line(k.label, '', WORDS.none));
    const all = [...held, ...gone];
    return all.length ? all : [line('', '', 'no certificates')];
  });
  return { cols: ['Member', 'Tier', 'Certificate', 'Expires', 'Status'], rows };
}
export const csvText = (members, st, now) => csv(table(members, st, now));
export const csvHref = (members, st, now) => href(table(members, st, now));

const onRun = (r, st) => r.crew.map((a) => st.members.find((m) => m.id === a.member)).filter((m) => m?.tier === 'adult');
/** Adults assigned to `r`, whatever their certificates say. */
export const assigned = (r, st) => onRun(r, st).length;
/** Adults who count on the run day: the server's number, else those no certificate blocks. */
export const ready = (r, st) => r.fit ?? onRun(r, st).filter((m) => !blocker(m, r.day)).length;
export const short = (r, st) => ready(r, st) < r.min;
/** Short-staffed runs first, each part by day; `only` keeps just the short ones. */
export function order(st, only = false) {
  const need = st.runs.filter((r) => short(r, st));
  return only ? need : [...need, ...st.runs.filter((r) => !short(r, st))];
}
