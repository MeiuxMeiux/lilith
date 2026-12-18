// Passkey ceremonies for the join island (DD-39): base64url <-> bytes, then create (sign-up
// finish) and get (discoverable sign-in) over the server's WebAuthn options. No UI here.
export const b64 = {
  dec: (s) => Uint8Array.from(atob(String(s).replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0)).buffer,
  enc: (b) => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, ''),
};

const ids = (list) => (list ?? []).map((x) => ({ ...x, id: b64.dec(x.id) }));

/** Make a passkey from sign-up `options`; the JSON the finish route takes as `credential`. */
export async function create(options, nav = globalThis.navigator) {
  const pk = options.publicKey;
  const c = await nav.credentials.create({ publicKey: { ...pk, challenge: b64.dec(pk.challenge),
    user: { ...pk.user, id: b64.dec(pk.user.id) }, excludeCredentials: ids(pk.excludeCredentials) } });
  return { id: c.id, rawId: b64.enc(c.rawId), type: c.type, response: {
    attestationObject: b64.enc(c.response.attestationObject), clientDataJSON: b64.enc(c.response.clientDataJSON) } };
}

/** Assert with a discoverable passkey (empty allowCredentials); JSON for sign-in finish. */
export async function get(options, nav = globalThis.navigator) {
  const pk = options.publicKey;
  const a = await nav.credentials.get({ publicKey: { ...pk, challenge: b64.dec(pk.challenge), allowCredentials: [] } });
  const r = a.response;
  return { id: a.id, rawId: b64.enc(a.rawId), type: a.type, response: {
    authenticatorData: b64.enc(r.authenticatorData), clientDataJSON: b64.enc(r.clientDataJSON),
    signature: b64.enc(r.signature), userHandle: r.userHandle ? b64.enc(r.userHandle) : null } };
}

/** True when this browser can make passkeys at all. */
export const supported = (g = globalThis) => Boolean(g.PublicKeyCredential && g.navigator?.credentials?.create);
