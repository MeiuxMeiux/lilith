// BURN-LILITH-L1-06 credential status (GET /p/sms/admin/credentials, sms.manage):
// { mode: off|house|byo, ready, missing: [plain words], sender, key: {fingerprint, last4}|null,
//   cap_micros } built from the host Plan + vault metadata. Never a key value: anything that
// is not a fingerprint or a last-four shape is dropped. House keys are keeper-only (MSG-05).
import { need } from './api.js';
import { dollars } from './words.js';

export const CREDS = '/p/sms/admin/credentials';
export const MODES = [
  { value: 'off', label: 'Off' },
  { value: 'house', label: 'House keys (unavailable)', disabled: true },
  { value: 'byo', label: 'Your own keys' },
];
const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const mode = (v) => (MODES.some((m) => m.value === v) ? v : 'off');
const fp = (v) => (/^[0-9a-f:]{8,95}$/i.test(str(v)) ? v : '');
const four = (v) => (/^[A-Za-z0-9]{1,4}$/.test(str(v)) ? v : '');

/** The key as the API shows it, or null for any other shape. */
export function key(k) {
  const f = fp(k?.fingerprint);
  return f ? { fingerprint: f, last4: four(k?.last4) } : null;
}

export async function creds(api) {
  const d = await need(api).get(CREDS);
  const n = d?.cap_micros;
  const cap = Number.isSafeInteger(n) && n > 0 ? n : 0;
  const m = mode(d?.mode);
  return { mode: m, ready: m === 'byo' && d?.ready === true, missing: list(d?.missing).map(str).filter(Boolean), sender: str(d?.sender), key: key(d?.key), cap };
}

/** One plain line: what blocks a send right now. */
export function blocker(c) {
  if (c.mode === 'off') return 'Texting is off, so nothing is sent.';
  if (c.mode === 'house') return 'House keys are not available on this box, so nothing is sent.';
  if (!c.ready) return `Before texts can go out, add: ${c.missing.join('; ') || 'the missing settings'}.`;
  if (c.cap === 0) return 'Keys are ready, but sends are refused: the sms:send spending cap is $0. Only the owner changes caps.';
  return `Ready. Sends are capped at ${dollars(c.cap)}.`;
}
