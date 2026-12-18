// Guardian portal island (DD-03) over a server `<section data-island="household" data-csrf>`
// on /me (signed in). The server markup says "sign in to manage your household" and works
// without JS. This loads GET /p/household/api/me and renders: kid cards (flags only, sealed
// notes write-only, consented photo), add-a-kid, emergency contacts, pickup persons (code shown
// once). Mobile first: one column, cards stack; nothing native beyond text inputs.
import { call, spec } from './household-api.js';
import { addKid, kidCard } from './household-kids.js';
import { contacts, pickups } from './household-people.js';
import { h } from './household-ui.js';

export default async function household(el, now = new Date()) {
  if (el.dataset.ready) return null;
  el.dataset.ready = '1';
  const r = await call(el, 'GET', 'me');
  if (r.t) {
    el.dataset.state = 'refused';
    const msg = el.querySelector('.li-hh-status') || el.appendChild(h('p', { className: 'li-hh-status', attrs: { role: 'status' } }));
    msg.textContent = r.t;
    return null;
  }
  const s = spec(r.j);
  const grid = h('div', { className: 'li-hh-cards' });
  const empty = h('p', { className: 'li-hh-help', textContent: 'No kids yet. Add your first one below.', hidden: s.kids.length > 0 });
  const put = (k) => { grid.append(kidCard(el, k)); empty.hidden = true; };
  s.kids.forEach(put);
  const kids = h('section', { className: 'li-hh-section', attrs: { 'aria-labelledby': 'hh-kids' } },
    h('h2', { id: 'hh-kids', textContent: 'Your kids' }), empty, grid,
    addKid(el, (k) => { s.kids.push(k); put(k); }, now));
  const wrap = h('div', { className: 'li-hh' }, kids, contacts(el, s.contacts), pickups(el, s.pickups));
  el.replaceChildren(wrap);
  el.dataset.state = 'ready';
  return { el, spec: s };
}
