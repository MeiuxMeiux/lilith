// The session's CSRF token for site islands: the section's data-csrf when the server rendered
// one, else GET /skin/feedback (any signed-in session's token; '' signed out), asked once per
// page and kept on the element. A signed-out answer is not cached (sign-in reloads anyway).
let once = null;

export async function csrf(el) {
  if (el?.dataset?.csrf) return el.dataset.csrf;
  once ??= fetch('/skin/feedback', { credentials: 'same-origin', headers: { accept: 'application/json' } })
    .then((r) => (r.ok ? r.json() : {})).then((j) => String(j?.csrf || '')).catch(() => '');
  const t = await once;
  if (!t) once = null;
  else if (el?.dataset) el.dataset.csrf = t;
  return t;
}
