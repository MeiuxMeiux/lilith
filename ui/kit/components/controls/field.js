// Shared plumbing for the kit controls (card H14-04): option lists, roving focus and the
// real form field under each control. Idea from mobile UI kits (the real field always
// stays in the DOM so forms, FormData and labels keep working); here the field is an
// <input type="hidden"> child in the host's light DOM, so it submits with the parent form.

const text = (v, max) => (v == null ? '' : String(v).trim().slice(0, max));

/** Normalize options: strings or {value,label,description?,badge?,disabled?,children?}. */
export function options(list, depth = 0) {
  if (!Array.isArray(list) || depth > 4) return [];
  const seen = new Set();
  const out = [];
  for (const o of list) {
    const value = text(typeof o === 'object' && o ? o.value : o, 128);
    if (!value || seen.has(value)) continue;
    seen.add(value);
    const obj = typeof o === 'object' && o ? o : {};
    out.push({
      value,
      label: text(obj.label, 96) || value,
      description: text(obj.description, 240),
      badge: text(obj.badge, 16),
      disabled: obj.disabled === true,
      children: options(obj.children, depth + 1),
    });
  }
  return out;
}

/** Keep one hidden input per value under `host` (named `name`); none when unnamed. */
export function mirror(host, name, values) {
  const old = [...host.children].filter((c) => c.localName === 'input' && c.hasAttribute('data-li-field'));
  const vals = name ? values.filter((v) => v !== '' && v != null) : [];
  for (const f of old.slice(vals.length)) f.remove();
  vals.forEach((v, i) => {
    let f = old[i];
    if (!f) {
      f = document.createElement('input');
      f.setAttribute('type', 'hidden');
      f.setAttribute('data-li-field', '');
      host.append(f);
    }
    f.name = name;
    f.value = String(v);
  });
}

const STEP = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 };

/** Index to move to from `i` among `n` items for `key` (wraps); -1 when not a nav key. */
export function step(key, i, n) {
  if (!n) return -1;
  if (key === 'Home') return 0;
  if (key === 'End') return n - 1;
  const s = STEP[key];
  return s === undefined ? -1 : (i + s + n) % n;
}

/** The one tab stop of a single-choice group: the chosen enabled option, else the first. */
export function stop(opts, value) {
  const i = opts.findIndex((o) => o.value === value && !o.disabled);
  return i >= 0 ? i : opts.findIndex((o) => !o.disabled);
}

/**
 * Roving keydown for a list of buttons inside `root` matching `sel`: arrows/Home/End move
 * focus over enabled buttons and call `onmove(button)`. Returns true when handled.
 */
export function rove(e, root, sel, onmove) {
  const btns = [...root.querySelectorAll(sel)].filter((b) => !b.disabled);
  const i = btns.indexOf(e.target);
  const to = step(e.key, i < 0 ? 0 : i, btns.length);
  if (to < 0 || i < 0) return false;
  e.preventDefault();
  btns[to].focus();
  onmove?.(btns[to]);
  return true;
}

/** Find the path [node, ...] to `value` in an options tree; [] when absent. */
export function pathTo(tree, value) {
  for (const n of tree) {
    if (n.value === value && !n.children.length) return [n];
    const sub = pathTo(n.children, value);
    if (sub.length) return [n, ...sub];
  }
  return [];
}
