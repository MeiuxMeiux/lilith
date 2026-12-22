// Day grid for the booking island (booking.js): GET /p/intake/availability pages of 62 days
// as a Monday-first grid of buttons. An open day is a radio; a closed one stays focusable
// with aria-disabled and its reason in the label, and a press says why instead of picking.
export const DAYS = '/p/intake/availability';
export const SPAN = 62;
export const WHY = {
  busy: 'Already booked that day.',
  blocked: 'Not taking bookings that day.',
  closed: 'Not taking bookings that weekday.',
  too_soon: 'Too soon to book: pick a later day.',
  too_far: 'Too far ahead to book yet.',
};

/** Refusal code (or bare status) -> [field it is about, text]. */
export const ERR = {
  'intake.taken': ['date', WHY.busy], 'intake.day_full': ['date', WHY.busy],
  'intake.blocked': ['date', WHY.blocked], 'intake.too_soon': ['date', WHY.too_soon],
  'intake.too_far': ['date', WHY.too_far], 'intake.outside_hours': ['start', 'Outside the hours taken that day.'],
  'intake.too_short': ['end', 'That is shorter than our shortest booking. Pick a later end time.'],
  'intake.too_many_open': ['email', 'This email already has open requests; wait for an answer.'],
  'intake.email_limited': ['email', 'Too many requests from this email; try again later.'],
  'intake.invalid': ['', 'Something is not right: check the email, date and times.'],
  'intake.requests_off': ['', 'Booking requests are closed right now.'],
};
export const STATUS = { 409: ERR['intake.day_full'], 422: ['date', 'That date or time cannot be requested.'], 429: ['', 'Too many tries; wait a minute and send again.'] };

const h = (tag, props = {}, ...kids) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
};
/** `YYYY-MM-DD` of a local date. */
export const ymd = (d) => new Date(d.getTime() - d.getTimezoneOffset() * 6e4).toISOString().slice(0, 10);
const at = (s) => new Date(`${s}T12:00:00`);
const long = (s) => at(s).toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric' });

/** Fetch one page: `{tz, days: [{date, state}]}`; throws on a refusal. */
export async function page(from, f = fetch) {
  const r = await f(`${DAYS}?from=${from}&days=${SPAN}`, { credentials: 'same-origin', headers: { accept: 'application/json' } });
  if (!r.ok) throw new Error(String(r.status));
  return r.json();
}

/**
 * Mount the grid in `host`; `pick(date)` on an open day, `tell(text)` for a closed one,
 * `tz(name, page)` once the owner zone (and the page's `zones`/`tour`) is known. Returns `{reload}`.
 */
export function grid(host, { pick, tell, tz, value = () => '' }) {
  const box = h('div', { className: 'li-book-days', role: 'radiogroup' });
  box.setAttribute('aria-label', 'Pick a day');
  const more = h('button', { type: 'button', className: 'li-book-more', textContent: 'Later dates' });
  const msg = h('p', { className: 'li-book-why', role: 'status' });
  host.append(box, more, msg);
  let next = ymd(new Date());
  const draw = (days) => {
    for (const { date, state } of days) {
      if (date.endsWith('-01') || !box.children.length) {
        const m = at(date).toLocaleDateString(undefined, { month: 'long', year: 'numeric' });
        box.append(h('p', { className: 'li-book-month', textContent: m }));
        for (let i = (at(date).getDay() + 6) % 7; i > 0; i--) box.append(h('span', { className: 'li-book-pad' }));
      }
      const open = state === 'open';
      const b = h('button', { type: 'button', className: 'li-book-day', textContent: String(+date.slice(8)) });
      b.dataset.date = date;
      b.dataset.state = state;
      b.setAttribute('role', 'radio');
      b.setAttribute('aria-checked', String(value() === date));
      b.setAttribute('aria-label', open ? long(date) : `${long(date)}: ${WHY[state] || 'not open'}`);
      if (!open) b.setAttribute('aria-disabled', 'true');
      b.addEventListener('click', () => {
        if (!open) return tell(WHY[state] || 'That day is not open.');
        for (const o of box.querySelectorAll('[role=radio]')) o.setAttribute('aria-checked', String(o === b));
        pick(date);
      });
      box.append(b);
    }
  };
  const load = async () => {
    more.disabled = true;
    try {
      const j = await page(next);
      tz(j.tz, j);
      draw(j.days || []);
      const last = j.days?.at(-1)?.date;
      if (last) next = ymd(new Date(at(last).getTime() + 864e5));
      msg.textContent = '';
    } catch {
      msg.textContent = 'Dates could not be loaded; type the date instead.';
      return false;
    } finally {
      more.disabled = false;
    }
    return true;
  };
  more.addEventListener('click', load);
  const reload = () => {
    box.replaceChildren();
    next = ymd(new Date());
    return load();
  };
  return { load, reload };
}
