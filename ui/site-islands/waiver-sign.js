// Waiver signing pieces (DD-05) for waiver.js: the scroll-to-read reader and one dependent's
// sign step (initials on key clauses, typed name, pad or typed-name signature, attestation
// switch + field). Nothing native beyond text inputs: switches are buttons with role=switch.
// `ready()` gates the Sign button: read + every initial + name + (pad strokes or typed) +
// attestation (switch on, field filled when required).
import { bind, pathOf } from './waiver-pad.js';

export const h = (tag, { attrs = {}, ...props } = {}, ...kids) => {
  const e = Object.assign(document.createElement(tag), props);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  e.append(...kids);
  return e;
};
let uid = 0;
const id = (p) => `${p}-${++uid}`;

/** A role=switch button; `on()` reads it, clicking or Space/Enter toggles it. */
export function toggle(label, changed) {
  const lab = h('span', { id: id('wv-sw'), className: 'li-waiver-switch-label', textContent: label });
  const b = h('button', { type: 'button', className: 'li-waiver-switch', attrs: { role: 'switch', 'aria-checked': 'false', 'aria-labelledby': lab.id } }, h('span', { className: 'li-waiver-thumb', attrs: { 'aria-hidden': 'true' } }));
  b.addEventListener('click', () => { b.setAttribute('aria-checked', String(!b.on())); changed(); });
  b.on = () => b.getAttribute('aria-checked') === 'true';
  return { row: h('div', { className: 'li-waiver-switch-row' }, b, lab), b };
}

/** The reader: clauses as plain text in a focusable scroll box; `read()` once the end shows. */
export function reader(clauses, changed) {
  const box = h('div', { className: 'li-waiver-text li-scroll', tabIndex: 0, attrs: { role: 'document', 'aria-label': 'Waiver text, scroll to the end' } });
  for (const c of clauses) box.append(h('p', { textContent: c.text, attrs: { 'data-clause': c.id } }));
  const note = h('p', { className: 'li-waiver-note', textContent: 'Scroll to the end to continue.', attrs: { 'aria-live': 'polite' } });
  let done = false;
  const look = () => {
    if (done || box.scrollTop + box.clientHeight < box.scrollHeight - 4) return;
    done = true;
    note.textContent = 'Read to the end.';
    changed();
  };
  box.addEventListener('scroll', look);
  return { el: h('div', { className: 'li-waiver-read' }, box, note), read: () => done, look };
}

const field = (label, props, help = '') => {
  const i = h('input', { type: 'text', id: id('wv-f'), autocomplete: 'off', ...props });
  const kids = [h('label', { htmlFor: i.id, textContent: label }), i];
  if (help) {
    const p = h('p', { id: id('wv-help'), className: 'li-waiver-help', textContent: help });
    i.setAttribute('aria-describedby', p.id);
    kids.push(p);
  }
  return { el: h('div', { className: 'li-waiver-field' }, ...kids), i };
};

/** One dependent's sign step. `isRead()` comes from the shared reader. */
export function signStep(spec, dep, isRead, onSign) {
  const sec = h('section', { className: 'li-waiver-sign', tabIndex: -1, attrs: { 'aria-label': `Sign for ${dep.name}` } });
  sec.append(h('h3', { textContent: `Signing for ${dep.name}` }));
  const update = () => { send.disabled = !ready(); };
  const initials = spec.clauses.filter((c) => c.initials).map((c) => {
    const f = field(`Initials for: ${c.title || c.text.slice(0, 60)}`, { maxLength: 4, className: 'li-waiver-initials', attrs: { 'data-clause': c.id } });
    f.i.addEventListener('input', update);
    sec.append(f.el);
    return [c.id, f.i];
  });
  const name = field('Your full name', { autocomplete: 'name', attrs: { 'data-name': '' } });
  name.i.addEventListener('input', update);
  const canvas = h('canvas', { width: 600, height: 200, className: 'li-waiver-pad', attrs: { role: 'img', 'aria-label': 'Signature pad: draw with a finger, pen or mouse' } });
  const pad = bind(canvas, update);
  const undo = h('button', { type: 'button', className: 'li-waiver-btn', textContent: 'Undo', onclick: () => pad.undo() });
  const clear = h('button', { type: 'button', className: 'li-waiver-btn', textContent: 'Clear', onclick: () => pad.clear() });
  const padBox = h('div', { className: 'li-waiver-padbox' }, canvas, h('div', { className: 'li-waiver-row' }, undo, clear));
  const typed = toggle('Sign by typing my name instead of drawing', () => { padBox.hidden = typed.b.on(); update(); });
  sec.append(name.el, typed.row, padBox);
  const a = spec.attest || {};
  const att = toggle(a.label || 'I confirm the above is true', update);
  const attF = a.field_label ? field(a.field_label, { attrs: { 'data-attest': '' } }, a.help || '') : null;
  attF?.i.addEventListener('input', update);
  sec.append(h('div', { className: 'li-waiver-attest' }, att.row, ...(attF ? [attF.el] : [])));
  const why = h('p', { className: 'li-waiver-why', hidden: true, attrs: { role: 'alert' } });
  const send = h('button', { type: 'button', className: 'li-waiver-send', textContent: `Sign for ${dep.name}`, disabled: true });
  sec.append(why, send);

  function ready() {
    if (!isRead() || !name.i.value.trim()) return false;
    if (initials.some(([, i]) => !i.value.trim())) return false;
    if (!typed.b.on() && pad.empty()) return false;
    if (!att.b.on()) return false;
    return !(attF && a.required !== false && !attF.i.value.trim());
  }
  // DD-04 sign body (+ initials, a filed gap) and the separate attestation body.
  const body = () => ({
    n: spec.n,
    dependent: dep.id,
    typed_name: name.i.value.trim(),
    sig_path: typed.b.on() ? '' : pathOf(pad.m.strokes),
    initials: Object.fromEntries(initials.map(([k, i]) => [k, i.value.trim()])),
    attest: a.kind ? { dependent: dep.id, kind: a.kind, value: attF ? attF.i.value.trim() : 'yes' } : null,
  });
  send.addEventListener('click', async () => {
    if (!ready()) return;
    send.disabled = true;
    const t = await onSign(body());
    why.textContent = t || '';
    why.hidden = !t;
    update();
  });
  return { el: sec, ready, update, pad, body };
}
