// Add a passkey on this device: begin (needs step-up; the shell prompts and retries) ->
// navigator.credentials.create -> finish. Options and credential travel as JSON with
// base64url binary fields (the webauthn-rs wire shape). Nothing is stored or logged.

const b64u = {
  dec: (s) => Uint8Array.from(atob(String(s).replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0)).buffer,
  enc: (buf) => btoa(String.fromCharCode(...new Uint8Array(buf))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, ''),
};

/** JSON creation options -> PublicKeyCredentialCreationOptions. */
export function decodeCreation(o) {
  const pk = o?.publicKey ?? o ?? {};
  return {
    ...pk,
    challenge: b64u.dec(pk.challenge),
    user: { ...pk.user, id: b64u.dec(pk.user?.id ?? '') },
    excludeCredentials: (pk.excludeCredentials ?? []).map((c) => ({ ...c, id: b64u.dec(c.id) })),
  };
}

/** PublicKeyCredential (attestation) -> JSON for the server. */
export function encodeAttestation(c) {
  const r = c.response;
  return {
    id: c.id,
    rawId: b64u.enc(c.rawId),
    type: c.type,
    response: { attestationObject: b64u.enc(r.attestationObject), clientDataJSON: b64u.enc(r.clientDataJSON) },
  };
}

/** Run one registration. Resolves true when added, false when the user dismissed it. */
export async function addPasskey(acct, label, creds = globalThis.navigator?.credentials) {
  if (!creds?.create) throw new Error('Passkeys are not available in this browser.');
  const begin = await acct.addBegin();
  let cred;
  try {
    cred = await creds.create({ publicKey: decodeCreation(begin.options) });
  } catch (e) {
    if (e?.name === 'NotAllowedError' || e?.name === 'AbortError') return false;
    throw e;
  }
  if (!cred) return false;
  await acct.addFinish({ ceremony: begin.ceremony, label, credential: encodeAttestation(cred) });
  return true;
}
