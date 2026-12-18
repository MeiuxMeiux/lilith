// Stepper steps 4-7 (DD-07): extras (add-ons; a zone listbox + the add-on's own address
// fields, no autocomplete service), promo code, pay (quote, credit switch, the versioned
// policy only when the server sends one: accepting sends its version), done (one celebration
// beat, then still; none at motion level off). Stripe answers with a redirect URL.
import { call, money } from './runs-api.js';
import { field, h, listbox, toggle } from './household-ui.js';
import { watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

const lines = (c) => {
  const q = c.quote;
  if (!q) return h('p');
  const dl = h('dl', { className: 'li-runs-quote' });
  for (const l of q.lines || []) dl.append(h('dt', { textContent: String(l.label || '') }), h('dd', { textContent: money(l.amount | 0, c.s.currency) }));
  dl.append(h('dt', { textContent: 'Total' }), h('dd', { textContent: money(q.total | 0, c.s.currency) }));
  return dl;
};

export function extras(c) {
  const picks = c.run.addons.map((a) => {
    const sw = toggle(`${a.name}${a.kind === 'flat' ? ` (${money(a.price, c.s.currency)})` : ''}`);
    const zl = a.zones.map((z) => `${z.name}: ${money(z.price, c.s.currency)}`);
    const zone = a.kind === 'zone' ? listbox('Zone', zl) : null;
    const fs = a.fields.map((f) => ({ key: f.key, ...field(f.label, { max: f.max }) }));
    const more = h('div', { className: 'li-runs-addon-more', hidden: true }, ...(zone ? [zone.row] : []), ...fs.map((f) => f.row));
    sw.b.addEventListener('click', () => { more.hidden = !sw.b.on(); });
    if (a.left <= 0) { sw.b.disabled = true; sw.row.append(h('span', { className: 'li-hh-tag', textContent: 'Sold out' })); }
    const get = () => {
      if (!sw.b.on()) return null;
      const z = zone ? a.zones[zl.indexOf(zone.get())] : null;
      if (zone && !z) { c.say(`Pick a zone for ${a.name}.`); return false; }
      let bad = false;
      for (const f of fs) { const miss = !f.get(); f.say(miss ? `${f.row.querySelector('label').textContent} is needed for ${a.name}.` : ''); bad ||= miss; }
      if (bad) return false;
      return { id: a.id, zone: z ? z.id : null, fields: Object.fromEntries(fs.map((f) => [f.key, f.get()])) };
    };
    return { node: h('div', { className: 'li-runs-addon', attrs: { 'data-addon': a.id } }, sw.row, more), get };
  });
  const go = h('button', { type: 'button', className: 'li-hh-btn', textContent: 'Continue' });
  go.addEventListener('click', async () => {
    const got = picks.map((p) => p.get());
    if (got.includes(false)) return;
    const x = await call(c.el, 'PUT', `bookings/${c.booking}/extras`, { addons: got.filter(Boolean) });
    if (x.t) return c.say(x.t);
    c.quote = x.j;
    c.next();
  });
  const none = picks.length ? null : h('p', { className: 'li-hh-help', textContent: 'No extras for this trip.' });
  return h('div', {}, h('h2', { textContent: 'Extras' }), none || h('div', {}, ...picks.map((p) => p.node)), go);
}

export function promo(c) {
  const code = field('Promo code (optional)', { max: 32 });
  const sum = h('div', {}, lines(c));
  const apply = h('button', { type: 'button', className: 'li-hh-btn li-hh-quiet', textContent: 'Apply code' });
  apply.addEventListener('click', async () => {
    if (!code.get()) return code.say('Type a code first, or skip this step.');
    const x = await call(c.el, 'POST', `bookings/${c.booking}/promo`, { code: code.get() });
    if (x.t) return code.say(x.t);
    code.say('');
    c.quote = x.j;
    sum.replaceChildren(lines(c));
  });
  const go = h('button', { type: 'button', className: 'li-hh-btn', textContent: 'Continue' });
  go.addEventListener('click', () => c.next());
  return h('div', {}, h('h2', { textContent: 'Promo code' }), code.row, apply, sum, go);
}

export function pay(c) {
  const q = c.quote || { total: 0, credit: 0 };
  const credit = q.credit > 0 ? toggle(`Use my credit (${money(q.credit, c.s.currency)})`) : null;
  const pol = c.run.policy;
  const accept = pol ? toggle(`I have read and accept the booking policy (version ${pol.version})`) : null;
  const text = pol ? h('div', { className: 'li-runs-policy li-scroll', tabIndex: 0, attrs: { role: 'region', 'aria-label': 'Booking policy' } }, ...pol.text.split(/\n\s*\n/).map((p) => h('p', { textContent: p }))) : null;
  const send = async (method) => {
    if (accept && !accept.b.on()) return c.say('Accept the booking policy to finish.');
    const x = await call(c.el, 'POST', `bookings/${c.booking}/pay`, { method, policy_version: pol ? pol.version : null, use_credit: !!credit?.b.on() });
    if (x.t) return c.say(x.t);
    if (method === 'stripe' && typeof x.j.redirect === 'string' && /^(https:\/\/|\/(?!\/))/.test(x.j.redirect)) return c.away(x.j.redirect);
    c.state = x.j.state;
    c.next();
  };
  const btns = c.run.methods.map((m) => {
    const b = h('button', { type: 'button', className: 'li-hh-btn', textContent: m === 'stripe' ? 'Pay by card' : 'Book now, pay the organisers', attrs: { 'data-method': m } });
    b.addEventListener('click', () => send(m));
    return b;
  });
  return h('div', {}, h('h2', { textContent: 'Pay' }), lines(c), ...(credit ? [credit.row] : []), ...(text ? [text, accept.row] : []), h('div', { className: 'li-runs-pay' }, ...btns));
}

const BURST = '[data-state=done] .li-runs-done h2{animation:li-runs-pop var(--li-motion-slow,420ms) var(--li-ease-out,ease-out) 1 both}' +
  '@keyframes li-runs-pop{0%{opacity:0;transform:scale(.6)}60%{transform:scale(1.08)}100%{opacity:1;transform:none}}';

export function done(c) {
  watchLevel(c.el, (lvl) => lvl !== 'off' && adopt('runs-done', BURST));
  const paid = c.state === 'confirmed';
  return h('div', { className: 'li-runs-done' }, h('h2', { textContent: paid ? 'You are booked!' : 'Seats saved!' }),
    h('p', { textContent: paid ? 'See you on the trip. A receipt is on its way.' : 'Your seats are held until the organisers mark them paid. We will write with the details.' }),
    h('a', { href: '/me', textContent: 'See your bookings' }));
}
