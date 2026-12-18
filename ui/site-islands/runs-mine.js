// "Your seats" island (DD-50) over `<section data-island="runs-mine" data-csrf [data-cutoff]>`
// on /me: the signed-in guardian's seats (GET me/seats), named by trip (GET runs) and kid
// (GET me), newest trip first, each with plain state words. A live seat on a trip still ahead
// gets Cancel; the choice follows the 48 h policy (ADDENDUM §4, lilith cancel_pick): at least
// `data-cutoff` hours (default 48) before the trip = refund or credit, the guardian picks;
// inside it = credit only; an unpaid seat just goes back. The server stays the judge: a refund
// it no longer offers (the clock crossed the cutoff) comes back as plain words, nothing changed.
import { call, me, money, run as clean } from './runs-api.js';
import { h, status } from './household-ui.js';

const LIVE = ['held', 'pending_checks', 'confirmed'];
const WORDS = { held: 'Held, not paid yet', pending_checks: 'Booked, a check is still open', confirmed: 'Booked',
  cancelled: 'Cancelled', refunded: 'Cancelled, refunded', credited: 'Cancelled, credit added', no_show: 'Missed the trip', waitlist: 'On the waitlist' };
const HOUR = 3_600_000;
// A run with no title of its own is named by its day in runs-api; the date already follows, so say Trip.
const name = (r) => (r?.title && !/^\d{4}-\d{2}-\d{2}$/.test(r.title) ? r.title : 'Trip');
const when = (r) => (r?.starts ? new Intl.DateTimeFormat('en-US', { weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit', timeZone: r.tz || 'UTC' }).format(r.starts) : 'Date to be set');

/** What a cancel may give now: 'release' (unpaid), 'choice' (refund or credit), 'credit', or null. */
export function offer(seat, trip, now, cutoff = 48) {
  if (!LIVE.includes(seat.state) || !trip || trip.starts <= now) return null;
  if (!(seat.paid_cents > 0)) return 'release';
  return trip.starts - now >= cutoff * HOUR ? 'choice' : 'credit';
}

/** Plain words for what a finished cancel did. */
export const result = (o) => (o?.refund_cents > 0 ? `Cancelled. ${money(o.refund_cents)} goes back to you.`
  : o?.credit_cents > 0 ? `Cancelled. ${money(o.credit_cents)} credit is on your account for the next trip.` : 'Cancelled. The seat went back.');

export default async function mine(el, { now = () => Date.now() } = {}) {
  if (el.dataset.ready) return null;
  el.dataset.ready = '1';
  const cutoff = Number(el.dataset.cutoff) > 0 ? Number(el.dataset.cutoff) : 48;
  const say = el.querySelector('.li-hh-status') || el.appendChild(status());
  const [s, a, m] = await Promise.all([call(el, 'GET', 'me/seats'), call(el, 'GET', 'runs'), me(el)]);
  if (s.t) { el.dataset.state = 'refused'; say.textContent = s.t; return null; }
  const trips = new Map((Array.isArray(a.j) ? a.j : []).filter((r) => r && r.id).map((r) => [String(r.id), clean(r)]));
  const kids = new Map((Array.isArray(m.j?.dependents) ? m.j.dependents : []).map((d) => [String(d.id), String(d.display_name || 'Your kid').slice(0, 60)]));
  const seats = (Array.isArray(s.j) ? s.j : []).filter((x) => x && x.id);
  const list = h('ul', { className: 'li-runs-mine' });
  const paint = () => {
    list.replaceChildren(...seats
      .sort((x, y) => (trips.get(y.run)?.starts || 0) - (trips.get(x.run)?.starts || 0))
      .map((x) => row(x)));
    if (!seats.length) list.append(h('li', { className: 'li-hh-help' }, 'No seats yet. ', h('a', { href: '/trips', textContent: 'See the trips' }), '.'));
  };
  const row = (x) => {
    const t = trips.get(x.run), kid = kids.get(x.dependent) || 'Your kid';
    const li = h('li', { className: 'li-hh-row', attrs: { 'data-seat': x.id } },
      h('strong', { textContent: `${kid}: ${name(t)}` }), h('span', { textContent: ` ${when(t)}. ` }),
      h('span', { className: 'li-hh-tag', textContent: WORDS[x.state] || x.state }));
    const can = offer(x, t, now(), cutoff);
    if (!can) return li;
    const go = async (want) => {
      li.querySelectorAll('button').forEach((b) => (b.disabled = true));
      const r = await call(el, 'POST', `seats/${encodeURIComponent(x.id)}/cancel`, want ? { want } : {});
      if (r.t) {
        say.textContent = r.code === 'invalid' && want === 'refund' ? `It is now inside ${cutoff} hours of the trip, so a refund is not offered. You can still cancel for credit.` : r.t;
        li.querySelectorAll('button').forEach((b) => (b.disabled = false));
        return;
      }
      Object.assign(x, r.j || {}, { state: r.j?.state || 'cancelled' });
      say.textContent = result(r.j);
      paint();
    };
    const btn = (text, want, quiet) => h('button', { type: 'button', className: `li-hh-btn${quiet ? ' li-hh-quiet' : ''}`, textContent: text, onclick: () => go(want) });
    const rule = can === 'choice' ? `More than ${cutoff} hours away: cancel for a refund or keep it as credit, your pick.`
      : can === 'credit' ? `Inside ${cutoff} hours: a cancel gives credit for a later trip, not a refund.` : 'Not paid yet: cancelling gives the seat back.';
    li.append(h('p', { className: 'li-hh-help', textContent: rule }),
      ...(can === 'choice' ? [btn('Cancel for a refund', 'refund'), btn('Cancel for credit', 'credit', true)]
        : can === 'credit' ? [btn('Cancel for credit', 'credit', true)] : [btn('Give the seat back', null, true)]));
    return li;
  };
  paint();
  el.replaceChildren(h('h2', { textContent: 'Your seats' }), say, list); // the signed-out line goes
  el.dataset.state = 'ready';
  return { list };
}
