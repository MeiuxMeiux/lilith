// Report capture (feedback kit): the last console errors and failed request paths, kept
// in memory only. Nothing leaves the page until the reporter has seen every item, dropped
// what they like and pressed send; the scrubber runs on each line before it is sent.
// Requests keep method + status + path only: never a body, header or query string.
export const MAX_CONSOLE = 50;
export const MAX_REQUESTS = 20;
const LINE = 300;

const RULES = [
  [/\bBearer\s+[\w.~+/=-]+/gi, 'Bearer [hidden]'],
  [/\beyJ[\w-]{6,}\.[\w-]{6,}\.[\w-]*/g, '[token]'],
  [/\b(pass(word)?|pwd|secret|token|api[_-]?key|key|auth(orization)?|session|cookie|csrf|sig(nature)?)(["']?\s*[:=]\s*["']?)[^\s"'&,;]+/gi, '$1$3[hidden]'],
  [/[\w.+-]+@[\w-]+(\.[\w-]+)+/g, '[email]'],
  [/\b(?:\d[ -]?){13,19}\b/g, '[number]'],
  [/\b[A-Fa-f0-9]{32,}\b/g, '[hex]'],
  [/\b[A-Za-z0-9+/_-]{40,}={0,2}/g, '[blob]'],
  [/(https?:\/\/[^\s?#]+)[?#][^\s]*/g, '$1'],
];

/** One line with secrets, emails, card-like numbers, long tokens and query strings removed. */
export function scrub(text) {
  let s = String(text ?? '').replace(/[\u0000-\u0008\u000b-\u001f\u007f]/g, ' ');
  for (const [re, to] of RULES) s = s.replace(re, to);
  return s.length > LINE ? `${s.slice(0, LINE - 1)}…` : s;
}

/** Path of a request URL only (no origin, query or hash); '' for a non-http(s) URL. */
export function pathOf(url, base = globalThis.location?.href) {
  try {
    const u = base ? new URL(String(url), base) : new URL(String(url));
    return /^https?:$/.test(u.protocol) ? u.pathname : '';
  } catch {
    return '';
  }
}

const text = (a) => a.map((x) => (x instanceof Error ? `${x.name}: ${x.message}` : typeof x === 'string' ? x : safe(x))).join(' ');
const safe = (x) => {
  try { return JSON.stringify(x); } catch { return String(x); }
};

/** A capture: ring buffers of console lines and failed requests, each item droppable. */
export function capture() {
  let seq = 0;
  const logs = [];
  const reqs = [];
  const push = (list, max, item) => {
    list.push({ id: ++seq, ...item });
    if (list.length > max) list.splice(0, list.length - max);
  };
  return {
    console(args) { push(logs, MAX_CONSOLE, { kind: 'console', text: scrub(text(args)) }); },
    request(method, url, status) {
      const path = pathOf(url);
      if (path) push(reqs, MAX_REQUESTS, { kind: 'request', text: `${String(method || 'GET').toUpperCase()} ${status || 'failed'} ${scrub(path)}` });
    },
    items: () => [...logs, ...reqs],
    drop(id) {
      for (const l of [logs, reqs]) {
        const i = l.findIndex((x) => x.id === id);
        if (i >= 0) l.splice(i, 1);
      }
    },
    clear() { logs.length = 0; reqs.length = 0; },
    /** The text to send: what is left after review, scrubbed again (belt and braces). */
    payload() {
      return [...logs, ...reqs].map((x) => `[${x.kind}] ${scrub(x.text)}`).join('\n');
    },
  };
}

/** Hook `w` (console.error, error events, rejections, fetch) into `cap`; returns undo. */
export function install(cap, w = globalThis) {
  const undo = [];
  const err = w.console?.error;
  if (err) {
    w.console.error = function (...a) { cap.console(a); return err.apply(this, a); };
    undo.push(() => { w.console.error = err; });
  }
  const onErr = (e) => cap.console([e.error || e.message || 'error']);
  const onRej = (e) => cap.console(['unhandled rejection:', e.reason]);
  w.addEventListener?.('error', onErr);
  w.addEventListener?.('unhandledrejection', onRej);
  undo.push(() => { w.removeEventListener?.('error', onErr); w.removeEventListener?.('unhandledrejection', onRej); });
  const f = w.fetch;
  if (f) {
    w.fetch = async function (input, init) {
      const url = typeof input === 'string' || input instanceof URL ? input : input?.url;
      const method = init?.method || input?.method || 'GET';
      try {
        const r = await f.call(this, input, init);
        if (!r.ok) cap.request(method, url, r.status);
        return r;
      } catch (e) {
        cap.request(method, url, 0);
        throw e;
      }
    };
    undo.push(() => { w.fetch = f; });
  }
  return () => undo.splice(0).forEach((u) => u());
}

/** Draw the review list into `ul`: every item visible with its own Remove button. */
export function review(ul, cap, onChange = () => {}) {
  const items = cap.items();
  ul.replaceChildren(...items.map((x) => {
    const li = document.createElement('li');
    li.dataset.kind = x.kind;
    const t = document.createElement('code');
    t.textContent = x.text;
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = 'Remove';
    b.setAttribute('aria-label', `Remove ${x.kind} line`);
    b.addEventListener('click', () => { cap.drop(x.id); review(ul, cap, onChange); onChange(); });
    li.append(t, b);
    return li;
  }));
  ul.hidden = items.length === 0;
  return items.length;
}
