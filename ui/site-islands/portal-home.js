// Portal home (REL-18) over `<div data-island="portal-home">` on /account: what the enabled
// plugins offer this member, from GET /admin/api/account/portal (each entry's permission is
// checked live by the server; this island only draws what it gets). Signed out (401): a
// sign-in link. Links are same-origin paths only; anything else is dropped, never followed.
const h = (tag, { className, attrs = {} } = {}, ...kids) => {
  const n = document.createElement(tag);
  if (className) n.className = className;
  for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, v);
  n.append(...kids);
  return n;
};

export const API = '/admin/api/account/portal';
const SAFE = /^\/(?!\/)[A-Za-z0-9/_.-]*$/;

/** Entries worth drawing: a label and a same-origin path without traversal. */
export function clean(list) {
  return (Array.isArray(list) ? list : [])
    .filter((e) => e && typeof e.label === 'string' && e.label.trim() && typeof e.href === 'string'
      && SAFE.test(e.href) && !e.href.includes('..'))
    .map((e) => ({ label: e.label.slice(0, 60), href: e.href, blurb: typeof e.blurb === 'string' ? e.blurb.slice(0, 160) : '' }));
}

const say = (el, text, link) => {
  const p = h('p', { className: 'li-portal-note', attrs: { role: 'status' } }, text);
  if (link) p.append(' ', h('a', { attrs: { href: link.href } }, link.text));
  el.replaceChildren(p);
};

export default async function home(el) {
  if (el.dataset.ready) return null;
  el.dataset.ready = '1';
  let r;
  try {
    r = await fetch(API, { credentials: 'same-origin', headers: { accept: 'application/json' } });
  } catch {
    say(el, 'Could not reach the server. Try again in a moment.');
    return null;
  }
  if (r.status === 401) {
    el.dataset.state = 'signed-out';
    say(el, 'Sign in to see your account.', { href: '/admin', text: 'Sign in' });
    return null;
  }
  const j = r.ok ? await r.json().catch(() => null) : null;
  if (!j) { say(el, 'Could not load your account. Try again in a moment.'); return null; }
  const items = clean(j.entries);
  el.dataset.state = items.length ? 'listed' : 'empty';
  if (!items.length) { say(el, 'Nothing here yet. What this site offers members shows up here once it is switched on.'); return items; }
  const ul = h('ul', { className: 'li-portal-list' });
  for (const e of items) {
    const a = h('a', { className: 'li-portal-card', attrs: { href: e.href } }, h('span', { className: 'li-portal-label' }, e.label));
    if (e.blurb) a.append(h('span', { className: 'li-portal-blurb' }, e.blurb));
    ul.append(h('li', {}, a));
  }
  el.replaceChildren(ul);
  return items;
}
