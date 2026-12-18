// Admin fetch client. Every mutating request carries the session's CSRF header
// (A2-04: `x-csrf-token`, a tagged hash of the cookie token). A 401 whose
// WWW-Authenticate starts with `StepUp` runs the injected `stepUp()` (a passkey
// assertion) and retries the request exactly once. A 403 `{"error":"csrf"}` becomes a
// typed ApiError with a plain-language message instead of a silent failure. Other
// failures are kind 'http' and keep the server's JSON on `body` (null when none).

export const CSRF_HEADER = 'x-csrf-token';
const SAFE = new Set(['GET', 'HEAD', 'OPTIONS']);

export class ApiError extends Error {
  /** @param {'csrf'|'sign_in'|'step_up'|'step_up_cancelled'|'http'|'network'} kind */
  constructor(kind, message, status = 0) {
    super(message);
    this.name = 'ApiError';
    this.kind = kind;
    this.status = status;
  }
}

export const MESSAGES = {
  csrf: 'This page is out of date with your session (security token mismatch). Reload the page and try again.',
  sign_in: 'Your session has ended. Sign in again to continue.',
  step_up: 'This action needs a fresh passkey confirmation, and it was not accepted.',
  step_up_cancelled: 'Passkey confirmation was cancelled, so the action was not performed.',
  network: 'The server could not be reached. Check the connection and try again.',
};

/** True when a response carries A2-04's step-up hint. */
export function wantsStepUp(res) {
  return res.status === 401 && /^StepUp\b/.test(res.headers.get('www-authenticate') ?? '');
}

async function errorOf(res) {
  let parsed = null;
  try {
    parsed = await res.clone().json();
  } catch {
    parsed = null;
  }
  const code = parsed?.error ?? '';
  if (res.status === 403 && code === 'csrf') return new ApiError('csrf', MESSAGES.csrf, 403);
  if (res.status === 401 && code !== 'step_up_required') return new ApiError('sign_in', MESSAGES.sign_in, 401);
  if (res.status === 401) return new ApiError('step_up', MESSAGES.step_up, 401);
  const err = new ApiError('http', `Request failed (${res.status}).`, res.status);
  err.body = parsed; // the server's JSON (e.g. a 409 holder), null when none
  return err;
}

/**
 * @param {{ fetch?: typeof fetch, csrf?: () => string, stepUp?: () => Promise<boolean>,
 *           onCsrf?: (t: string) => void }} o
 */
export function client(o = {}) {
  const doFetch = o.fetch ?? ((...a) => globalThis.fetch(...a));
  const csrf = o.csrf ?? (() => '');
  const stepUp = o.stepUp ?? (async () => false);

  async function send(url, init) {
    const method = (init.method ?? 'GET').toUpperCase();
    const headers = new Headers(init.headers);
    headers.set('accept', 'application/json');
    if (!SAFE.has(method)) headers.set(CSRF_HEADER, csrf());
    let res;
    try {
      res = await doFetch(url, { ...init, method, headers, credentials: 'same-origin' });
    } catch (e) {
      if (e?.name === 'AbortError') throw e; // a caller's abort is not a network failure
      throw new ApiError('network', MESSAGES.network);
    }
    // A rotated session hands back its new CSRF token; keep using the fresh one.
    const fresh = res.headers.get(CSRF_HEADER);
    if (fresh && o.onCsrf) o.onCsrf(fresh);
    return res;
  }

  /** fetch() that resolves to an ok Response or throws ApiError. */
  async function request(url, init = {}) {
    let res = await send(url, init);
    if (wantsStepUp(res)) {
      if (!(await stepUp())) throw new ApiError('step_up_cancelled', MESSAGES.step_up_cancelled, 401);
      res = await send(url, init); // exactly one retry
    }
    if (!res.ok) throw await errorOf(res);
    return res;
  }

  const json = async (url, init) => {
    const res = await request(url, init);
    return res.status === 204 ? null : res.json();
  };
  const body = (method, v) => ({ method, headers: { 'content-type': 'application/json' }, body: JSON.stringify(v) });

  return {
    request,
    json,
    get: (url) => json(url),
    post: (url, v) => json(url, body('POST', v)),
    put: (url, v) => json(url, body('PUT', v)),
    del: (url) => json(url, { method: 'DELETE' }),
  };
}
