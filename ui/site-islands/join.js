// Member sign-up island (DD-39) over `<section data-island="join" data-next="/me" data-sign-in="/sign-in">`.
// Name + email, then a passkey: GET sign-up/begin hands out the public-form fields; the POST waits
// out the form's 2 s floor; the passkey is made (sign-up/finish), then used once to sign in
// (sign-in/begin+finish) and the page goes to `data-next`. The handle is derived from the name
// (never shown) and re-drawn on handle_taken. Text inputs + buttons only, the portal.css li-hh-* look.
import { create, get, supported } from './join-passkey.js';

export const U = '/admin/api/auth';
export const ERR = {
  not_found: 'Sign-up is not open right now.',
  bad_name: 'Please give your name (up to 60 characters).',
  bad_email: 'That does not look like an email address.',
  passkey_refused: 'The passkey was not accepted. Try again.',
  cancelled: 'No passkey was saved. Press the button to try again.',
  rate_limited: 'Too many tries. Wait a few minutes and try again.',
  unsupported: 'This browser cannot make a passkey. Try a current phone or computer browser.',
};
export const FLOOR_MS = 2300;
const NEXT = /^\/[A-Za-z0-9/_-]{0,80}$/;

/** Same-site path only, else /me. */
export const nextOf = (v) => (NEXT.test(String(v || '')) && !String(v).startsWith('//') ? String(v) : '/me');
/** A loose address check before the server's own. */
export const emailOk = (e) => /^[^\s@]{1,64}@[^\s@]{1,190}\.[^\s@]{2,}$/.test(e);
/** A handle from a name: a-z0-9 words joined by '-', then '-' + 4 digits (3-30 chars). */
export function handleOf(name, rnd = Math.random) {
  const base = String(name || '').normalize('NFKD').replace(/[̀-ͯ]/g, '').toLowerCase()
    .replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 20).replace(/-+$/, '');
  return `${base.length >= 2 ? base : 'guardian'}-${String(Math.floor(rnd() * 9000) + 1000)}`;
}

async function call(method, path, body, form = false) {
  try {
    const headers = { accept: 'application/json' };
    if (body !== undefined) headers['content-type'] = form ? 'application/x-www-form-urlencoded' : 'application/json';
    const r = await fetch(U + path, { method, credentials: 'same-origin', headers,
      body: body === undefined ? undefined : form ? new URLSearchParams(body).toString() : JSON.stringify(body) });
    const j = await r.json().catch(() => ({}));
    return { ok: r.ok, status: r.status, j, t: r.ok ? '' : ERR[j.error] || ERR[r.status === 429 ? 'rate_limited' : ''] || `That did not work (${r.status}). Try again.` };
  } catch {
    return { ok: false, status: 0, j: {}, t: 'You seem to be offline. Try again in a moment.' };
  }
}

const wait = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));
const cancelled = (e) => e?.name === 'NotAllowedError' || e?.name === 'AbortError' || e?.message === 'cancelled';

/** The public-form fields + when they were handed out (the floor counts from then). */
export const fields = async (now = () => Date.now()) => ({ ...(await call('GET', '/sign-up/begin')), at: now() });

/** Sign-up begin (handle re-drawn up to 3x) + passkey; `{made}` or `{t}`. `pre` = prefetched fields. */
async function make({ name, email }, { floor, nav, now, pre }) {
  let begun;
  for (let i = 0; i < 3; i++) {
    const f = i === 0 && pre?.ok ? pre : await fields(now);
    if (!f.ok) return { t: f.t };
    await wait(floor - (now() - f.at));
    begun = await call('POST', '/sign-up/begin', { ...f.j.fields, handle: handleOf(name), display_name: name, email }, true);
    if (begun.j.error !== 'handle_taken' && begun.j.error !== 'bad_handle') break;
  }
  if (!begun.ok || !begun.j.challenge) return { t: begun.t || ERR.passkey_refused };
  try { return { made: { challenge: begun.j.challenge, credential: await create(begun.j.options, nav) } }; } catch (e) { return { t: cancelled(e) ? ERR.cancelled : ERR.passkey_refused }; }
}

/** The whole sign-up: make (or reuse `pending`), finish, then sign in with the new passkey.
 *  A finish lost to 429/offline returns `pending` so the next press only re-sends finish. */
export async function join(who, opt = {}) {
  const o = { floor: FLOOR_MS, nav: globalThis.navigator, now: () => Date.now(), ...opt };
  let made = o.pending;
  if (!made) { const m = await make(who, o); if (!m.made) return { ok: false, t: m.t }; made = m.made; }
  const done = await call('POST', '/sign-up/finish', { ...made, label: 'passkey' });
  if (!done.ok) return { ok: false, t: done.t, pending: done.status === 429 || done.status === 0 ? made : null };
  const sb = await call('POST', '/sign-in/begin', {});
  if (!sb.ok) return { ok: true, signedIn: false };
  try {
    const a = await get(sb.j.options, o.nav);
    const si = await call('POST', '/sign-in/finish', { challenge: sb.j.challenge, credential: a });
    return { ok: true, signedIn: si.ok };
  } catch { return { ok: true, signedIn: false }; }
}

const h = (tag, props = {}, ...kids) => {
  const { attrs = {}, ...rest } = props;
  const e = Object.assign(document.createElement(tag), rest);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  e.append(...kids);
  return e;
};
const field = (label, input) => h('label', { className: 'li-hh-field li-hh-label', textContent: label }, input);

export default async function mountJoin(el, loc = globalThis.location, go = (p) => loc.assign(p), opt = {}) {
  if (el.dataset.ready) return null;
  el.dataset.ready = '1';
  const status = h('p', { className: 'li-hh-status li-jn-status', attrs: { role: 'status', 'aria-live': 'polite' } });
  const signIn = h('a', { className: 'li-hh-link li-jn-sign-in', href: nextOf(el.dataset.signIn || '/sign-in'), textContent: 'Already have an account? Sign in' });
  if (!supported(opt.g ?? globalThis)) {
    status.textContent = ERR.unsupported;
    el.replaceChildren(status, signIn);
    el.dataset.state = 'unsupported';
    return { el, state: 'unsupported' };
  }
  // The fields are asked on first focus (a page view spends no sign-up limiter token);
  // closed sign-up says so then, before anything is typed.
  let pre = null, pending = null;
  const closed = () => { status.textContent = ERR.not_found; el.replaceChildren(status, signIn); el.dataset.state = 'closed'; };
  const warm = () => { pre ??= fields().then((r) => { if (r.status === 404) closed(); return r; }); return pre; };
  const name = h('input', { className: 'li-hh-input li-jn-name', type: 'text', name: 'name', autocomplete: 'name', required: true, maxLength: 60 });
  const email = h('input', { className: 'li-hh-input li-jn-email', type: 'email', name: 'email', autocomplete: 'email', required: true, attrs: { inputmode: 'email' } });
  const btn = h('button', { className: 'li-hh-btn li-jn-send', type: 'submit', textContent: 'Make my account with a passkey' });
  const f = h('form', { className: 'li-hh-section li-hh-form li-jn-form', noValidate: true }, field('Your name', name), field('Your email', email), btn);
  f.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    const who = { name: name.value.trim(), email: email.value.trim() };
    if (!who.name || who.name.length > 60) { status.textContent = ERR.bad_name; name.focus(); return; }
    if (!emailOk(who.email)) { status.textContent = ERR.bad_email; email.focus(); return; }
    btn.disabled = true;
    el.dataset.state = 'working';
    status.textContent = 'Making your account…';
    const r = await join(who, { ...opt, pre: await warm(), pending });
    pre = null;
    pending = r.pending ?? null;
    btn.disabled = false;
    if (!r.ok) { el.dataset.state = 'refused'; status.textContent = r.t; return; }
    el.dataset.state = r.signedIn ? 'signed-in' : 'made';
    status.textContent = r.signedIn ? 'Account made. Taking you to your family page…' : 'Account made. Sign in with your passkey or an emailed link.';
    if (r.signedIn) go(nextOf(el.dataset.next));
    else el.replaceChildren(status, signIn);
  });
  for (const i of [name, email]) i.addEventListener('focus', warm, { once: true });
  el.replaceChildren(status, f, signIn);
  el.dataset.state = 'ready';
  return { el, state: 'ready' };
}
