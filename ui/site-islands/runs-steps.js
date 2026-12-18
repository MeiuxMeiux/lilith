// Stepper steps 1-3 (DD-07): trip, kids (seat stepper), requirements. Each step gets the
// shared `c` (state + helpers from runs-book.js) and returns its node. Nothing native: trips
// and kids are aria-pressed buttons; a missing requirement names the kid and exactly what is
// missing; "Sign now" loads the waiver island inline for that kid, then the list re-checks.
import { call, hold, missingText, money, priceLabel, run as clean, seatsLabel, waitlist } from './runs-api.js';
import { h } from './household-ui.js';

const when = (r) => {
  const f = (ms, o) => new Intl.DateTimeFormat('en-US', { timeZone: r.tz, ...o }).format(ms);
  return `${f(r.starts, { weekday: 'short', month: 'short', day: 'numeric' })}, ${f(r.starts, { hour: 'numeric', minute: '2-digit' })} to ${f(r.ends, { hour: 'numeric', minute: '2-digit' })}`;
};
const press = (b, on) => b.setAttribute('aria-pressed', String(on));
const seatLine = (r) => h('span', { className: 'li-runs-seats', textContent: seatsLabel(r.left, r.seats), attrs: { 'data-state': r.left <= 0 ? 'full' : r.left <= 2 ? 'low' : 'open', 'data-run': r.id } });

export function trip(c) {
  const list = h('div', { className: 'li-runs-trips', attrs: { role: 'group', 'aria-label': 'Trips' } });
  for (const r of c.s.runs.filter((x) => x.open)) {
    const b = h('button', { type: 'button', className: 'li-runs-trip', attrs: { 'aria-pressed': String(c.run?.id === r.id), 'data-run': r.id } },
      h('strong', { textContent: r.title }), h('span', { textContent: when(r) }),
      h('span', { className: 'li-runs-price', textContent: priceLabel(r.price, c.s.currency) }), seatLine(r));
    b.addEventListener('click', async () => {
      const d = await call(c.el, 'GET', `runs/${r.id}`);
      if (d.t) return c.say(d.t);
      c.run = clean(d.j);
      c.next();
    });
    list.append(b);
  }
  if (!list.children.length) list.append(h('p', { className: 'li-hh-help', textContent: 'No trips are open right now. Check back soon.' }));
  return h('div', {}, h('h2', { textContent: 'Pick a trip' }), list);
}

export function kids(c) {
  const r = c.run;
  const picked = new Set(c.kids);
  const count = h('p', { className: 'li-runs-count', attrs: { 'aria-live': 'polite' } });
  const go = h('button', { type: 'button', className: 'li-hh-btn', textContent: r.left > 0 ? 'Hold these seats' : 'Join the waitlist' });
  const paint = () => {
    const n = picked.size;
    count.textContent = `${n} ${n === 1 ? 'seat' : 'seats'} picked. ${seatsLabel(r.left, r.seats)}.` + (n ? ` ${money(n * r.price.final, c.s.currency)} before extras.` : '');
    go.disabled = !n;
    for (const b of g.children) b.setAttribute('aria-disabled', String(!picked.has(b.value) && r.left > 0 && picked.size >= r.left));
  };
  const g = h('div', { className: 'li-hh-chips li-runs-kids', attrs: { role: 'group', 'aria-label': 'Who is riding' } });
  for (const k of c.me.kids) {
    const b = h('button', { type: 'button', className: 'li-hh-chip', textContent: k.name, value: k.id, attrs: { 'aria-pressed': String(picked.has(k.id)) } });
    b.addEventListener('click', () => {
      if (b.getAttribute('aria-disabled') === 'true') return c.say(`Only ${seatsLabel(r.left, r.seats).toLowerCase()} on this trip.`);
      picked.has(k.id) ? picked.delete(k.id) : picked.add(k.id);
      press(b, picked.has(k.id));
      paint();
    });
    g.append(b);
  }
  go.addEventListener('click', async () => {
    const kids = [...picked];
    if (r.left <= 0) {
      const w = await waitlist(c.el, r.id, kids);
      return c.say(w.t || `${w.n === 1 ? 'Your kid is' : 'Your kids are'} on the waitlist. We will write if seats open.`);
    }
    const x = await hold(c.el, r.id, kids);
    if (x.code === 'full') { const d = await call(c.el, 'GET', `runs/${r.id}`); if (!d.t) { r.left = clean(d.j).left; paint(); } }
    if (x.t) return c.say(x.t);
    c.kids = kids;
    c.hold(x.seats, x.until);
    c.next();
  });
  const none = c.me.kids.length ? null : h('p', { className: 'li-hh-help' }, 'Add your kids first on ', h('a', { href: '/me', textContent: 'your family page' }), '.');
  paint();
  return h('div', {}, h('h2', { textContent: 'Who is riding?' }), h('p', { textContent: `${r.title}: ${when(r)}. ${priceLabel(r.price, c.s.currency)} per kid.` }), none || g, count, go);
}

export function requirements(c) {
  const box = h('div', { className: 'li-runs-reqs', attrs: { 'aria-live': 'polite' } });
  const go = h('button', { type: 'button', className: 'li-hh-btn', textContent: 'Continue', disabled: true });
  const load = async () => {
    const x = await call(c.el, 'GET', `bookings/${c.booking}/requirements`);
    if (x.t) return c.say(x.t);
    const rows = (x.j.kids || []).map((k) => {
      const name = c.me.kids.find((m) => m.id === k.dependent)?.name || 'This kid';
      const row = h('div', { className: 'li-runs-req', attrs: { 'data-kid': k.dependent, 'data-state': k.ok ? 'ok' : 'blocked' } }, h('strong', { textContent: name }));
      if (k.ok) row.append(h('span', { className: 'li-hh-tag', textContent: 'Ready to ride' }));
      for (const m of k.ok ? [] : k.missing || []) {
        const line = h('p', { className: 'li-runs-missing', textContent: missingText(name, m) });
        if (m.kind === 'waiver' && /^[a-z0-9-]{1,64}$/.test(m.doc || '')) {
          const sign = h('button', { type: 'button', className: 'li-hh-btn', textContent: 'Sign now' });
          sign.addEventListener('click', () => c.sign(row, m.doc, { id: k.dependent, name }, load), { once: true });
          line.append(' ', sign);
        }
        row.append(line);
      }
      return row;
    });
    box.replaceChildren(...rows);
    go.disabled = !rows.length || rows.some((r) => r.dataset.state !== 'ok');
    if (go.disabled) c.say('Some kids still need something before they can ride. See below.');
  };
  const again = h('button', { type: 'button', className: 'li-hh-btn li-hh-quiet', textContent: 'Check again' });
  again.addEventListener('click', load);
  go.addEventListener('click', () => c.next());
  load();
  return h('div', {}, h('h2', { textContent: 'Before they ride' }), box, again, go);
}
