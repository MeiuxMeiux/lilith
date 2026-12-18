// Kid cards + add-a-kid form (DD-03). Cards show flags only: an allergy chip, dietary chips,
// whether sealed notes are on file. Notes are write-only: the box always starts empty, a save
// replaces what is stored and the text is never shown again. A kid photo needs the consent
// switch on (the server stores who/when and refuses the upload without it).
import { call, DIETARY, ERR, photoOk, years } from './household-api.js';
import { chips, drop, field, h, id, listbox, status, toggle } from './household-ui.js';

const tag = (t, cls = '') => h('li', { className: `li-hh-tag ${cls}`.trim(), textContent: t });

/** Sealed notes form: empty box, Save replaces, then clears. */
function notes(el, kid) {
  const box = h('textarea', { id: id('notes'), className: 'li-hh-notes li-scroll', rows: 3, maxLength: 2000 });
  const st = status();
  const save = h('button', { type: 'button', className: 'li-hh-btn', textContent: kid.notes ? 'Replace notes' : 'Save notes' });
  save.addEventListener('click', async () => {
    const t = box.value.trim();
    if (!t) { st.textContent = 'Write the notes first.'; return; }
    save.disabled = true;
    const r = await call(el, 'PUT', `dependents/${kid.id}/notes`, { notes: t });
    save.disabled = false;
    if (r.t) { st.textContent = r.t; return; }
    box.value = '';
    kid.notes = true;
    save.textContent = 'Replace notes';
    st.textContent = 'Saved and sealed. Only staff who give a reason can read it.';
  });
  return h('div', { className: 'li-hh-field' },
    h('label', { htmlFor: box.id, textContent: 'Medical, allergy and diet details (sealed)' }),
    h('p', { className: 'li-hh-help', textContent: kid.notes ? 'Notes are on file. You cannot view them here; saving replaces them.' : 'Write what staff must know. After saving you will not see it again.' }),
    box, save, st);
}

/** Kid photo: consent switch + drop zone. */
function photo(el, kid) {
  const st = status();
  const ok = toggle('I am this child\'s guardian and I consent to staff seeing this photo for pickup recognition.');
  const zone = drop(kid.photo ? 'Replace photo' : 'Add a photo', async (f) => {
    if (!ok.b.on()) { st.textContent = ERR.consent_required; return; }
    const bad = photoOk(f);
    if (bad) { st.textContent = bad; return; }
    const r = await call(el, 'POST', `dependents/${kid.id}/photo?consent=1`, f);
    st.textContent = r.t || 'Photo saved privately.';
  });
  const on = kid.photo ? h('p', { className: 'li-hh-help', textContent: `Photo on file, consent by ${kid.photo.by || 'you'}${kid.photo.at ? ` on ${kid.photo.at}` : ''}.` }) : '';
  return h('div', { className: 'li-hh-photo' }, on, ok.row, zone, st);
}

/** One kid's card. */
export function kidCard(el, kid) {
  const flags = h('ul', { className: 'li-hh-tags', attrs: { 'aria-label': 'Flags' } });
  if (kid.allergy) flags.append(tag('Allergy', 'li-hh-alert'));
  for (const d of kid.dietary) flags.append(tag(d));
  if (kid.notes) flags.append(tag('Notes on file'));
  return h('article', { className: 'li-hh-card', attrs: { 'data-kid': kid.id, 'aria-labelledby': `kid-${kid.id}` } },
    h('h3', { id: `kid-${kid.id}`, textContent: kid.name }),
    h('p', { className: 'li-hh-meta', textContent: kid.year ? `Born ${kid.year}` : 'Birth year not set' }),
    flags, notes(el, kid), photo(el, kid));
}

/** Add-a-kid form; `added(kid)` gets the new row. */
export function addKid(el, added, now) {
  const name = field('First name or nickname', { max: 60 });
  const yr = listbox('Birth year', years(now), 'Pick a year');
  const allergy = toggle('Has an allergy');
  const diet = chips('Diet', DIETARY);
  const st = status();
  const go = h('button', { type: 'button', className: 'li-hh-btn', textContent: 'Add kid' });
  go.addEventListener('click', async () => {
    name.say(name.get() ? '' : 'Add a name.');
    st.textContent = yr.get() ? '' : 'Pick a birth year.';
    if (!name.get() || !yr.get()) return;
    const body = { display_name: name.get(), birth_year: Number(yr.get()), has_allergy: allergy.b.on(), dietary: diet.get() };
    go.disabled = true;
    const r = await call(el, 'POST', 'dependents', body);
    go.disabled = false;
    if (r.t) { st.textContent = r.t; return; }
    name.i.value = '';
    st.textContent = `${body.display_name} added. Add medical notes on their card.`;
    added({ id: String(r.j.id), name: body.display_name, year: body.birth_year, allergy: body.has_allergy, dietary: body.dietary, notes: false, photo: null });
  });
  return h('form', { className: 'li-hh-form', attrs: { 'aria-label': 'Add a kid', novalidate: '' } }, name.row, yr.row, allergy.row, diet.row, go, st);
}
