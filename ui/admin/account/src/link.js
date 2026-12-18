// W3-03b helpers for the add-device panel, the devices list and the recovery kit.
// The server's QR SVG is never injected as HTML: only its viewBox size and one path's `d`
// (moves and h/v runs, digits only) are pulled out by strict patterns and rendered natively.

const SIDE = /viewBox="0 0 (\d{1,3}) \1"/;
const PATH = /\sd="([MhvzZ0-9 -]{1,200000})"/;

/** {side, d} from the server's QR SVG, or null if it is not the expected shape. */
export function qrParts(svg) {
  const s = SIDE.exec(String(svg ?? ''));
  const d = PATH.exec(String(svg ?? ''));
  return s && d ? { side: Number(s[1]), d: d[1] } : null;
}

/** Whole seconds left until `expires_ms` (epoch ms), never negative. */
export const secondsLeft = (expires_ms, now = Date.now()) => Math.max(0, Math.ceil((Number(expires_ms) - now) / 1000));

/** 600 -> "10:00", 59 -> "0:59". */
export const clock = (secs) => `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, '0')}`;

/** A passkey's `established_by` in plain words. */
export function established(by) {
  const v = String(by ?? '');
  if (!v) return 'Origin not recorded';
  if (v.startsWith('recovery:')) return 'Added with a recovery code';
  return `Added through ref ${v.slice(-6)}`;
}

/** The recovery kit as plain text: what the codes are, how to use one, the codes. */
export function kitText(codes, product = 'this admin', origin = globalThis.location?.origin ?? '') {
  return [
    `Recovery kit for ${product}`,
    '',
    'Each code works once. Keep this somewhere safe and offline.',
    `If every passkey is lost: open ${origin}/admin/recover, enter one code,`,
    'create a passkey on that device, then sign in with it and make new codes.',
    '',
    ...codes,
    '',
  ].join('\n');
}
