// li-command-palette logic (plain JS, tested without a DOM layout): fuzzy scoring, reading the
// light-DOM <li-command> children, and ranking. Ungrouped commands are fuzzy-filtered and
// sorted by score exactly as before; commands with a `group` attribute (already matched by a
// server, e.g. search hits) skip the filter and follow the scored ones in document order, the
// first row of each group carrying its label in `head`. `detail` is secondary text.

/** Fuzzy subsequence score (0 = no match); runs and word starts score higher. */
export function score(text, q) {
  if (!q) return 1;
  const t = text.toLowerCase();
  let s = 0, j = 0, run = 0;
  for (let i = 0; i < t.length && j < q.length; i++) {
    if (t[i] !== q[j]) { run = 0; continue; }
    j++;
    run++;
    s += run * 2 + (i === 0 || t[i - 1] === ' ' ? 3 : 0);
  }
  return j === q.length ? s : 0;
}

/** The commands under `host`: [{ i, value, text, hint, keys, group, detail }]. */
export function read(host) {
  return [...host.querySelectorAll('li-command')].map((c, i) => ({
    i,
    value: c.getAttribute('value') ?? c.textContent.trim(),
    text: c.textContent.trim(),
    hint: c.getAttribute('hint') ?? '',
    keys: c.getAttribute('keywords') ?? '',
    group: c.getAttribute('group') ?? '',
    detail: c.getAttribute('detail') ?? '',
  }));
}

/** Rows for query `q`: scored ungrouped commands first, then grouped ones (with `head`). */
export function rank(cmds, q) {
  const k = q.toLowerCase().replace(/\s+/g, '');
  const scored = cmds
    .filter((c) => !c.group)
    .map((c) => ({ ...c, head: '', s: Math.max(score(c.text, k), score(c.keys, k)) }))
    .filter((c) => c.s > 0)
    .sort((a, b) => b.s - a.s);
  const grouped = cmds.filter((c) => c.group);
  return [...scored, ...grouped.map((c, j) => ({ ...c, head: j && grouped[j - 1].group === c.group ? '' : c.group }))];
}

/** Rows rendered at most (NAV-PERF-FIX): the first CAP scored rows, then every grouped one
 * (a server already capped those); typing narrows the rest. */
export const CAP = 30;
export function cap(rows, n = CAP) {
  let kept = 0;
  return rows.filter((r) => r.group || kept++ < n);
}
