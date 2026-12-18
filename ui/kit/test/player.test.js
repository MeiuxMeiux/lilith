import { describe, expect, it } from 'vitest';
import * as Q from '../src/player.js';

const T = (n) => Array.from({ length: n }, (_, i) => ({ src: `/media/t${i}.m4a`, title: `Song ${i}` }));
const mem = () => {
  const m = new Map();
  return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => m.set(k, String(v)), m };
};

describe('player queue', () => {
  it('drops tracks without a src and clamps the start index', () => {
    const q = Q.create([...T(2), { title: 'no src' }, null], { index: 9 });
    expect(q.tracks).toHaveLength(2);
    expect(Q.index(q)).toBe(1);
    expect(Q.current(Q.create([]))).toBeNull();
  });

  it('next/prev wrap with repeat all and stop at the ends with repeat off', () => {
    let q = Q.create(T(3));
    expect(Q.index(Q.prev(q))).toBe(2);
    q = Q.next(Q.next(q));
    expect(Q.upNext(q).title).toBe('Song 0');
    q = { ...q, repeat: 'off' };
    expect(Q.upNext(q)).toBeNull();
    expect(Q.index(Q.next(q))).toBe(2);
    expect(Q.ended(q).play).toBe(false);
  });

  it('prev after 3 s restarts the track; repeat one replays on end', () => {
    const q = Q.next(Q.create(T(3)));
    expect(Q.index(Q.prev(q, 10))).toBe(1);
    const one = { ...q, repeat: 'one' };
    expect(Q.ended(one)).toEqual({ q: { ...one, t: 0 }, play: true });
    expect(Q.cycleRepeat(Q.cycleRepeat(Q.cycleRepeat(q))).repeat).toBe('all');
  });

  it('shuffle keeps the current track first, is a permutation, and is reproducible', () => {
    const q = Q.jump(Q.create(T(8)), 5);
    const s = Q.toggleShuffle(q);
    expect(Q.index(s)).toBe(5);
    expect([...s.order].sort((a, b) => a - b)).toEqual([0, 1, 2, 3, 4, 5, 6, 7]);
    expect(Q.toggleShuffle(q).order).toEqual(s.order);
    const back = Q.toggleShuffle(Q.next(s));
    expect(back.order).toEqual([0, 1, 2, 3, 4, 5, 6, 7]);
    expect(Q.index(back)).toBe(s.order[1]);
  });

  it('save/restore survives a reload; malformed state restores as null', () => {
    const st = mem();
    const q = { ...Q.toggleShuffle(Q.next(Q.create(T(4)))), t: 42.5 };
    Q.save(q, st);
    expect(Q.restore(st)).toEqual(q);
    for (const bad of ['{', '{"tracks":[],"order":[]}', JSON.stringify({ ...q, at: 9 }), JSON.stringify({ ...q, order: [0, 0, 1, 2] }),
      JSON.stringify({ ...q, tracks: [{ title: 'x' }, ...q.tracks.slice(1)] })]) {
      st.setItem('li-player', bad);
      expect(Q.restore(st)).toBeNull();
    }
    expect(Q.restore(null)).toBeNull();
    expect(() => Q.save(q, { setItem: () => { throw new Error('full'); } })).not.toThrow();
  });

  it('fmt', () => {
    expect([Q.fmt(0), Q.fmt(61.9), Q.fmt(NaN), Q.fmt(-1), Q.fmt(3600)]).toEqual(['0:00', '1:01', '0:00', '0:00', '60:00']);
  });
});
