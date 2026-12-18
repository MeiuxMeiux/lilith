// Member sign-in island (DD-16) over a server `<section data-island="sign-in" data-next="/me">`.
// Two modes on one page: the emailed link lands here as `/sign-in#<token>` (the token stays in
// the fragment, so no server log or Referer sees it); the island clears the fragment first,
// POSTs it to /admin/api/auth/magic/redeem and goes to `data-next` on success. Without a token
// it offers an email form that POSTs /admin/api/auth/magic; every allowed answer is the same
// neutral text (no account enumeration). Text input + button only, in the portal.css li-hh-* look.
export const API = '/admin/api/auth/magic';
export const ERR = {
  bad_link: 'That link has expired or was already used. Ask for a new one below.',
  rate_limited: 'Too many tries. Wait a few minutes and try again.',
  bad_address: 'That does not look like an email address.',
};
const TOKEN = /^[A-Za-z0-9_-]{16,256}$/;
const NEXT = /^\/[A-Za-z0-9/_-]{0,80}$/;

/** The token from a `#<token>` fragment, or '' (junk never leaves the page). */
export const tokenOf = (hash) => { const t = String(hash || '').replace(/^#/, '').trim(); return TOKEN.test(t) ? t : ''; };
/** Where to go after sign-in: a same-site path only, else /me. */
export const nextOf = (v) => (NEXT.test(String(v || '')) && !String(v).startsWith('//') ? String(v) : '/me');
/** A loose address check before the server's own. */
export const emailOk = (e) => /^[^\s@]{1,64}@[^\s@]{1,190}\.[^\s@]{2,}$/.test(e);

async function post(path, body) {
  try {
    const r = await fetch(API + path, { method: 'POST', credentials: 'same-origin', headers: { accept: 'application/json', 'content-type': 'application/json' }, body: JSON.stringify(body) });
    const j = await r.json().catch(() => ({}));
    return { ok: r.ok, j, t: r.ok ? '' : ERR[j.error] || `That did not work (${r.status}). Try again.` };
  } catch {
    return { ok: false, j: {}, t: 'You seem to be offline. Try again in a moment.' };
  }
}

const h = (tag, props = {}, ...kids) => {
  const { attrs = {}, ...rest } = props;
  const e = Object.assign(document.createElement(tag), rest);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  e.append(...kids);
  return e;
};

function form(el, status) {
  const input = h('input', { className: 'li-hh-input li-si-email', type: 'email', name: 'email', autocomplete: 'email', required: true, attrs: { inputmode: 'email', 'aria-label': 'Email address' } });
  const btn = h('button', { className: 'li-hh-btn li-si-send', type: 'submit', textContent: 'Email me a sign-in link' });
  const f = h('form', { className: 'li-hh-section li-hh-form li-si-form', noValidate: true }, h('label', { className: 'li-hh-field li-hh-label', textContent: 'Your email' }, input), btn);
  f.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    const email = input.value.trim();
    if (!emailOk(email)) { status.textContent = ERR.bad_address; input.focus(); return; }
    btn.disabled = true;
    const r = await post('', { email });
    btn.disabled = false;
    status.textContent = r.ok ? String(r.j.message || 'If that address has an account, a sign-in link is on its way.') : r.t;
    el.dataset.state = r.ok ? 'sent' : 'refused';
  });
  return f;
}

export default async function signIn(el, loc = globalThis.location, go = (p) => loc.assign(p)) {
  if (el.dataset.ready) return null;
  el.dataset.ready = '1';
  const status = h('p', { className: 'li-hh-status li-si-status', attrs: { role: 'status', 'aria-live': 'polite' } });
  const token = tokenOf(loc?.hash);
  if (loc?.hash) globalThis.history?.replaceState?.(null, '', loc.pathname + (loc.search || '')); // drop the token from the bar + history
  if (token) {
    el.dataset.state = 'redeeming';
    el.replaceChildren(status);
    status.textContent = 'Signing you in…';
    const r = await post('/redeem', { token });
    if (r.ok) { el.dataset.state = 'signed-in'; status.textContent = 'Signed in.'; go(nextOf(el.dataset.next)); return { el, state: 'signed-in' }; }
    status.textContent = r.t;
  }
  el.replaceChildren(status, form(el, status));
  el.dataset.state = el.dataset.state === 'redeeming' ? 'refused' : 'ready';
  return { el, state: el.dataset.state };
}
