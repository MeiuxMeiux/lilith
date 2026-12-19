// Splash proof strip (splash-fix-1, happy-dom): numbers come only from GET /facts.json; missing,
// unreachable or malformed facts leave the served text; nulls and hostile names never show.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import strip, { API, day, items } from '../proof-strip.js';
import { limits } from './limits.js';

const FACTS = {
  generated: '2026-12-18T01:20:25Z', cards: { done: 86, total: 132 }, skins: 13, plugins: 30,
  default_plugins: 16, tests: null,
  installers: [{ file: 'lilith.AppImage', size: 86030840, sha256: 'x' }, { file: 'lilith.deb', size: 5622690 }],
};
let answer;
beforeEach(() => {
  answer = () => new Response(JSON.stringify(FACTS), { status: 200 });
  globalThis.fetch = vi.fn(async () => answer());
  document.adoptedStyleSheets = [];
  document.body.innerHTML = '<div data-island="proof-strip"><p>Measured on the day of the build.</p></div>';
});
const el = () => document.querySelector('[data-island="proof-strip"]');

describe('proof-strip', () => {
  it('draws every measured number from facts.json, and the day it was measured', async () => {
    await strip(el());
    expect(fetch).toHaveBeenCalledWith(API, expect.objectContaining({ credentials: 'same-origin' }));
    const rows = [...el().querySelectorAll('.ps-row li')].map((li) => li.textContent);
    expect(rows).toEqual(['13skins', '30plugins, 16 on by default',
      '82.0 MBlilith.AppImage', '5.4 MBlilith.deb']);
    expect(el().querySelector('.ps-when').textContent).toBe('Measured on 2026-12-18.');
    expect(el().dataset.state).toBe('measured');
    expect(el().textContent).not.toContain('tests'); // null is hidden, never guessed
    expect(el().textContent).not.toContain('cards'); // internal progress is never public
    expect(await strip(el())).toBeNull(); // once
  });

  it('keeps the served text when facts are missing, unreachable or malformed', async () => {
    for (const a of [() => new Response('', { status: 404 }), () => { throw new TypeError('offline'); },
      () => new Response('not json', { status: 200 }), () => new Response('[]', { status: 200 }),
      () => new Response('{"skins":"13","plugins":-1}', { status: 200 })]) {
      answer = a;
      document.body.innerHTML = '<div data-island="proof-strip"><p>Served.</p></div>';
      await strip(el());
      expect(el().innerHTML).toBe('<p>Served.</p>');
    }
  });

  it('drops hostile installer names and bad stamps', () => {
    const f = { installers: [{ file: '<img src=x>', size: 5 }, { file: '../x', size: 9 }, { file: 'ok.deb', size: 0 }] };
    expect(items(f)).toEqual([]); // markup, a path and a zero size are all refused
    expect(items({ installers: [{ file: 'ok.deb', size: 1048576 }] })).toEqual([['1.0 MB', 'ok.deb']]);
    expect(day('nope')).toBe('');
    expect(items(null)).toEqual([]);
  });

  it('stays within the island limits', () => limits('proof-strip.js'));
});
