// Waiver signing island (DD-05) over a server `<section data-island="waiver" data-slug>`
// whose markup is the read-only current text (works without JS, signs nothing). This adds the
// signing flow on DD-04: GET /p/waivers/api/docs/<slug> (text + n), read to the end once,
// then one sign step per dependent still unsigned (waiver-sign.js): POST /api/attest when the
// doc asks for one, then POST /api/docs/<slug>/sign. Refusals stay on the step; a signed
// dependent turns into a done line and focus moves on. Dependents + attestation settings come
// from the GET when DD-04 adds them, else from the server's data-dependents/data-attest JSON.
import { h, reader, signStep } from './waiver-sign.js';
import { csrf } from './csrf.js';

export const API = '/p/waivers/api/';
const SLUG = /^[a-z0-9][a-z0-9-]{0,63}$/;
export const ERR = {
  not_latest: 'The waiver changed while you were reading. Reload to read the new version.',
  exists: 'This waiver is already signed for this person.',
  not_guardian: 'This account cannot sign for that person.',
  revoked: 'That signature was revoked. Ask the organisers.',
  expired: 'That version has expired. Reload to read the current one.',
  sign_in: 'Sign in to sign the waiver.',
};
const STATUS = { 401: ERR.sign_in, 403: ERR.not_guardian, 422: 'Something on this step is missing or too long. Check it and try again.', 429: 'Too many tries. Wait a minute and try again.' };
const day = (ms) => (Number.isSafeInteger(ms) && ms > 0 ? new Date(ms).toISOString().slice(0, 10) : '');
const parse = (t) => { try { return JSON.parse(t || 'null'); } catch { return null; } };

/** Clauses from the Markdown body: blank-line paragraphs; "[initials]" marks a key clause. */
export function clauses(md) {
  return String(md || '').split(/\n\s*\n/).map((p) => p.trim()).filter(Boolean).map((p, i) => {
    const initials = p.startsWith('[initials]');
    const text = initials ? p.slice(10).trim() : p;
    return { id: `c${i + 1}`, text, title: text.split(/[.:\n]/)[0].slice(0, 60), initials };
  }).filter((c) => c.text);
}

/** Clean the GET answer (+ the markup's fallbacks); null when it is unusable. */
export function spec(v, el = { dataset: {} }) {
  const list = Array.isArray(v?.dependents) ? v.dependents : parse(el.dataset.dependents) || [];
  const deps = (Array.isArray(list) ? list : [])
    .filter((d) => d && typeof d.id === 'string' && typeof d.name === 'string')
    .map((d) => ({ id: d.id, name: d.name, signed: d.signed === true, expires: day(d.expires_ms) }));
  const cl = clauses(v?.body_md);
  if (!cl.length || !Number.isSafeInteger(v?.n)) return null;
  const at = v.attest && typeof v.attest === 'object' ? v.attest : parse(el.dataset.attest);
  return { title: String(v.title || 'Waiver'), n: v.n, clauses: cl, deps, attest: at && typeof at === 'object' ? at : {} };
}

const send = async (el, url, body) => {
  const r = await fetch(url, {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'content-type': 'application/json', accept: 'application/json', 'x-csrf-token': await csrf(el) },
    body: JSON.stringify(body),
  });
  const j = await r.json().catch(() => ({}));
  return r.ok ? { j } : { t: ERR[j.error] || STATUS[r.status] || `Not signed (${r.status}). Try again.` };
};

export default async function waiver(el) {
  if (el.dataset.ready || !SLUG.test(el.dataset.slug || '')) return null;
  el.dataset.ready = '1';
  const url = `${API}docs/${el.dataset.slug}`;
  let s;
  try {
    const r = await fetch(url, { credentials: 'same-origin', headers: { accept: 'application/json' } });
    if (!r.ok) return null; // signed out or none: the read-only text stays
    s = spec(await r.json(), el);
  } catch { return null; }
  if (!s) return null;
  const flow = h('div', { className: 'li-waiver-flow' });
  const done = h('ul', { className: 'li-waiver-done', attrs: { 'aria-label': 'Already signed' } });
  const say = (dep) => done.append(h('li', { textContent: `Signed for ${dep.name}${dep.expires ? `, valid until ${dep.expires.slice(0, 10)}` : ''}.` }));
  for (const d of s.deps.filter((x) => x.signed)) say(d);
  const steps = [];
  const rd = reader(s.clauses, () => steps.forEach((x) => x.update()));
  flow.append(h('h2', { textContent: s.title }), rd.el, done);
  const left = s.deps.filter((d) => !d.signed);
  const fin = h('p', { className: 'li-waiver-fin', tabIndex: -1, textContent: 'Everyone is signed. Thank you.', hidden: left.length > 0 });

  const post = async (dep, body, st) => {
    try {
      const { attest, ...sign } = body;
      if (attest) { const a = await send(el, `${API}attest`, attest); if (a.t) return a.t; }
      const r = await send(el, `${url}/sign`, sign);
      if (r.t) return r.t;
      dep.expires = day(r.j.expires_ms);
      say(dep);
      st.el.remove();
      steps.splice(steps.indexOf(st), 1);
      (steps[0]?.el || fin).hidden = false;
      (steps[0]?.el || fin).focus();
      return '';
    } catch {
      return 'You seem to be offline: nothing was signed.';
    }
  };
  for (const dep of left) {
    const st = signStep(s, dep, rd.read, (body) => post(dep, body, st));
    st.el.hidden = steps.length > 0;
    steps.push(st);
    flow.append(st.el);
  }
  flow.append(fin);
  el.replaceChildren(flow);
  el.dataset.state = 'ready';
  rd.look();
  return { el, spec: s, steps, reader: rd };
}
