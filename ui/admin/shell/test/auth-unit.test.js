// Unit tests for src/auth.js: fragment token parsing, wire encoding, plain-word errors.
import { describe, expect, it } from 'vitest';
import { ApiError } from '../src/api.js';
import { ERRORS, decodeCreation, encodeAttestation, home, modeFor, plainError, supported, tokenFromHash } from '../src/auth.js';

const buf = (b) => new Uint8Array(b).buffer;
const named = (name) => Object.assign(new Error(name), { name });

describe('auth helpers', () => {
  it('reads the setup token from the fragment only, rejecting junk', () => {
    expect(tokenFromHash('#nocturne_setup-0123456789')).toBe('nocturne_setup-0123456789');
    expect(tokenFromHash('')).toBe('');
    expect(tokenFromHash('#short')).toBe('');
    expect(tokenFromHash('#/p/events')).toBe('');
    expect(tokenFromHash('#abc?x=1&y=2-0123456789')).toBe('');
  });

  it('decodes creation options and encodes the attestation as base64url', () => {
    const o = decodeCreation({ publicKey: { challenge: 'AQID', user: { id: 'BAU', name: 'owner' }, excludeCredentials: [{ id: 'Bg', type: 'public-key' }] } });
    expect([...new Uint8Array(o.challenge)]).toEqual([1, 2, 3]);
    expect([...new Uint8Array(o.user.id)]).toEqual([4, 5]);
    expect([...new Uint8Array(o.excludeCredentials[0].id)]).toEqual([6]);
    const c = encodeAttestation({ id: 'k', rawId: buf([251, 255]), type: 'public-key', response: { attestationObject: buf([2]), clientDataJSON: buf([3]) } });
    expect(c).toEqual({ id: 'k', rawId: '-_8', type: 'public-key', response: { attestationObject: 'Ag', clientDataJSON: 'Aw' }, extensions: {} });
  });

  it('maps browser and server failures to plain words', () => {
    for (const n of ['NotAllowedError', 'InvalidStateError', 'SecurityError']) expect(plainError(named(n))).toBe(ERRORS[n]);
    expect(plainError(named('unsupported'))).toBe(ERRORS.unsupported);
    expect(plainError(new ApiError('http', 'x', 410), 'setup')).toBe(ERRORS.setup_link_dead);
    expect(plainError(new ApiError('http', 'x', 409), 'setup')).toBe(ERRORS.owner_exists);
    expect(plainError(new ApiError('sign_in', 'x', 401), 'sign_in')).toBe(ERRORS.passkey_refused);
    expect(plainError(new ApiError('network', 'x'), 'setup')).toBe(ERRORS.network);
    expect(plainError(new Error('boom'))).toBe(ERRORS.other);
  });

  it('picks the shell mode from the path; public pages go home to /admin/', () => {
    expect(['/admin/setup', '/admin/link', '/admin/add-device/', '/admin/recover', '/admin', '/admin/', '/admin/x'].map(modeFor))
      .toEqual(['setup', 'link', 'link', 'recover', 'app', 'app', 'app']);
    expect(['/admin/setup', '/admin/add-device', '/admin/recover/'].map(home)).toEqual(['/admin/', '/admin/', '/admin/']);
    expect(plainError(new ApiError('sign_in', 'x', 401), 'recover')).toBe(ERRORS.bad_code);
    expect(plainError(new ApiError('http', 'x', 410), 'link')).toBe(ERRORS.link_dead);
  });

  it('detects an unsupported browser', () => {
    expect(supported({})).toBe(false);
    expect(supported({ PublicKeyCredential: class {}, navigator: { credentials: { create() {}, get() {} } } })).toBe(true);
  });
});
