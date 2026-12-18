// Pack upload results (P4-05, crates/lilith-kernel/src/packs/reject.rs). The server
// answers POST /admin/api/packs with `{ installed }` or `{ rejected: { reason, detail,
// signer } }` (200 envelope: the shell's ApiError carries no body, and a refusal is a
// result to show, not a transport failure). `reason` is the Reject variant in snake
// case; each maps to one plain sentence, and `detail` (a path or parser message) is shown
// as-is beside it. Signer fingerprints are `ed25519:` + 32 hex chars.

export const REASONS = {
  zip: 'The file is not a readable zip archive.',
  traversal: 'A file path tries to leave the pack folder (path traversal).',
  symlink: 'The pack contains a symbolic link, which packs may not use.',
  duplicate: 'The same file appears twice in the archive.',
  file_too_large: 'One file is larger than 1 MB.',
  total_too_large: 'The pack is too large (8 MB archive, 16 MB unpacked).',
  too_many_files: 'The pack has more than 512 files.',
  ratio: 'A file compresses suspiciously well, like a zip bomb.',
  script: 'The pack contains script code. Packs are data only.',
  event_handler: 'An HTML file has an event handler attribute (such as onclick).',
  script_url: 'A file links to a javascript: URL.',
  svg: 'An SVG image contains unsafe content.',
  unknown_type: 'A file has a type packs may not contain.',
  layout: 'A file sits outside the files/ folder.',
  manifest: 'pack.toml is missing or invalid.',
  signature: 'The signature does not match the pack contents.',
  untrusted: 'The pack is not signed by a key this product trusts.',
  skin: 'The skin loader refused this skin.',
  not_installed: 'That pack is not installed.',
  io: 'The server could not write the pack.',
  store: 'The server could not record the pack.',
};

export const FINGERPRINT = /^ed25519:[0-9a-f]{32}$/;

/** Plain signer line for an installed row or a rejection. */
export function signerText(signer, trusted) {
  if (!signer) return 'Unsigned pack.';
  if (!FINGERPRINT.test(signer)) return 'Signer fingerprint is not in the expected form.';
  return trusted ? 'Signed by a trusted key.' : 'Signed by a key this product does not trust.';
}

/** `{ text, detail, signer }` for a rejection envelope. */
export function rejection(r) {
  const reason = String(r?.reason ?? '');
  const text = REASONS[reason] ?? 'The pack was refused for a reason this panel does not know yet.';
  return { reason, text, detail: r?.detail ? String(r.detail) : '', signer: FINGERPRINT.test(r?.signer ?? '') ? r.signer : '' };
}

/** U5: the banner line when installed packs are unsigned or signed by an untrusted key. */
export function trustBanner(rows) {
  const n = (Array.isArray(rows) ? rows : []).filter((r) => !(r?.trusted === true && FINGERPRINT.test(r?.signer ?? ''))).length;
  if (!n) return '';
  const what = n === 1 ? '1 installed pack is' : `${n} installed packs are`;
  return `${what} not signed by a key this product trusts. Packs hold data only, but check where each came from.`;
}
