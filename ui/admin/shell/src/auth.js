// First-run setup (A2-05) and passkey sign-in (A2-02) ceremonies. The setup token comes
// only from the URL fragment and travels only in a POST body, never a query string or
// request URL. Options and credentials use base64url JSON (the webauthn-rs wire shape).
// Nothing here stores or logs key material; the browser keeps the private key.
import { ApiError } from './api.js';
import { decodeOptions, encodeAssertion } from './stepup.js';

export const URLS = {
  setupBegin: '/admin/api/setup/begin',
  setupFinish: '/admin/api/setup/finish',
  signInBegin: '/admin/api/auth/sign-in/begin',
  signInFinish: '/admin/api/auth/sign-in/finish',
  appApprove: '/admin/api/auth/app/approve',
  recovery: '/admin/api/account/recovery',
  linkBegin: '/admin/api/auth/link/begin',
  linkFinish: '/admin/api/auth/link/finish',
  recoverBegin: '/admin/api/auth/recovery/begin',
  recoverFinish: '/admin/api/auth/recovery/finish',
};

const PUBLIC = { setup: 'setup', link: 'link', 'add-device': 'link', recover: 'recover', invite: 'invite', hearth: 'hearth', 'app-sign-in': 'handoff' };
/** Shell mode for a path: 'setup' | 'link' | 'recover' | 'invite' | 'hearth' | 'handoff' (public pages) else 'app'. */
export const modeFor = (path) => PUBLIC[/\/admin\/([a-z-]+)\/?$/.exec(String(path))?.[1]] ?? 'app';
/** The admin home for a public page path (where the app lives after sign-in). */
export const home = (path) => String(path).replace(/\/(setup|link|add-device|recover|invite|hearth)\/?$/, '/');

const dec = (s) => Uint8Array.from(atob(s.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0)).buffer;
const enc = (buf) => btoa(String.fromCharCode(...new Uint8Array(buf))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');

/** The setup token from a location hash ('' if absent or malformed). */
export function tokenFromHash(hash) {
  const t = String(hash ?? '').replace(/^#/, '');
  return /^[A-Za-z0-9_-]{16,256}$/.test(t) ? t : '';
}

/** True when this browser can run a passkey ceremony at all. */
export function supported(g = globalThis) {
  return Boolean(g.PublicKeyCredential && g.navigator?.credentials?.create && g.navigator?.credentials?.get);
}

/** JSON creation options -> PublicKeyCredentialCreationOptions. */
export function decodeCreation(o) {
  const pk = o?.publicKey ?? o ?? {};
  return {
    ...pk,
    challenge: dec(pk.challenge),
    user: { ...pk.user, id: dec(pk.user.id) },
    excludeCredentials: (pk.excludeCredentials ?? []).map((c) => ({ ...c, id: dec(c.id) })),
  };
}

/** PublicKeyCredential (attestation) -> JSON for the server. */
export function encodeAttestation(c) {
  return {
    id: c.id,
    rawId: enc(c.rawId),
    type: c.type,
    response: { attestationObject: enc(c.response.attestationObject), clientDataJSON: enc(c.response.clientDataJSON) },
    extensions: {},
  };
}

export const ERRORS = {
  NotAllowedError: 'The passkey prompt was closed or timed out. Nothing changed; try again when ready.',
  InvalidStateError: 'This device already holds a passkey for this admin. Use a different device or sign in instead.',
  SecurityError: 'The browser refused passkeys on this address. Open the admin on its own https address (or localhost).',
  AbortError: 'The passkey prompt was cancelled. Nothing changed.',
  unsupported: 'This browser cannot use passkeys. Use a current version of a major browser, or another device.',
  setup_link_dead: 'This setup link has expired or was already used. Restart the server to print a new one.',
  owner_exists: 'An owner already exists. Sign in instead.',
  setup_refused: 'The name or passkey was refused. Check the name and try again.',
  app_link_dead: 'This app sign-in has expired or was already used. Go back to the app and start again.',
  no_token: 'This page needs the setup link printed by the server at boot. Copy the whole link, including the part after #.',
  passkey_refused: 'That passkey was not recognised here. Try another passkey or device.',
  no_link: 'This page needs the whole add-device link, including the part after #. Make a new one on a signed-in device.',
  link_unknown: 'This add-device link is not valid. Make a new one on a signed-in device.',
  link_dead: 'This add-device link expired or was already used. Make a new one on a signed-in device.',
  link_busy: 'This link is being used on another device right now. Finish there, or make a new link.',
  bad_code: 'That recovery code was not accepted. Check it and try again; each code works once.',
  code_busy: 'That code is being used in another window. Finish there, or wait a minute and try again.',
  codes_failed: 'Your passkey works, but the recovery codes could not be made. Try again.',
  too_many: 'Too many tries. Wait a minute, then try again.',
  network: 'The server could not be reached. Check the connection and try again.',
  other: 'Something went wrong. Try again.',
};

// Public add-a-passkey refusals by status (apps/lilithd account_recovery.rs, devices/http.rs).
const BY_PHASE = {
  setup: { 410: 'setup_link_dead', 409: 'owner_exists', 400: 'setup_refused' },
  app: { 410: 'app_link_dead', 401: 'passkey_refused', 400: 'passkey_refused', 429: 'too_many' },
  link: { 404: 'link_unknown', 410: 'link_dead', 409: 'link_busy', 400: 'passkey_refused', 403: 'passkey_refused', 429: 'too_many' },
  recover: { 401: 'bad_code', 409: 'code_busy', 400: 'passkey_refused', 429: 'too_many' },
};

/** Any ceremony failure -> one plain sentence. `phase`: setup, sign_in, app, link or recover. */
export function plainError(e, phase = 'sign_in') {
  if (ERRORS[e?.name] && e.name !== 'ApiError') return ERRORS[e.name];
  if (e instanceof ApiError) {
    if (e.kind === 'network') return ERRORS.network;
    if (BY_PHASE[phase]) return ERRORS[BY_PHASE[phase][e.status]] ?? ERRORS.other;
    if (e.kind === 'sign_in' || e.status === 400) return ERRORS.passkey_refused;
  }
  return ERRORS.other;
}

/** True for the "user closed the prompt" outcomes (nothing was sent to finish). */
export const cancelled = (e) => e?.name === 'NotAllowedError' || e?.name === 'AbortError';

// One creation ceremony: `begun` is the begin POST already in flight, then the finish POST.
export async function ceremony(post, begun, finishUrl, label, creds) {
  const begin = await begun;
  const cred = await creds.create({ publicKey: decodeCreation(begin.options) });
  if (!cred) throw Object.assign(new Error('cancelled'), { name: 'NotAllowedError' });
  return post(finishUrl, { challenge: begin.challenge, credential: encodeAttestation(cred), label });
}

/** Register the first owner. Resolves the finish body ({ok, csrf}). */
export const runSetup = (post, token, name, creds = globalThis.navigator?.credentials) =>
  ceremony(post, post(URLS.setupBegin, { token, name }), URLS.setupFinish, 'first passkey', creds);

/** Add a passkey without a session (add link or recovery code). Resolves the finish body. */
export function runAdd(post, kind, body, label, creds = globalThis.navigator?.credentials) {
  if (kind === 'link') return ceremony(post, post(URLS.linkBegin, body), URLS.linkFinish, label, creds);
  return ceremony(post, post(URLS.recoverBegin, body), URLS.recoverFinish, label, creds);
}

/** Sign in with a discoverable passkey (no username, empty allowCredentials). With `request`
 *  (LILITH-R3-17) the same assertion approves that app's sign-in instead: {redirect}. */
export async function runSignIn(post, creds = globalThis.navigator?.credentials, request = '') {
  const begin = await post(URLS.signInBegin, {});
  const publicKey = { ...decodeOptions(begin.options), allowCredentials: [] };
  const cred = await creds.get({ publicKey, mediation: 'optional' });
  if (!cred) throw Object.assign(new Error('cancelled'), { name: 'NotAllowedError' });
  const proof = { challenge: begin.challenge, credential: encodeAssertion(cred) };
  return request ? post(URLS.appApprove, { request, ...proof }) : post(URLS.signInFinish, proof);
}

/** Recovery codes from the finish body, else freshly made. Throws on any failure or an
 *  empty set, so setup can show the error and offer a retry (never a silent skip). */
export async function recoveryCodes(finish, post) {
  const given = finish?.codes ?? finish?.recovery?.codes;
  if (Array.isArray(given) && given.length) return given.map(String);
  const v = await post(URLS.recovery, {});
  if (!Array.isArray(v?.codes) || !v.codes.length) throw new ApiError('http', 'no codes', 200);
  return v.codes.map(String);
}
