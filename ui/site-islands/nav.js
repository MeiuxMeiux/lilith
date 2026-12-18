// Header nav sheet island (lilith-skin render/nav.rs + nav.css). The server markup already
// works without JS (the Menu link targets #li-nav, :target opens the sheet); this upgrades it
// to a modal sheet: aria-expanded, focus moves in and is trapped, Esc / Close / scrim / a link
// close it and focus returns to Menu, page scroll is locked while open. Narrow screens only:
// widening the window closes it. Motion lives in CSS behind prefers-reduced-motion.
const NARROW = '(max-width: 47.99rem)';
const FOCUSABLE = 'a[href], button:not([disabled]), [tabindex]:not([tabindex="-1"])';

export default function nav(el, w = window) {
  const d = w.document;
  const open = el.querySelector('.li-nav-open');
  const sheet = el.querySelector('.li-nav-sheet');
  const close = el.querySelector('.li-nav-close');
  if (!open || !sheet || !close || el.liNav) return null;
  open.setAttribute('role', 'button');
  close.setAttribute('role', 'button');
  const items = () => [...sheet.querySelectorAll(FOCUSABLE)];
  const isOpen = () => el.hasAttribute('data-open');

  const key = (e) => {
    if (!isOpen()) return;
    if (e.key === 'Escape') { e.preventDefault(); hide(true); return; }
    if (e.key !== 'Tab') return;
    const f = items();
    const [first, last] = [f[0], f[f.length - 1]];
    if (e.shiftKey && (d.activeElement === first || !sheet.contains(d.activeElement))) {
      e.preventDefault(); last.focus();
    } else if (!e.shiftKey && (d.activeElement === last || !sheet.contains(d.activeElement))) {
      e.preventDefault(); first.focus();
    }
  };
  function show() {
    el.setAttribute('data-open', '');
    d.documentElement.setAttribute('data-li-nav-open', '');
    open.setAttribute('aria-expanded', 'true');
    sheet.setAttribute('role', 'dialog');
    sheet.setAttribute('aria-modal', 'true');
    sheet.setAttribute('aria-label', 'Menu');
    d.addEventListener('keydown', key, true);
    (sheet.querySelector('[aria-current="page"]') || close).focus();
  }
  function hide(refocus) {
    if (!isOpen()) return;
    el.removeAttribute('data-open');
    d.documentElement.removeAttribute('data-li-nav-open');
    open.setAttribute('aria-expanded', 'false');
    for (const a of ['role', 'aria-modal', 'aria-label']) sheet.removeAttribute(a);
    d.removeEventListener('keydown', key, true);
    if (refocus) open.focus();
  }

  open.addEventListener('click', (e) => { e.preventDefault(); isOpen() ? hide(true) : show(); });
  close.addEventListener('click', (e) => { e.preventDefault(); hide(true); });
  // The scrim is the nav's own ::before, so a click on it lands on the nav element itself.
  el.addEventListener('click', (e) => { if (e.target === el) hide(true); });
  sheet.addEventListener('click', (e) => {
    if (e.target.closest?.('li a')) hide(false);
  });
  // role=button links: Enter already clicks a link; Space should too.
  open.addEventListener('keydown', (e) => { if (e.key === ' ') { e.preventDefault(); open.click(); } });
  close.addEventListener('keydown', (e) => { if (e.key === ' ') { e.preventDefault(); close.click(); } });
  const mq = w.matchMedia?.(NARROW);
  mq?.addEventListener?.('change', (e) => { if (!e.matches) hide(false); });
  if (w.location?.hash === '#li-nav') w.history?.replaceState?.(null, '', w.location.pathname + w.location.search);
  el.liNav = { show, hide, isOpen };
  return el.liNav;
}
