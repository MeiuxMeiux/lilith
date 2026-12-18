// report island PoW (BETA-SEC-T4): solve finds the smallest decimal counter n so that
// sha256(`${pc}:${n}`) starts with the challenge's bits zero bits (same rule as the kernel
// limits/pow.rs verifier), using Web Crypto only; the form posts `_ps` beside `_pc`.
import { createHash } from 'node:crypto';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import open, { NEW, solve } from '../report-form.js';

const PC = 'a3f09c1e5b7d42e8a3f09c1e5b7d42e8.1795000000000.16.00112233445566778899aabbccddeeff';
const lead = (s) => {
  const d = createHash('sha256').update(s).digest();
  const u = d.readBigUInt64BE(0);
  return u === 0n ? 64 : 64 - u.toString(2).length;
};
const smallest = (pc, bits) => { let n = 0; while (lead(`${pc}:${n}`) < bits) n++; return String(n); };
const flush = async (n = 8) => { for (let i = 0; i < n; i++) await new Promise((r) => setTimeout(r, 0)); };

describe('solve', () => {
  it('finds the smallest counter meeting 16 bits, as the server checks it', async () => {
    const n = await solve(PC);
    expect(n).toMatch(/^\d+$/);
    expect(lead(`${PC}:${n}`)).toBeGreaterThanOrEqual(16);
    expect(n).toBe(smallest(PC, 16));
  }, 30000);

  it('reads the bits from the challenge; 0 or junk bits is counter 0', async () => {
    const pc8 = PC.replace('.16.', '.8.');
    expect(await solve(pc8)).toBe(smallest(pc8, 8));
    expect(await solve(PC.replace('.16.', '.0.'))).toBe('0');
    expect(await solve('pc1')).toBe('0');
  });

  it('hashes only through the given SubtleCrypto (no other origin, no library)', async () => {
    const digest = vi.fn((alg, data) => crypto.subtle.digest(alg, data));
    await solve(PC.replace('.16.', '.4.'), { digest });
    expect(digest).toHaveBeenCalled();
    expect(digest.mock.calls.every(([alg]) => alg === 'SHA-256')).toBe(true);
  });
});

describe('form posts the solution', () => {
  let calls;
  const pc8 = PC.replace('.16.', '.8.');
  beforeEach(() => {
    document.body.innerHTML = '<div data-island="report"></div>';
    calls = [];
    globalThis.fetch = vi.fn(async (url, init) => {
      calls.push([url, init]);
      const body = init?.method ? { number: 3 } : { fields: { _t: 't', _n: 'n', _pc: pc8, website: '' } };
      return { status: init?.method ? 201 : 200, ok: true, json: async () => body };
    });
  });

  it('adds _ps for the fresh _pc to the one POST', async () => {
    const el = document.querySelector('[data-island=report]');
    const opener = document.createElement('button');
    await open(el, opener);
    const form = el.querySelector('form');
    form.elements.title.value = 'Nocturne queue';
    form.elements.body.value = 'Order lost.';
    form.requestSubmit();
    await flush();
    const post = calls.find(([u, i]) => u === NEW && i.method === 'POST');
    const fd = post[1].body;
    expect(fd.get('_pc')).toBe(pc8);
    expect(fd.get('_ps')).toBe(smallest(pc8, 8));
  });
});
