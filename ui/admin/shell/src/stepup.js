// Passkey step-up assertion (A2-04: 5-minute step-up). begin -> navigator.credentials.get
// -> finish, all same-origin. The options/credential travel as JSON with base64url
// binary fields (the webauthn-rs wire shape). Nothing here stores or logs key material.

const b64u = {
  dec: (s) => Uint8Array.from(atob(s.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0)).buffer,
  enc: (buf) => btoa(String.fromCharCode(...new Uint8Array(buf))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, ''),
};

/** JSON request options -> PublicKeyCredentialRequestOptions. */
export function decodeOptions(o) {
  const pk = o?.publicKey ?? o ?? {};
  return {
    ...pk,
    challenge: b64u.dec(pk.challenge),
    allowCredentials: (pk.allowCredentials ?? []).map((c) => ({ ...c, id: b64u.dec(c.id) })),
  };
}

/** PublicKeyCredential (assertion) -> JSON for the server. */
export function encodeAssertion(c) {
  const r = c.response;
  return {
    id: c.id,
    rawId: b64u.enc(c.rawId),
    type: c.type,
    response: {
      authenticatorData: b64u.enc(r.authenticatorData),
      clientDataJSON: b64u.enc(r.clientDataJSON),
      signature: b64u.enc(r.signature),
      userHandle: r.userHandle ? b64u.enc(r.userHandle) : null,
    },
  };
}

export const STEP_UP_BEGIN = '/admin/api/auth/step-up/begin';
export const STEP_UP_FINISH = '/admin/api/auth/step-up/finish';

/**
 * Run one assertion through `post(url, body)` (a CSRF-carrying JSON POST that must NOT
 * itself trigger step-up). Resolves true on success, false if the user cancelled.
 */
export async function assertPasskey(post, creds = globalThis.navigator?.credentials) {
  if (!creds?.get) throw new Error('Passkeys are not available in this browser.');
  const begin = await post(STEP_UP_BEGIN, {});
  let cred;
  try {
    cred = await creds.get({ publicKey: decodeOptions(begin.options) });
  } catch (e) {
    if (e?.name === 'NotAllowedError' || e?.name === 'AbortError') return false;
    throw e;
  }
  if (!cred) return false;
  await post(STEP_UP_FINISH, { challenge: begin.challenge, credential: encodeAssertion(cred) });
  return true;
}
