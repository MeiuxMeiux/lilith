// li-textfx engine: golden frames (seed 7, "Nocturne"), final text at t=1, chaining,
// unknown effects, determinism. Goldens are committed JSON; a diff means frames changed.
import { describe, expect, it } from 'vitest';
import golden from './textfx.golden.json';
import { frame, define, names, chain, plain } from '../textfx/index.js';

const EFFECTS = ['type', 'scramble', 'cascade', 'wipe', 'dissolve', 'glitch', 'dust', 'type+dust'];
const text = (ops) => ops.filter((o) => o.op === 'glyph').map((o) => o.ch).join('');

describe('textfx frames', () => {
  it('ships six effects and the dust modifier', () => {
    for (const n of ['type', 'scramble', 'cascade', 'wipe', 'dissolve', 'glitch', 'dust']) expect(names()).toContain(n);
  });

  for (const e of EFFECTS) {
    for (const t of [0, 0.5, 1]) {
      it(`golden ${e} @ ${t} (seed 7) is byte-stable`, () => {
        expect(JSON.stringify(frame('Nocturne', e, t, 7))).toBe(JSON.stringify(golden[`${e}@${t}`]));
      });
    }
  }

  it('mid frames actually animate (not plain)', () => {
    const p = JSON.stringify(plain('Nocturne'));
    for (const e of EFFECTS) expect(JSON.stringify(frame('Nocturne', e, 0.5, 7)), e).not.toBe(p);
  });

  it('t=1 is always the plain final text', () => {
    for (const e of [...EFFECTS, 'glitch+dust+scramble', '']) {
      for (const seed of [0, 7, 'x', 2 ** 40]) expect(frame('Nocturne', e, 1, seed)).toEqual(plain('Nocturne'));
    }
    expect(frame('Nocturne', 'glitch', 5, 7)).toEqual(plain('Nocturne'));
    expect(frame('Nocturne', 'glitch', Number.NaN, 7)).toEqual(plain('Nocturne'));
  });

  it('unknown effect is plain text and never throws', () => {
    for (const t of [0, 0.3, 1]) expect(frame('Nocturne', 'nope', t, 7)).toEqual(plain('Nocturne'));
    expect(() => frame(undefined, null, 'x', {})).not.toThrow();
    expect(frame('Nocturne', 'type+nope', 0.5, 7)).toEqual(frame('Nocturne', 'type', 0.5, 7));
  });

  it("chain 'type+dust' types the text and adds motes", () => {
    const ops = frame('Nocturne', 'type+dust', 0.5, 7);
    const typed = frame('Nocturne', 'type', 0.5, 7);
    expect(ops.filter((o) => o.op === 'glyph')).toEqual(typed);
    expect(ops.some((o) => o.op === 'dot')).toBe(true);
    expect(chain('DUST + type')).toEqual(['type', 'dust']);
  });

  it('is a pure function of (text, effect, seed, t)', () => {
    const a = frame('Nocturne', 'scramble+glitch', 0.37, 7);
    expect(frame('Nocturne', 'scramble+glitch', 0.37, 7)).toEqual(a);
    expect(frame('Nocturne', 'scramble+glitch', 0.37, 8)).not.toEqual(a);
    expect(text(frame('Nocturne', 'scramble', 0.1, 7))).not.toBe('Nocturne');
  });

  it('new effects are drop-ins; a throwing effect leaves ops intact', () => {
    define('test-shout', (gs) => gs.map((g) => ({ ...g, ch: g.ch.toUpperCase() })));
    define('test-broken', () => {
      throw new Error('boom');
    });
    expect(text(frame('Nocturne', 'test-shout', 0.5, 7))).toBe('NOCTURNE');
    expect(frame('Nocturne', 'test-broken', 0.5, 7)).toEqual(plain('Nocturne'));
  });
});
