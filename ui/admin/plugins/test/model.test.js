import { describe, expect, it } from 'vitest';
import { costText, deps, entry, money } from '../src/api.js';
import { SENTENCES, describe as say } from '../src/caps.js';
import { REASONS, rejection, signerText } from '../src/packs.js';

describe('capability sentences', () => {
  it('every known sdk capability has one sentence ending in a full stop', () => {
    for (const t of Object.values(SENTENCES)) expect(t).toMatch(/^[A-Z].*\.$/);
  });
  it('targets, egress hosts, forbidden and unknown names', () => {
    expect(say('egress:api.art.example').text).toBe('Connects to api.art.example over the internet.');
    expect(say('storage:media').text).toBe('Stores files in the “media” storage bucket.');
    expect(say('mail:send', { 'mail:send': ['a.example', 'b.example'] }).text).toBe('Sends email on your behalf. It may only connect to a.example, b.example.');
    expect(say('vault:read').text).toMatch(/no plugin may hold/);
    expect(say('Passkeys:manage').text).toMatch(/no plugin may hold/);
    expect(say('art:generate').text).toBe('Uses the “art:generate” capability.');
  });
});

describe('catalog model', () => {
  it('entry defaults every field and normalises secrets', () => {
    const e = entry({ id: 'x', secrets: ['k'], budget: { unit: 'usd' } });
    expect(e).toMatchObject({ name: 'x', enabled: false, requires: [], capabilities: [], secrets: [{ name: 'k', set: false }] });
    expect(e.budget.cap).toBe(0);
  });
  it('deps finds off, missing and dependents', () => {
    const all = [entry({ id: 'a', name: 'A', enabled: false }), entry({ id: 'b', name: 'B', enabled: true, requires: ['a', 'z'] })];
    expect(deps(all[1], all)).toEqual({ off: ['A'], missing: ['z'], users: [] });
    expect(deps(all[0], all).users).toEqual(['B']);
  });
  it('money and cost lines', () => {
    expect(money(0)).toBe('$0.00');
    expect(money(12.5)).toBe('$12.50');
    expect(money(0.004)).toBe('$0.004');
    expect(costText({ estimate: { cost: 0.04, per: 'image' } })).toBe('About $0.04 per image.');
    expect(costText({ estimate: null })).toBe('');
  });
});

describe('pack reasons', () => {
  it('cover every Reject variant of the kernel', () => {
    const variants = ['zip', 'traversal', 'symlink', 'duplicate', 'file_too_large', 'total_too_large', 'too_many_files', 'ratio', 'script', 'event_handler', 'script_url', 'svg', 'unknown_type', 'layout', 'manifest', 'signature', 'untrusted', 'skin', 'not_installed', 'io', 'store'];
    expect(Object.keys(REASONS).sort()).toEqual(variants.sort());
  });
  it('drops a malformed fingerprint and words the signer', () => {
    expect(rejection({ reason: 'zip', signer: 'ed25519:nothex' }).signer).toBe('');
    expect(signerText(null)).toBe('Unsigned pack.');
    expect(signerText('ed25519:00112233445566778899aabbccddeeff', false)).toMatch(/does not trust/);
  });
});
