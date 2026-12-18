// Report form, loaded on first open (contract: render::report, plugins/tickets web).
// A server form.li-report is enhanced in place (never nested): GET refreshes its hidden
// bot fields, the POST body is FormData(form) + shots. Fields refetch after each POST.
import { say } from './report-words.js';
import { capture, hint, thumbs } from './report-shots.js';

export const NEW = '/p/tickets/new';
const KINDS = [['bug', 'Bug'], ['question', 'Question'], ['idea', 'Idea']];

function h(tag, props = {}, ...kids) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
}

// PoW (BETA-SEC-T4): smallest n so sha256(`${pc}:${n}`) has the challenge's bits zero bits
const zeros = (v, z = Math.clz32(v.getUint32(0))) => (z < 32 ? z : 32 + Math.clz32(v.getUint32(4)));
export async function solve(pc, c = crypto.subtle) {
  const bits = +pc.split('.')[2] || 0;
  for (let n = 0; ; n += 64) {
    const ds = await Promise.all([...Array(64)].map((_, i) => c.digest('SHA-256', new TextEncoder().encode(`${pc}:${n + i}`))));
    const i = ds.findIndex((d) => zeros(new DataView(d)) >= bits);
    if (i >= 0) return String(n + i);
  }
}
const work = (st, pc) => (st.pow?.[0] === pc ? st.pow : (st.pow = [pc, solve(pc)]))[1];
const field = (label, input) => h('label', {}, h('span', {}, label), input);

// Own form for a bare [data-island=report] mount.
function build(el, opener, st) {
  const title = h('input', { name: 'title', required: true, maxLength: 120 });
  const body = h('textarea', { name: 'body', required: true, maxLength: 8000, rows: 5 });
  const kinds = h('div', { role: 'radiogroup' });
  kinds.setAttribute('aria-label', 'Kind');
  const pick = (k) => {
    st.kind = k;
    for (const b of kinds.children) b.setAttribute('aria-checked', String(b.value === k));
  };
  for (const [k, l] of KINDS) {
    const b = h('button', { type: 'button', value: k, textContent: l, role: 'radio' });
    b.addEventListener('click', () => pick(k));
    kinds.append(b);
  }
  pick('bug');
  const files = h('input', { type: 'file', multiple: true, accept: 'image/png,image/jpeg,image/webp' });
  const form = h('form', { className: 'li-report-form' },
    field('Title', title), field('What happened?', body), kinds, field('Screenshots (up to 3)', files),
    h('button', { type: 'submit', textContent: 'Send report' }));
  const panel = h('div', { className: 'li-report-panel', id: `li-report-${Math.random().toString(36).slice(2, 8)}` }, form);
  opener.setAttribute('aria-controls', panel.id);
  el.append(panel);
  opener.addEventListener('click', () => {
    panel.hidden = !panel.hidden;
    opener.setAttribute('aria-expanded', String(!panel.hidden));
    if (!panel.hidden) title.focus();
  });
  opener.setAttribute('aria-expanded', 'true');
  return form;
}

function put(form, k, v) {
  const i = [...form.elements].find((e) => e.name === k) || form.appendChild(h('input', { type: 'hidden', name: k }));
  i.value = v;
}

export default function open(el, opener) {
  const st = { fields: null, csrf: '', kind: 'bug', shots: [], pow: null };
  const own = el.matches('form.li-report') ? el : el.querySelector('form.li-report');
  const form = own || build(el, opener, st);
  if (own) opener.hidden = true;
  const files = form.querySelector('input[type=file]');
  const ul = h('ul', { className: 'li-report-shots' });
  const status = h('p', { role: 'status' });
  files.closest('label').after(ul, status);
  const sends = () => form.querySelectorAll('button[type=submit]');

  const tell = (msg) => { status.textContent = msg; };
  const redraw = () => thumbs(ul, st.shots, (i) => { st.shots.splice(i, 1); redraw(); });
  const add = (f) => {
    const why = hint(st.shots.length, f);
    if (why) return tell(say(422, why));
    st.shots.push(f); redraw();
  };
  files.addEventListener('change', () => { tell(''); for (const f of files.files) add(f); files.value = ''; });
  files.addEventListener('li-files', (e) => { tell(''); for (const f of e.detail) add(f); }); // drop zones
  const md = navigator.mediaDevices;
  if (md && md.getDisplayMedia) {
    const cap = h('button', { type: 'button', textContent: 'Capture this page' });
    cap.addEventListener('click', async () => {
      tell('');
      try { add(await capture(md)); } catch { tell('No screenshot was taken.'); }
    });
    files.closest('label').after(cap);
  }

  const load = async (quiet) => {
    try {
      const r = await fetch(NEW, { credentials: 'same-origin', headers: { accept: 'application/json' } });
      const j = r.ok ? await r.json() : {};
      st.fields = j.fields || null;
      st.csrf = j.csrf || '';
      for (const [k, v] of Object.entries(st.fields || {})) put(form, k, v);
      if (own && st.csrf) put(form, 'csrf', st.csrf);
      if (st.fields?._pc) work(st, st.fields._pc).catch(() => {});
      if (!st.fields && !quiet) tell(say(r.status, j.error));
    } catch {
      if (!quiet) tell(say(0, 'offline'));
    }
  };

  form.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    if (!st.fields && !own) return tell(say(403, 'bot'));
    for (const b of sends()) b.disabled = true;
    tell('Sending…');
    const pc = form.elements.namedItem('_pc')?.value;
    if (pc) put(form, '_ps', await work(st, pc).catch(() => ''));
    const fd = new FormData(form);
    fd.delete('shot');
    fd.set('title', fd.get('title').trim());
    fd.set('kind', own ? ev.submitter?.value || 'bug' : st.kind);
    if (!fd.has('page_url')) fd.set('page_url', location.pathname); // own path: the server joins its origin
    for (const f of st.shots) fd.append('shot', f, f.name);
    const headers = { accept: 'application/json' };
    const csrf = st.csrf || fd.get('csrf');
    if (csrf) headers['x-csrf-token'] = csrf;
    try {
      const r = await fetch(NEW, { method: 'POST', body: fd, credentials: 'same-origin', headers });
      const j = await r.json().catch(() => ({}));
      if (r.status === 201) {
        for (const k of ['title', 'body']) form.elements[k].value = '';
        st.shots = [];
        redraw();
        tell(`Thanks! Your report is #${j.number}.`);
      } else {
        tell(say(r.status, j.error));
        if (j.field === 'title' || j.field === 'body') form.elements[j.field].focus();
      }
    } catch {
      tell(say(0, 'offline'));
    }
    st.fields = null;
    await load(true);
    for (const b of sends()) b.disabled = false;
  });

  form.elements.title.focus();
  return load();
}
