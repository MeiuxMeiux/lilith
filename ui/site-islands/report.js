// Report island entry, tiny for the 8 kB budget: the form loads on first open only.
export default function report(el, load = () => import('./report-form.js')) {
  if (el.dataset.ready) return null;
  el.dataset.ready = '1';
  let b = el.querySelector('button[data-open]');
  if (!b) {
    b = document.createElement('button');
    b.type = 'button';
    b.dataset.open = '';
    b.textContent = 'Report a problem';
    el.prepend(b);
  }
  b.setAttribute('aria-expanded', 'false');
  let p;
  b.addEventListener('click', () => {
    p ??= load().then((m) => m.default(el, b));
  });
  return b;
}
