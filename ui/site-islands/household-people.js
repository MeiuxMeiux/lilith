// Emergency contacts + pickup persons (DD-03). A new pickup person gets a code from the server
// that is shown exactly once (only its hash is kept): it stays on screen until the guardian
// presses "I have saved it", then it is gone for good. Pickup photos are optional + private.
import { call, phoneOk, photoOk } from './household-api.js';
import { drop, field, h, status } from './household-ui.js';

const btn = (text, cls = 'li-hh-btn') => h('button', { type: 'button', className: cls, textContent: text });

/** Contacts: list with Remove, then an add form. */
export function contacts(el, list) {
  const ul = h('ul', { className: 'li-hh-list', attrs: { 'aria-label': 'Emergency contacts' } });
  const st = status();
  const row = (c) => {
    const rm = btn('Remove', 'li-hh-btn li-hh-quiet');
    rm.setAttribute('aria-label', `Remove ${c.name}`);
    const li = h('li', { attrs: { 'data-contact': c.id } }, h('span', { className: 'li-hh-who', textContent: `${c.name}${c.relation ? ` (${c.relation})` : ''}` }), h('span', { className: 'li-hh-phone', textContent: c.phone }), rm);
    rm.addEventListener('click', async () => {
      const r = await call(el, 'DELETE', `contacts/${c.id}`);
      if (r.t) { st.textContent = r.t; return; }
      li.remove();
      st.textContent = `${c.name} removed.`;
    });
    ul.append(li);
  };
  list.forEach(row);
  const name = field('Name');
  const phone = field('Phone', { type: 'tel', max: 32, auto: 'tel' });
  const rel = field('Relation', { max: 40 });
  const go = btn('Add contact');
  go.addEventListener('click', async () => {
    name.say(name.get() ? '' : 'Add a name.');
    phone.say(phoneOk(phone.get()) ? '' : 'Add a phone number with at least 7 digits.');
    if (!name.get() || !phoneOk(phone.get())) return;
    const c = { name: name.get(), phone: phone.get(), relation: rel.get() };
    const r = await call(el, 'POST', 'contacts', c);
    if (r.t) { st.textContent = r.t; return; }
    row({ ...c, id: String(r.j.id) });
    for (const f of [name, phone, rel]) f.i.value = '';
    st.textContent = `${c.name} added.`;
  });
  return h('section', { className: 'li-hh-section', attrs: { 'aria-labelledby': 'hh-contacts' } },
    h('h2', { id: 'hh-contacts', textContent: 'Emergency contacts' }), ul,
    h('form', { className: 'li-hh-form', attrs: { 'aria-label': 'Add a contact', novalidate: '' } }, name.row, phone.row, rel.row, go), st);
}

/** The one-time code panel: focus lands on it; "I have saved it" removes it. */
function once(name, code, done) {
  const ok = btn('I have saved it');
  const box = h('div', { className: 'li-hh-code', tabIndex: -1, attrs: { role: 'group', 'aria-label': `Pickup code for ${name}` } },
    h('p', { textContent: `Pickup code for ${name}. Write it down now: it will not be shown again.` }),
    h('p', { className: 'li-hh-code-value', textContent: code, attrs: { 'data-code': '' } }), ok);
  ok.addEventListener('click', () => { box.remove(); done(); });
  return box;
}

/** Pickup persons: list (photo drop + revoke), add form, one-time code. */
export function pickups(el, list) {
  const ul = h('ul', { className: 'li-hh-list', attrs: { 'aria-label': 'Pickup persons' } });
  const st = status();
  const row = (p) => {
    const pst = status();
    const zone = drop(p.photo ? 'Replace photo (optional)' : 'Add a photo (optional)', async (f) => {
      const bad = photoOk(f);
      if (bad) { pst.textContent = bad; return; }
      const r = await call(el, 'POST', `pickups/${p.id}/photo`, f);
      pst.textContent = r.t || 'Photo saved privately.';
    });
    const rv = btn('Revoke', 'li-hh-btn li-hh-quiet');
    rv.setAttribute('aria-label', `Revoke ${p.name}`);
    const li = h('li', { attrs: { 'data-pickup': p.id } }, h('span', { className: 'li-hh-who', textContent: `${p.name}${p.relation ? ` (${p.relation})` : ''}` }), rv, zone, pst);
    rv.addEventListener('click', async () => {
      const r = await call(el, 'POST', `pickups/${p.id}/revoke`, {});
      if (r.t) { pst.textContent = r.t; return; }
      li.remove();
      st.textContent = `${p.name} can no longer pick up. Their code stops working now.`;
    });
    ul.append(li);
  };
  list.forEach(row);
  const name = field('Name');
  const rel = field('Relation', { max: 40 });
  const go = btn('Add pickup person');
  const form = h('form', { className: 'li-hh-form', attrs: { 'aria-label': 'Add a pickup person', novalidate: '' } }, name.row, rel.row, go);
  go.addEventListener('click', async () => {
    name.say(name.get() ? '' : 'Add a name.');
    if (!name.get()) return;
    const p = { name: name.get(), relation: rel.get() };
    const r = await call(el, 'POST', 'pickups', p);
    if (r.t) { st.textContent = r.t; return; }
    row({ ...p, id: String(r.j.id), photo: false });
    for (const f of [name, rel]) f.i.value = '';
    if (typeof r.j.code !== 'string' || !r.j.code) { st.textContent = `${p.name} added.`; return; }
    const box = once(p.name, r.j.code, () => { go.focus(); st.textContent = 'Code hidden. Revoke and re-add the person if it is lost.'; });
    form.after(box);
    box.focus();
  });
  return h('section', { className: 'li-hh-section', attrs: { 'aria-labelledby': 'hh-pickups' } },
    h('h2', { id: 'hh-pickups', textContent: 'Pickup persons' }),
    h('p', { className: 'li-hh-help', textContent: 'Only people listed here can collect your kids, by showing their code.' }), ul, form, st);
}
