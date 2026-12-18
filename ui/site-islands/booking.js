// Booking form island (DS-14) over the skin's form.li-book (lilith-skin render/booking.rs).
// The server markup already works without JS (steps as :target pages, typed date/times,
// form post). This adds: the bot fields (GET /p/intake/form/request, refreshed after each
// post), one step at a time with an inline reason per field, choice chips over the typed
// choice fields, the day grid (booking-days.js), venue zone chips (booking-zone.js), a
// review list, and a JSON post whose refusals land on the field they are about. Nothing native.
import { grid, ERR, STATUS } from './booking-days.js';
import { zones } from './booking-zone.js';
import micro from '../kit/motion/micro.js';

export const FORM = '/p/intake/form/request';
const TEST = { email: /^[^\s@]+@[^\s@]+\.[^\s@]+$/, date: /^\d{4}-\d{2}-\d{2}$/, start: /^\d{2}:\d{2}$/, end: /^\d{2}:\d{2}$/ };

const h = (tag, props = {}, ...kids) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
};

export default function booking(form) {
  if (form.dataset.ready || !form.matches('form.li-book')) return null;
  form.dataset.ready = '1';
  form.classList.add('li-book-on');
  micro(form, 'booking');
  const steps = [...form.querySelectorAll('.li-book-step')];
  const sent = form.querySelector('.li-book-sent');
  const alert = form.querySelector('.li-book-error');
  const el = (k) => form.elements.namedItem(k);
  const say = (t) => { alert.textContent = t; alert.hidden = !t; };
  const why = (k, t) => {
    const p = form.querySelector(`#book-${k}-why`);
    if (p) { p.textContent = t; p.hidden = !t; }
    el(k)?.setAttribute('aria-invalid', String(!!t));
    if (t) el(k)?.setAttribute('aria-describedby', `book-${k}-why`);
  };
  const stepOf = (k) => steps.findIndex((s) => s.querySelector(`[data-field="${k}"]`));
  let at = 0;
  const show = (i, quiet) => {
    form.dataset.dir = Math.max(0, i) < at ? 'back' : 'next'; // G7: flavor CSS slides by direction
    at = Math.max(0, i);
    steps.forEach((s, j) => { s.hidden = j !== at; });
    if (at === steps.length - 1) review();
    if (quiet) return;
    steps[at].focus({ preventScroll: true });
    steps[at].scrollIntoView({ block: 'nearest' });
  };

  // Bot fields: hidden inputs filled from the guard (the nonce is single use).
  const put = (k, v) => { (el(k) || form.appendChild(h('input', { type: 'hidden', name: k }))).value = v; };
  const bot = async () => {
    try {
      const r = await fetch(FORM, { credentials: 'same-origin', headers: { accept: 'application/json' } });
      for (const [k, v] of Object.entries((r.ok && (await r.json()).fields) || {})) put(k, v);
    } catch { /* the post is then judged as a bot: say nothing here */ }
  };

  // Choice chips over the typed choice inputs: bind the served group (DS-84), else build one.
  for (const input of form.querySelectorAll('input[data-choices]')) {
    const label = input.labels[0];
    label.id = `${input.id}-label`;
    const served = input.nextElementSibling?.classList.contains('li-book-chips') && input.nextElementSibling;
    const g = served || h('div', { className: 'li-book-chips', role: 'radiogroup' });
    g.setAttribute('aria-labelledby', label.id);
    if (!served) for (const c of input.dataset.choices.split('|')) {
      const b = h('button', { type: 'button', className: 'li-book-chip', textContent: c, value: c });
      b.setAttribute('role', 'radio');
      b.setAttribute('aria-checked', 'false');
      g.append(b);
    }
    for (const b of g.children) b.addEventListener('click', () => {
      input.value = b.value;
      for (const o of g.children) o.setAttribute('aria-checked', String(o === b));
      why(input.name, '');
    });
    input.type = 'hidden';
    if (!served) input.after(g);
  }

  // Day grid over the typed date (kept typed when the dates do not load).
  const date = el('date');
  const zone = zones(form), days = date && grid(date.closest('.li-book-field'), {
    pick: (d) => { date.value = d; why('date', ''); zone.date(d); },
    tell: (t) => why('date', t),
    tz: (z, page) => zone.load(z, page), // DS-109 venue zone chips + plain-words note
    value: () => date.value,
  });
  days?.load().then((ok) => { if (ok) date.type = 'hidden'; });

  const check = (i) => {
    let bad = null;
    for (const f of steps[i].querySelectorAll('input[name], textarea[name]')) {
      const v = f.value.trim();
      const t = f.required && !v ? 'Needed.' : v && TEST[f.name] && !TEST[f.name].test(v) ? `Use ${f.placeholder || 'a valid email'}.` : '';
      if (f.name !== 'website') why(f.name, t);
      if (t && !bad) bad = f;
    }
    if (bad) (bad.type === 'hidden' ? steps[i].querySelector('button') : bad)?.focus();
    return !bad;
  };
  const review = () => {
    const dl = steps.at(-1).querySelector('.li-book-review') || steps.at(-1).insertBefore(h('dl', { className: 'li-book-review' }), steps.at(-1).querySelector('.li-book-note'));
    dl.replaceChildren();
    for (const f of form.querySelectorAll('.li-book-field')) {
      const v = el(f.dataset.field)?.value.trim();
      if (v) dl.append(h('dt', { textContent: f.querySelector('label').textContent }), h('dd', { textContent: v }));
    }
  };

  steps.forEach((s, i) => {
    s.tabIndex = -1;
    s.querySelector('.li-book-next')?.addEventListener('click', (e) => { e.preventDefault(); if (check(i)) show(i + 1); });
    if (i) s.append(h('button', { type: 'button', className: 'li-book-back', textContent: 'Back', onclick: () => show(i - 1) }));
  });

  const send = form.querySelector('.li-book-send');
  form.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    const bad = steps.slice(0, -1).findIndex((_, i) => !check(i));
    if (bad >= 0) return show(bad);
    say('');
    send.disabled = true;
    const body = Object.fromEntries(new FormData(form));
    body.timezone = Intl.DateTimeFormat().resolvedOptions().timeZone || '';
    try {
      const r = await fetch(form.action, { method: 'POST', credentials: 'same-origin', headers: { 'content-type': 'application/json', accept: 'application/json' }, body: JSON.stringify(body) });
      if (r.ok) {
        steps.forEach((s) => { s.hidden = true; });
        sent.hidden = false;
        form.dataset.state = 'sent'; // G7: success stamp hook
        return sent.focus();
      }
      const j = await r.json().catch(() => ({}));
      const [k, t] = ERR[j.error] || STATUS[r.status] || ['', `The request was not sent (${r.status}). Try again.`];
      if (k === 'date') days?.reload();
      if (k && stepOf(k) >= 0) { show(stepOf(k)); why(k, t); } else say(t);
    } catch {
      say('You seem to be offline: the request was not sent.');
    } finally {
      send.disabled = false;
      bot();
    }
  });

  const back = +new URLSearchParams(location.search).get('book_error');
  if (back) { const [k, t] = STATUS[back] || ['', 'The request was not sent. Try again.']; if (k) why(k, t); else say(t); }
  bot();
  show(steps.findIndex((s) => `#${s.id}` === location.hash), true);
  if (location.hash === '#book-sent') { steps.forEach((s) => { s.hidden = true; }); sent.hidden = false; }
  return form;
}
